//! The systemd slice that every command of a protected project runs in. It has one memory limit for all of them, and it
//! lies beside the Claude app: when memory runs out, a build is ended and not the app with all its sessions. Below it each
//! project has a slice of its own, without a limit, so that the kernel counts what each one uses.

use super::owner::Owner;
use super::runtime;
use super::systemd::{No, PATIENCE, ask};
use crate::clock;
use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::processes;
use std::ffi::OsStr;
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// systemd nests by the dashes: this one lies directly below `app.slice`, where the desktop puts each app.
const SHARED: &str = "app-wavefactory.slice";
/// Another name for it. The tests have slices of their own.
const NAME: &str = "WAVE_FACTORY_SLICE";
const CGROUPS: &str = "/sys/fs/cgroup";
pub const NO_LIMIT: &str = "macOS has no shared memory limit";
pub const ONLY_QUEUE: &str = "macOS has no shared memory limit, but the queue still limits how many compilers and tests run at once";
/// How long nobody asks it again after it did not answer: every command would else wait as long.
const SILENCE: Duration = Duration::from_secs(30);
/// The kernel rounds a limit down to a whole page, which is no bigger than this anywhere.
const PAGE: u64 = 64 << 10;

pub struct Slice {
    name: String,
}

/// What one project uses in the slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    /// The name of the project's part of the slice: that of the project, which may be cut, and what tells it apart from
    /// another project of the same name.
    pub id: String,
    pub name: String,
    /// The project's main checkout, None when nobody knows it.
    pub root: Option<PathBuf>,
    pub bytes: u64,
}

impl Share {
    /// Of the part with this id, which belongs to one of these projects or to none of them.
    fn of(id: String, bytes: u64, owners: &[Owner]) -> Share {
        let owner = owners.iter().find(|owner| owner.id() == id);
        let name = match owner {
            Some(owner) => &owner.name,
            None => id.rsplit_once('-').map_or(id.as_str(), |(name, _)| name),
        };
        Share {
            name: name.into(),
            root: owner.map(|owner| owner.root.clone()),
            id,
            bytes,
        }
    }
}

/// What the kernel counts in the slice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ends {
    /// Programs it has ended for lack of memory, whoever lacked it: the slice or the whole computer.
    pub killed: u64,
    /// How often the slice was at its limit and nothing could be dropped.
    pub at_limit: u64,
}

