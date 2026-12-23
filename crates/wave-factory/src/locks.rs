//! Locks between runs. The kernel holds them (flock), not the file: a lock ends when the last process that has it
//! open is gone, so a killed run leaves nothing stuck, while a test server that outlived its run still keeps the
//! next run away from its ports. The file's text only says who took it.

use crate::clock;
use crate::fail::{OrBroken, Res, broken};
use crate::files::value_of;
use crate::out;
use crate::processes;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirEntryExt, MetadataExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// A lock this program holds, until it and every child it was passed to are gone.
#[derive(Debug)]
pub struct Lock {
    file: File,
}

/// What a lock's file says about who took it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub pid: u32,
    pub who: String,
    /// Unix seconds.
    pub since: u64,
    /// What it is held for, in the files of the computer's queue (`machine`); a gate and a device have none.
    pub task: Option<Task>,
}

/// One compiler call or test program, of whichever project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub project: String,
    /// The project's main checkout.
    pub root: PathBuf,
    pub what: String,
}

impl Holder {
    /// This process, from now on.
    pub fn now(who: impl Into<String>, task: Option<Task>) -> Holder {
        Holder {
            pid: std::process::id(),
            who: who.into(),
            since: clock::now_seconds(),
            task,
        }
    }

    fn parse(text: &str) -> Option<Holder> {
        let task = || {
            Some(Task {
                project: value_of(text, "project")?.to_string(),
                root: value_of(text, "root")?.into(),
                what: value_of(text, "what")?.to_string(),
            })
        };
        Some(Holder {
            pid: value_of(text, "pid")?.parse().ok()?,
            who: value_of(text, "who")?.to_string(),
            since: value_of(text, "since")?.parse().ok()?,
            task: task(),
        })
    }

    fn render(&self) -> String {
        // One line per value, whatever the caller calls itself.
        let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let (pid, who, since) = (self.pid, line(&self.who), self.since);
        let mut text = format!("pid={pid}\nwho={who}\nsince={since}\n");
        if let Some(task) = &self.task {
            let root = task.root.display().to_string().replace('\n', " ");
            let (project, what) = (line(&task.project), line(&task.what));
            text += &format!("project={project}\nroot={root}\nwhat={what}\n");
        }
        text
    }
}

impl Lock {
    /// Takes the lock at `path`; waits while another run holds it and says once for whom. `what` names the lock in
    /// that line, `who` is what the next one waiting will read. The folder is there: `Project::make_state` makes it.
    pub fn take(path: &Path, what: &str, who: &str) -> Res<Lock> {
        let doing = || cannot_take(path);
        let mut file = open(path)?;
        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                out::note(format!("waiting for {what}: {}", describe(path)));
                file.lock().or_broken(doing)?;
                out::note(format!("{what} is free now"));
            }
            Err(TryLockError::Error(e)) => return Err(e).or_broken(doing),
        }
        write(&mut file, &Holder::now(who, None)).or_broken(doing)?;
        Ok(Lock { file })
    }

    /// Takes the lock if nobody has it.
    pub fn try_take(path: &Path) -> Res<Option<Lock>> {
        let file = open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock { file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e).or_broken(|| cannot_take(path)),
        }
    }

    /// Waits for the lock without a word; the kernel serves those who wait in the order they came.
    pub fn wait(path: &Path) -> Res<Lock> {
        let file = open(path)?;
        file.lock().or_broken(|| cannot_take(path))?;
        Ok(Lock { file })
    }

    /// Writes who holds it.
    pub fn sign(&mut self, holder: &Holder) -> Res<()> {
        write(&mut self.file, holder).or_broken(|| "cannot write into a lock's file".into())
    }

    /// Whether the file at `path` is still the one that is locked: somebody may have removed it in between.
    pub fn is_at(&self, path: &Path) -> bool {
        let (Ok(own), Ok(there)) = (self.file.metadata(), std::fs::metadata(path)) else {
            return false;
        };
        (own.dev(), own.ino()) == (there.dev(), there.ino())
    }

    /// Lets the command inherit the lock, so that it lasts as long as anything the command started.
    pub fn pass_to(&self, command: &mut Command) {
        let fd = self.file.as_raw_fd();
        // SAFETY: between fork and exec only fcntl is called, which is allowed there; the caller keeps the lock, and
        // with it the descriptor, until the command has started.
        unsafe {
            command.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(io::Error::last_os_error());
                }
                Ok(())
            });
        }
    }
}

