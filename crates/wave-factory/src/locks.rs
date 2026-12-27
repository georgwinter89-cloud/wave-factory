//! Locks between runs. The kernel holds them (flock), not the file: a lock ends when the last process that has it
//! open is gone, so a killed run leaves nothing stuck, while a test server that outlived its run still keeps the
//! next run away from its ports. The file's text only says who took it.

use crate::clock;
#[cfg(target_os = "linux")]
use crate::fail::broken;
use crate::fail::{OrBroken, Res};
use crate::files::{self, value_of};
use crate::out;
use crate::processes;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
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

    /// The same, but a signal whose handler does not restart the call ends the waiting: None. `blocks_on` learns the number
    /// of the file, see [`number`].
    pub fn wait_unless_interrupted(path: &Path, blocks_on: impl FnOnce(u64)) -> Res<Option<Lock>> {
        let doing = || cannot_take(path);
        let file = open(path)?;
        blocks_on(file.metadata().or_broken(doing)?.ino());
        match file.lock() {
            Ok(()) => Ok(Some(Lock { file })),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
            Err(e) => Err(e).or_broken(doing),
        }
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

/// The number of the file at `path`, which is made when it is missing. Another file under this name has another one, as long
/// as anybody still has the first one open.
pub fn number(path: &Path) -> Res<u64> {
    let file = open(path)?.metadata().or_broken(|| cannot_take(path))?;
    Ok(file.ino())
}

/// Who holds a lock that is held, in words that fit behind "held by" and behind "waiting for it:".
pub fn describe(path: &Path) -> String {
    // A run that has just got the lock needs a moment to write its name.
    for _ in 0..5 {
        if let Some(holder) = signed_holder(path) {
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

/// The same when the one it names really has the lock now. None when whoever has it did not sign: then the text is older.
pub fn signed_holder(path: &Path) -> Option<Holder> {
    holder(path).filter(|holder| has_lock(holder.pid, path))
}

/// Whether anybody holds the lock, without taking it: a probe that takes it could make a starting run wait.
#[cfg(target_os = "linux")]
pub fn is_held(path: &Path) -> Res<bool> {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e).or_broken(|| format!("cannot read {}", path.display())),
    };
    let (locks, device) = table(path)?;
    Ok(names(&locks, device, meta.ino()) || signed_holder(path).is_some())
}

#[cfg(target_os = "macos")]
pub fn is_held(path: &Path) -> Res<bool> {
    match std::fs::metadata(path) {
        Ok(_) => Ok(!holding(path).is_empty()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e).or_broken(|| format!("cannot read {}", path.display())),
    }
}

/// The files directly in `folder` that are locked by whoever has signed them, by name. While somebody only looks whether a
/// lock is free, or has it and has not signed yet, the file still names the last holder, and that one is gone.
pub fn held_in(folder: &Path) -> Res<Vec<(String, Holder)>> {
    let doing = || format!("cannot read {}", folder.display());
    let files = match std::fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).or_broken(doing),
    };
    let mut held = Vec::new();
    for file in files {
        let file = file.or_broken(doing)?;
        if let Some(holder) = signed_holder(&file.path()) {
            held.push((file.file_name().to_string_lossy().into_owned(), holder));
        }
    }
    held.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(held)
}

/// The kernel's table of locks, and the device by which it names the file system of `path`. The kernel gives the table
/// in pieces: when another lock ends meanwhile, the rest moves up and a line can be missing. So who is not in it is
/// asked for by itself, with [`has_lock`].
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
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
#[cfg(target_os = "linux")]
pub fn has_lock(pid: u32, path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    open_files(pid).any(|(number, target)| {
        target == path
            && std::fs::read_to_string(format!("/proc/{pid}/fdinfo/{number}")).is_ok_and(|info| {
                info.lines()
                    .any(|l| l.starts_with("lock:") && l.contains("FLOCK"))
            })
    })
}

#[cfg(target_os = "macos")]
pub fn has_lock(pid: u32, path: &Path) -> bool {
    let Ok(there) = std::fs::metadata(path) else {
        return false;
    };
    let is_there = |open: &processes::OpenFile| {
        (u64::from(open.device), open.inode) == (there.dev(), there.ino())
    };
    processes::open_files(pid)
        .iter()
        .any(|open| open.has_lock && is_there(open))
}

#[cfg(target_os = "macos")]
pub fn has_open(pid: u32, path: &Path) -> bool {
    let Ok(there) = std::fs::metadata(path) else {
        return false;
    };
    processes::open_files(pid)
        .iter()
        .any(|open| (u64::from(open.device), open.inode) == (there.dev(), there.ino()))
}

/// Whether that process has the file open. `real` is its path without links, so that whoever asks again and again finds that
/// out only once.
#[cfg(target_os = "linux")]
pub fn has_open(pid: u32, real: &Path) -> bool {
    open_files(pid).any(|(_, target)| target == real)
}

/// Whether that process has a file open that was at `path` and was removed since.
#[cfg(target_os = "linux")]
pub fn has_removed(pid: u32, path: &Path) -> bool {
    // The kernel puts a word behind the name of such a file.
    let mut removed = files::real(path).into_os_string();
    removed.push(" (deleted)");
    open_files(pid).any(|(_, target)| target == removed)
}

#[cfg(target_os = "macos")]
pub fn has_removed(pid: u32, path: &Path) -> bool {
    let path = files::real(path);
    let there = std::fs::metadata(&path).ok().map(|m| m.ino());
    processes::open_files(pid)
        .iter()
        .any(|open| open.path == path && Some(open.inode) != there)
}

/// The descriptors of a process and where they lead; none when it has ended or is somebody else's.
#[cfg(target_os = "linux")]
fn open_files(pid: u32) -> impl Iterator<Item = (String, PathBuf)> {
    let open = std::fs::read_dir(format!("/proc/{pid}/fd"));
    open.into_iter().flatten().flatten().filter_map(|fd| {
        let target = std::fs::read_link(fd.path()).ok()?;
        Some((fd.file_name().to_string_lossy().into_owned(), target))
    })
}

#[cfg(test)]
mod tests;