impl Slice {
    pub fn shared() -> Res<Slice> {
        let name = match std::env::var(NAME) {
            Ok(name) if !name.is_empty() => name,
            _ => SHARED.into(),
        };
        let stem = name.strip_suffix(".slice").unwrap_or_default();
        let plain = |part: &str| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        };
        if !stem.split('-').all(plain) {
            return Err(broken(format!(
                "{NAME} is {name:?}: want letters, digits and single dashes before .slice"
            )));
        }
        Ok(Slice { name })
    }

    fn stem(&self) -> &str {
        self.name.trim_end_matches(".slice")
    }

    /// The unit's folder in the kernel's tree. It is there from the first command on until the user logs out: systemd
    /// keeps a slice when nothing runs in it any more.
    fn folder(&self) -> PathBuf {
        Path::new(CGROUPS).join(self.path())
    }

    /// The same without the root of the tree: `a-b.slice` lies in `a.slice`.
    fn path(&self) -> PathBuf {
        let mut path = manager();
        for (at, _) in self.stem().match_indices('-') {
            path.push(format!("{}.slice", &self.stem()[..at]));
        }
        path.join(&self.name)
    }

    pub fn is_there(&self) -> bool {
        self.folder().is_dir()
    }

    /// Whether that process runs in the slice; None when it is gone or nobody can say.
    pub fn holds(&self, pid: u32) -> Option<bool> {
        let at = cgroup(&pid.to_string())?;
        Some(at.starts_with(self.path()))
    }

    pub fn holds_me(&self) -> bool {
        self.holds(std::process::id()) == Some(true)
    }

    /// The limit that holds now, in bytes; None when there is none.
    pub fn limit(&self) -> Option<u64> {
        number(&self.folder().join("memory.max"))
    }

    pub fn used(&self) -> Option<u64> {
        used(&self.folder())
    }

    /// How often the kernel has ended a program in the slice since that is there.
    pub fn killed(&self) -> Option<u64> {
        Some(self.ends()?.killed)
    }

    pub fn ends(&self) -> Option<Ends> {
        let text = std::fs::read_to_string(self.folder().join("memory.events")).ok()?;
        Some(Ends {
            killed: field(&text, "oom_kill")?,
            at_limit: field(&text, "oom")?,
        })
    }

    /// What each project uses, the greatest first. `owners` gives the known projects, and is asked only when somebody uses
    /// something.
    pub fn shares(&self, owners: impl FnOnce() -> Vec<Owner>) -> Vec<Share> {
        let begin = format!("{}-", self.stem());
        let units = std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten();
        let parts: Vec<(String, u64)> = units
            .filter_map(|unit| {
                let name = unit.file_name().into_string().ok()?;
                let id = unescape(name.strip_prefix(&begin)?.strip_suffix(".slice")?);
                Some((id, used(&unit.path())?))
            })
            .collect();
        if parts.is_empty() {
            return Vec::new();
        }
        let owners = owners();
        let share = |(id, bytes)| Share::of(id, bytes, &owners);
        let mut shares: Vec<Share> = parts.into_iter().map(share).collect();
        shares.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.id.cmp(&b.id)));
        shares
    }

    /// Gives the slice its limit, also before anything runs in it; systemd keeps that until the user logs out. No swap:
    /// it is what the whole computer runs out of first, and often it is memory itself (zram).
    pub fn set_limit(&self, bytes: u64) -> Res<()> {
        Ok(self.ask_for_limit(bytes)?)
    }

    fn ask_for_limit(&self, bytes: u64) -> Result<(), No> {
        let bytes = bytes.to_string();
        let limits = ["2", "MemoryMax", "t", &bytes, "MemorySwapMax", "t", "0"];
        let args = [&["sba(sv)", &self.name, "true"], &limits[..]].concat();
        ask("SetUnitProperties", &args)
    }

    /// Moves this process, with the number it has, into a scope of its own in the project's slice. `limit` is given to
    /// the slice when it has none, and when `is_owners` also when it has another one: the owner may have changed the settings
    /// by hand. The default that stands in for a broken file changes no limit that is there.
    pub fn join(&self, project: &str, limit: Option<u64>, is_owners: bool) -> Res<()> {
        if cfg!(target_os = "macos") {
            return Err(broken(NO_LIMIT));
        }
        if !Path::new(CGROUPS).join("cgroup.controllers").exists() {
            return Err(broken("this system has no cgroups of version 2"));
        }
        let limit = limit.ok_or_else(|| broken("cannot read how much memory there is"))?;
        // Where no mark can be left, each command asks.
        let mark = runtime::folder().ok().map(|f| f.join("systemd-silent"));
        if mark
            .as_deref()
            .is_some_and(|mark| files::is_younger(mark, SILENCE))
        {
            return Err(broken(format!(
                "systemd did not answer a moment ago, and is asked again within {} seconds",
                SILENCE.as_secs()
            )));
        }
        let now = self.limit();
        let is_other = |now: u64| is_owners && now.abs_diff(limit) >= PAGE;
        let new = now.is_none_or(is_other).then_some(limit);
        let done = self.ask_to_join(project, new);
        if let (Err(No::Silent(_)), Some(mark)) = (&done, mark) {
            std::fs::write(&mark, "asked\n")
                .or_broken(|| format!("cannot write {}", mark.display()))?;
        }
        Ok(done?)
    }

    /// `limit` is None when the one that is there stays.
    fn ask_to_join(&self, project: &str, limit: Option<u64>) -> Result<(), No> {
        if let Some(limit) = limit {
            self.ask_for_limit(limit)?;
        }
        let pid = std::process::id().to_string();
        let scope = format!("wave-factory-{pid}-{}.scope", clock::now_ms());
        let slice = format!("{}-{}.slice", self.stem(), escape(project));
        // Without OOMPolicy one killed compiler would end the whole command, and nobody could say why. Without
        // CollectMode the scope would stay behind as a failed unit.
        let start = |count: &str, policy: &[&str]| {
            let properties = [
                &["ssa(sv)a(sa(sv))", &scope, "fail"][..],
                &[count, "PIDs", "au", "1", &pid],
                &["Slice", "s", &slice],
                policy,
                &["CollectMode", "s", "inactive-or-failed"],
                &["0"],
            ];
            ask("StartTransientUnit", &properties.concat())
        };
        match start("4", &["OOMPolicy", "s", "continue"]) {
            // Before version 253 only services have this property, and a call with one that systemd does not know is refused.
            Err(No::Refused(_)) => start("3", &[])?,
            done => done?,
        }
        // The manager answers before it has moved anything.
        let asked = Instant::now();
        while !self.holds_me() {
            if asked.elapsed() > PATIENCE {
                return Err(No::Silent("systemd did not move the command"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

/// The user's systemd in the kernel's tree, below its root.
fn manager() -> PathBuf {
    let user = processes::user();
    let service = format!("user@{user}.service");
    let own = cgroup("self").unwrap_or_default();
    let above = own
        .ancestors()
        .find(|p| p.file_name() == Some(OsStr::new(&service)));
    above.map_or_else(
        || format!("user.slice/user-{user}.slice/{service}").into(),
        Path::to_path_buf,
    )
}

/// The cgroup of a process, below the root of the tree.
fn cgroup(pid: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/cgroup")).ok()?;
    let path = text.lines().find_map(|l| l.strip_prefix("0::/"))?;
    Some(path.into())
}

/// A file with one number; None also for `max`, which means no limit.
fn number(file: &Path) -> Option<u64> {
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

/// What programs in the group need. The kernel also counts the files it keeps in memory for them and drops when somebody
/// needs the room: after a few builds that would fill any limit.
fn used(folder: &Path) -> Option<u64> {
    let all = number(&folder.join("memory.current"))?;
    let stat = std::fs::read_to_string(folder.join("memory.stat")).ok()?;
    Some(needed(all, &stat))
}

fn needed(all: u64, stat: &str) -> u64 {
    let droppable = ["active_file", "inactive_file", "slab_reclaimable"];
    let droppable = droppable.iter().filter_map(|name| field(stat, name));
    droppable.fold(all, u64::saturating_sub)
}

/// The number behind a name, in the kernel's lines of `<name> <number>`.
fn field(text: &str, name: &str) -> Option<u64> {
    let rest = text
        .lines()
        .find_map(|l| l.strip_prefix(name)?.strip_prefix(' '))?;
    rest.trim().parse().ok()
}

/// A word as part of a unit's name, as `systemd-escape` writes it.
fn escape(word: &str) -> String {
    let mut name = String::new();
    for (at, b) in word.bytes().enumerate() {
        if b.is_ascii_alphanumeric() || b == b'_' || (b == b'.' && at > 0) {
            name.push(b as char);
        } else {
            write!(name, "\\x{b:02x}").expect("a string takes everything");
        }
    }
    name
}

fn unescape(name: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = name.as_bytes();
    while let Some((first, more)) = rest.split_first() {
        let code = rest
            .strip_prefix(b"\\x")
            .and_then(|hex| std::str::from_utf8(hex.get(..2)?).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match code {
            Some(b) => {
                bytes.push(b);
                rest = &rest[4..];
            }
            None => {
                bytes.push(*first);
                rest = more;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_s_name_survives_systemd() {
        assert_eq!(escape("my-parser"), r"my\x2dparser");
        assert_eq!(escape(".a b"), r"\x2ea\x20b");
        for name in ["My Project-1a2b", "grün", r"a\x", "x.y_z"] {
            assert_eq!(unescape(&escape(name)), name);
        }
    }

    #[test]
    fn a_slice_lies_in_the_slices_its_name_names() {
        let slice = Slice {
            name: "app-one-two.slice".into(),
        };
        let path = slice.path();
        assert!(
            path.ends_with("app.slice/app-one.slice/app-one-two.slice"),
            "{}",
            path.display()
        );
        assert!(!slice.is_there() && !slice.holds_me());
        assert_eq!(
            (slice.limit(), slice.used(), slice.killed()),
            (None, None, None)
        );
    }

    #[test]
    fn a_share_belongs_to_the_project_with_its_id_and_not_to_another_of_that_name() {
        let owner = |name: &str, root: &str| Owner {
            name: name.into(),
            root: root.into(),
        };
        let long = "a-very-long-name-".repeat(4);
        let owners = [
            owner("parser", "/home/alice/parser"),
            owner("parser", "/home/alice/old/parser"),
            owner(&long, "/home/alice/long"),
        ];
        for owner in &owners {
            let share = Share::of(owner.id(), 7, &owners);
            assert_eq!(
                (&share.id, &share.name, &share.root, share.bytes),
                (&owner.id(), &owner.name, &Some(owner.root.clone()), 7)
            );
        }
        let unknown = Share::of("my-parser-0123abcd".into(), 7, &owners);
        assert_eq!((unknown.name.as_str(), unknown.root), ("my-parser", None));
    }

    #[test]
    fn files_the_kernel_can_drop_do_not_count_as_used() {
        let stat = "anon 50\nfile 900\nshmem 30\ninactive_anon 80\nactive_anon 0\ninactive_file 700\n\
                    active_file 170\nslab_reclaimable 20\nslab 25\n";
        assert_eq!(needed(1000, stat), 110);
        assert_eq!(
            field("oom 1\noom_kill 2\noom_group_kill 3\n", "oom_kill"),
            Some(2)
        );
    }
}