fn cannot_take(path: &Path) -> String {
    format!("cannot take the lock {}", path.display())
}

/// Not truncated: until the lock is ours, the text belongs to its holder.
fn open(path: &Path) -> Res<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .or_broken(|| cannot_take(path))
}

fn write(file: &mut File, holder: &Holder) -> io::Result<()> {
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    file.write_all(holder.render().as_bytes())
}

/// Who holds a lock that is held, in words that fit behind "held by" and behind "waiting for it:".
pub fn describe(path: &Path) -> String {
    // A run that has just got the lock needs a moment to write its name.
    for _ in 0..5 {
        if let Some(holder) = holder(path)
            && has_lock(holder.pid, path)
        {
            return format!(
                "{} (pid {}, since {})",
                holder.who,
                holder.pid,
                clock::local_time(holder.since)
            );
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let children = holding(path);
    let list = children
        .iter()
        .map(|(pid, name)| format!("{pid} {name}"))
        .collect::<Vec<_>>()
        .join(", ");
    match (holder(path), list.is_empty()) {
        (Some(h), false) => format!("what {} left running when it ended: {list}", h.who),
        (Some(h), true) => format!("{} (pid {}) or a process it started", h.who, h.pid),
        (None, false) => list,
        (None, true) => "somebody who left no name".into(),
    }
}

/// What the lock's file says, whether the lock is held or not.
pub fn holder(path: &Path) -> Option<Holder> {
    let mut text = String::new();
    File::open(path).ok()?.read_to_string(&mut text).ok()?;
    Holder::parse(&text)
}

/// Whether anybody holds the lock, without taking it: a probe that takes it could make a starting run wait.
pub fn is_held(path: &Path) -> Res<bool> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e).or_broken(|| format!("cannot read {}", path.display())),
    };
    let (locks, device) = table(path)?;
    Ok(names(&locks, device, meta.ino()))
}

/// The files directly in `folder` that are locked, by name, with what each says; the kernel is asked once for all.
pub fn held_in(folder: &Path) -> Res<Vec<(String, Option<Holder>)>> {
    let doing = || format!("cannot read {}", folder.display());
    let files = match std::fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).or_broken(doing),
    };
    let (locks, device) = table(folder)?;
    let mut held = Vec::new();
    for file in files {
        let file = file.or_broken(doing)?;
        if names(&locks, device, file.ino()) {
            let name = file.file_name().to_string_lossy().into_owned();
            held.push((name, holder(&file.path())));
        }
    }
    held.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(held)
}

/// The kernel's table of locks, and the device by which it names the file system of `path`.
fn table(path: &Path) -> Res<(String, (u32, u32))> {
    let path = path
        .canonicalize()
        .or_broken(|| format!("cannot open {}", path.display()))?;
    let mounts = std::fs::read_to_string("/proc/self/mountinfo")
        .or_broken(|| "cannot read the mounts".into())?;
    let locks =
        std::fs::read_to_string("/proc/locks").or_broken(|| "cannot read /proc/locks".into())?;
    let device = device_of(&mounts, &path)
        .ok_or_else(|| broken(format!("no mount holds {}", path.display())))?;
    Ok((locks, device))
}

/// The device (major, minor) of the mount that holds `path`. The file's own st_dev is no help: some file systems
/// (btrfs) report another number there than the one /proc/locks prints.
fn device_of(mounts: &str, path: &Path) -> Option<(u32, u32)> {
    let mut best: Option<(usize, (u32, u32))> = None;
    for line in mounts.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let (Some(device), Some(point)) = (fields.get(2), fields.get(4)) else {
            continue;
        };
        let point = PathBuf::from(unescape(point));
        let Some((major, minor)) = device.split_once(':') else {
            continue;
        };
        let (Ok(major), Ok(minor)) = (major.parse(), minor.parse()) else {
            continue;
        };
        let depth = point.components().count();
        // Of two mounts on the same folder the later one is on top.
        if path.starts_with(&point) && best.is_none_or(|(d, _)| depth >= d) {
            best = Some((depth, (major, minor)));
        }
    }
    best.map(|(_, device)| device)
}

