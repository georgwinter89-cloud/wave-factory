//! The queue for compilers and test programs. Slots are files that the kernel locks, the same for all projects: a killed
//! program frees its slot, whatever happened to it. Who waits blocks on one more lock, in the order they came, and only the
//! one that has it looks for a slot.

use super::runtime;
use crate::fail::{OrBroken, Res};
use crate::locks::{self, Holder, Lock, Task};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the first in the queue looks again.
const PAUSE: Duration = Duration::from_millis(20);
const SLOT: &str = "slot-";
const WAITER: &str = "wait-";

pub struct Queue {
    folder: PathBuf,
    slots: usize,
}

/// Who holds a slot and who waits for one, those that came first in front.
#[derive(Debug, Default)]
pub struct Line {
    pub holding: Vec<Holder>,
    pub waiting: Vec<Holder>,
}

impl Queue {
    pub fn new(folder: PathBuf, slots: usize) -> Queue {
        Queue { folder, slots }
    }

    /// Waits for a slot. It is given when one is free and `has_room` says yes; without room only when no slot at all is
    /// held, so that one program always runs. The slot is free again when the lock is dropped or this process is gone.
    pub fn take(&self, who: &str, task: &Task, has_room: impl Fn() -> bool) -> Res<Lock> {
        let line = self.folder.join("queue.lock");
        // Free only when nobody waits.
        let mut first = Lock::try_take(&line)?;
        if first.is_some()
            && let Some(slot) = self.look(who, task, &has_room)?
        {
            return Ok(slot);
        }
        let waiter = Waiter::new(&self.folder, who, task)?;
        if first.is_none() {
            first = Some(Lock::wait(&line)?);
        }
        self.sweep()?;
        loop {
            if let Some(slot) = self.look(who, task, &has_room)? {
                drop(waiter);
                drop(first);
                return Ok(slot);
            }
            std::thread::sleep(PAUSE);
        }
    }

    /// Takes the first free slot when it may. Only for who has the queue's lock: nobody else tries these files.
    fn look(&self, who: &str, task: &Task, has_room: &impl Fn() -> bool) -> Res<Option<Lock>> {
        let mut free = None;
        let mut held = 0;
        // Those above the number count too: their programs still run when the owner has just made it smaller.
        for (n, file) in self.numbered(SLOT)? {
            match Lock::try_take(&file)? {
                None => held += 1,
                Some(lock) if free.is_none() && (1..=self.slots).contains(&n) => free = Some(lock),
                Some(_) => {}
            }
        }
        if held >= self.slots.max(1) || (held > 0 && !has_room()) {
            return Ok(None);
        }
        let mut slot = match free {
            Some(slot) => slot,
            None => self.new_slot()?,
        };
        slot.sign(&Holder::now(who, Some(task.clone())))?;
        Ok(Some(slot))
    }

    /// The lowest number that has no file yet: every file there is was looked at and is held.
    fn new_slot(&self) -> Res<Lock> {
        let known: Vec<usize> = self.numbered(SLOT)?.into_iter().map(|(n, _)| n).collect();
        let n = (1..)
            .find(|n| !known.contains(n))
            .expect("numbers do not end");
        Lock::wait(&self.folder.join(format!("{SLOT}{n}.lock")))
    }

    /// The files `<begin><number>.lock`, by number.
    fn numbered(&self, begin: &str) -> Res<Vec<(usize, PathBuf)>> {
        let doing = || format!("cannot read {}", self.folder.display());
        let mut files = Vec::new();
        for file in std::fs::read_dir(&self.folder).or_broken(doing)? {
            let file = file.or_broken(doing)?;
            if let Some(n) = number_in(&file.file_name().to_string_lossy(), begin) {
                files.push((n, file.path()));
            }
        }
        files.sort_unstable();
        Ok(files)
    }

    /// Removes the files of those that were stopped while they waited.
    fn sweep(&self) -> Res<()> {
        for (_, file) in self.numbered(WAITER)? {
            if Lock::try_take(&file)?.is_some_and(|lock| lock.is_at(&file)) {
                remove(&file)?;
            }
        }
        Ok(())
    }
}

/// A place in the queue that others can see: the queue's own file belongs to the one that has its lock.
struct Waiter {
    file: PathBuf,
    /// As long as it is held, the file is no left-over.
    _lock: Lock,
}

impl Waiter {
    fn new(folder: &Path, who: &str, task: &Task) -> Res<Waiter> {
        let file = folder.join(format!("{WAITER}{}.lock", std::process::id()));
        loop {
            let mut lock = Lock::wait(&file)?;
            // Somebody may have swept it away between its making and the lock.
            if lock.is_at(&file) {
                lock.sign(&Holder::now(who, Some(task.clone())))?;
                return Ok(Waiter { file, _lock: lock });
            }
        }
    }
}

impl Drop for Waiter {
    fn drop(&mut self) {
        // What cannot be removed here is swept by the next one that waits.
        let _ = std::fs::remove_file(&self.file);
    }
}

fn remove(file: &Path) -> Res<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).or_broken(|| format!("cannot remove {}", file.display()))
        }
        _ => Ok(()),
    }
}

/// Reads who holds and who waits. It takes no lock, so it holds nobody up.
pub fn line() -> Res<Line> {
    line_in(&runtime::path()?)
}

fn line_in(folder: &Path) -> Res<Line> {
    let mut line = Line::default();
    for (name, holder) in locks::held_in(folder)? {
        // One that has just got its lock has not written yet; the next look finds it.
        let Some(holder) = holder else { continue };
        if number_in(&name, SLOT).is_some() {
            line.holding.push(holder);
        } else if number_in(&name, WAITER).is_some() {
            line.waiting.push(holder);
        }
    }
    line.holding.sort_by_key(|h| (h.since, h.pid));
    line.waiting.sort_by_key(|h| (h.since, h.pid));
    Ok(line)
}

fn number_in(name: &str, begin: &str) -> Option<usize> {
    name.strip_prefix(begin)?
        .strip_suffix(".lock")?
        .parse()
        .ok()
}