/// mountinfo writes a space, a tab, a line end and a backslash as `\` and three octal digits.
fn unescape(field: &str) -> String {
    [
        ("\\040", " "),
        ("\\011", "\t"),
        ("\\012", "\n"),
        ("\\134", "\\"),
    ]
    .iter()
    .fold(field.to_string(), |text, (code, plain)| {
        text.replace(code, plain)
    })
}

/// Whether the table of /proc/locks has a lock on that file (`major:minor:inode`, the first two in hex).
fn names(locks: &str, (major, minor): (u32, u32), inode: u64) -> bool {
    let file = format!("{major:02x}:{minor:02x}:{inode}");
    locks
        .lines()
        .any(|line| line.contains(" FLOCK ") && line.split_whitespace().any(|field| field == file))
}

/// The processes that hold the lock, with their names.
fn holding(path: &Path) -> Vec<(u32, String)> {
    let holders = processes::all().filter(|pid| has_lock(*pid, path));
    holders.map(|pid| (pid, processes::name(pid))).collect()
}

/// Whether that process has the file open and locked. One that only waits for the lock also has it open, so the
/// kernel's own note about the descriptor decides.
fn has_lock(pid: u32, path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    let Ok(open) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return false;
    };
    open.flatten().any(|fd| {
        std::fs::read_link(fd.path()).is_ok_and(|target| target == path)
            && std::fs::read_to_string(format!(
                "/proc/{pid}/fdinfo/{}",
                fd.file_name().to_string_lossy()
            ))
            .is_ok_and(|info| {
                info.lines()
                    .any(|l| l.starts_with("lock:") && l.contains("FLOCK"))
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_holder_reads_back_on_one_line_each() {
        let h = Holder {
            pid: 7,
            who: "gate a\nof 001".into(),
            since: 99,
            task: None,
        };
        assert_eq!(h.render(), "pid=7\nwho=gate a of 001\nsince=99\n");
        assert_eq!(Holder::parse(&h.render()).unwrap().who, "gate a of 001");
        assert_eq!(Holder::parse(""), None);
        let task = Task {
            project: "parser".into(),
            root: "/home/alice/My  Project".into(),
            what: "test lexer".into(),
        };
        let h = Holder {
            who: String::new(),
            task: Some(task),
            ..h
        };
        assert_eq!(Holder::parse(&h.render()), Some(h));
    }

    #[test]
    fn the_deepest_and_latest_mount_gives_the_device() {
        let mounts = "20 1 8:1 / / rw - ext4 /dev/sda1 rw\n\
                      21 20 0:30 /@home /home rw shared:1 - btrfs /dev/sdb rw\n\
                      22 21 0:44 / /home/alice/my\\040disk rw - tmpfs tmpfs rw\n\
                      23 21 0:45 / /home/alice/my\\040disk rw - tmpfs tmpfs rw\n";
        let of = |p: &str| device_of(mounts, Path::new(p));
        assert_eq!(of("/etc/x"), Some((8, 1)));
        assert_eq!(of("/home/alice/x"), Some((0, 30)));
        assert_eq!(of("/home/alice/my disk/x"), Some((0, 45)));
        assert_eq!(of("/homes/x"), Some((8, 1)));
    }

    #[test]
    fn a_lock_is_found_by_device_and_inode() {
        let locks = "1: FLOCK  ADVISORY  WRITE 812 103:0a:77 0 EOF\n2: POSIX  ADVISORY  WRITE 9 00:1e:78 0 EOF\n";
        assert!(names(locks, (0x103, 10), 77));
        assert!(
            !names(locks, (0x103, 11), 77)
                && !names(locks, (0x103, 10), 7)
                && !names(locks, (0, 30), 78)
        );
    }
}
