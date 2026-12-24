//! The queue for compilers and test programs. Slots are files that the kernel locks, the same for all projects: a killed
//! program frees its slot, whatever happened to it. Who waits blocks on one more lock, in the order they came, and only the
//! one that has it looks for a slot.

use super::runtime;
use super::standstill;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::locks::{self, Holder, Lock, Task};
use crate::processes;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the first in the queue looks again.
const PAUSE: Duration = Duration::from_millis(20);
const SLOT: &str = "slot-";
const WAITER: &str = "wait-";

/// How long one steps back that came later and still got the queue's lock.
const STEP_BACK: Duration = Duration::from_millis(1);

pub struct Queue {
    folder: PathBuf,
    /// Says something for the user, by a key: [`runtime::note_once`] or [`runtime::note_later`].
    note: fn(&str, &str),
}

/// Who holds a slot and who waits for one, those that came first in front.
#[derive(Debug, Default)]
pub struct Line {
    pub holding: Vec<Holder>,
    pub waiting: Vec<Holder>,
}

impl Queue {
    pub fn new(folder: PathBuf, note: fn(&str, &str)) -> Queue {
        Queue { folder, note }
    }

    /// Waits for a slot. `may_start` says whether another one may start beside so many that hold one. It is not asked when
    /// nobody holds one, or when all that do stand still: one program always runs. The slot is free again when the lock is
    /// dropped or this process is gone.
    pub fn take(
        &self,
        who: &str,
        task: &Task,
        mut may_start: impl FnMut(usize) -> bool,
    ) -> Res<Lock> {
        let line = self.folder.join("queue.lock");
        let waiter = Waiter::new(&self.folder, who, task)?;
        let mut first = Lock::wait(&line)?;
        // The kernel serves in the order they came, but one that comes just when the lock changes hands can slip in.
        while self.somebody_is_before(waiter.number)? {
            drop(first);
            std::thread::sleep(STEP_BACK);
            first = Lock::wait(&line)?;
        }
        loop {
            if let Some(slot) = self.look(who, task, &mut may_start)? {
                drop(waiter);
                drop(first);
                return Ok(slot);
            }
            std::thread::sleep(PAUSE);
        }
    }

    /// Takes the first free slot when it may. Only for who has the queue's lock: nobody else tries these files.
    fn look(
        &self,
        who: &str,
        task: &Task,
        may_start: &mut impl FnMut(usize) -> bool,
    ) -> Res<Option<Lock>> {
        let mut free = None;
        let mut held = Vec::new();
        // Every file counts, whatever its number: their programs still run when the owner has just allowed fewer.
        for (_, file) in self.numbered(SLOT)? {
            match Lock::try_take(&file)? {
                None => held.push(file),
                lock => free = free.or(lock),
            }
        }
        if !held.is_empty() && !may_start(held.len()) {
            if !standstill::is_there(&self.folder.join("standstill.json"), &held)? {
                return Ok(None);
            }
            (self.note)(
                runtime::STANDSTILL,
                "whoever had a slot did not get on, perhaps because it waited for a program without one: that started beside \
                 them",
            );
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
        let known: Vec<u64> = self.numbered(SLOT)?.into_iter().map(|(n, _)| n).collect();
        let n = (1..)
            .find(|n| !known.contains(n))
            .expect("numbers do not end");
        Lock::wait(&self.folder.join(format!("{SLOT}{n}.lock")))
    }

    /// The files `<begin><number>.lock`, by number.
    fn numbered(&self, begin: &str) -> Res<Vec<(u64, PathBuf)>> {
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

    /// Whether one waits that came before `number`. One that is paused does not count: it would hold up everybody behind
    /// it, and has its place again when it goes on. Removes the files of those that were killed while they waited.
    fn somebody_is_before(&self, number: u64) -> Res<bool> {
        let mut is_there = false;
        for (n, file) in self.numbered(WAITER)? {
            match Lock::try_take(&file)? {
                None => is_there |= n < number && !is_paused(&file),
                Some(lock) if lock.is_at(&file) => files::remove(&file)?,
                Some(_) => {}
            }
        }
        Ok(is_there)
    }
}

/// Whether whoever waits with this file is paused.
fn is_paused(file: &Path) -> bool {
    locks::holder(file).is_some_and(|holder| processes::is_paused(holder.pid))
}

/// A place in the queue that others can see: the queue's own file belongs to the one that has its lock.
struct Waiter {
    /// When it came: whoever has a smaller one is served first.
    number: u64,
    file: PathBuf,
    /// As long as it is held, the file is no left-over.
    _lock: Lock,
}

impl Waiter {
    fn new(folder: &Path, who: &str, task: &Task) -> Res<Waiter> {
        let number = clock::now_nanos();
        let file = folder.join(format!("{WAITER}{number}.lock"));
        loop {
            let mut lock = Lock::wait(&file)?;
            // Somebody may have swept it away between its making and the lock.
            if lock.is_at(&file) {
                lock.sign(&Holder::now(who, Some(task.clone())))?;
                return Ok(Waiter {
                    number,
                    file,
                    _lock: lock,
                });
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

/// Reads who holds and who waits. It takes no lock, so it holds nobody up.
pub fn line() -> Res<Line> {
    line_in(&runtime::path()?)
}

fn line_in(folder: &Path) -> Res<Line> {
    let mut line = Line::default();
    for (name, holder) in locks::held_in(folder)? {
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

fn number_in(name: &str, begin: &str) -> Option<u64> {
    name.strip_prefix(begin)?
        .strip_suffix(".lock")?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One that comes later waits, also when the queue's own lock is free for it and a slot as well.
    #[test]
    fn nobody_slips_in_before_one_that_came_earlier() {
        let dir = std::env::temp_dir().join(format!("wave-factory-queue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let task = Task {
            project: "parser".into(),
            root: "/home/alice/parser".into(),
            what: "crate parser".into(),
        };
        let earlier = Waiter::new(&dir, "earlier", &task).unwrap();
        let queue = Queue::new(dir.clone(), runtime::note_once);
        let later = std::thread::scope(|scope| {
            let later = scope.spawn(|| queue.take("later", &task, |_| true).unwrap());
            std::thread::sleep(Duration::from_millis(200));
            assert!(!later.is_finished() && line_in(&dir).unwrap().holding.is_empty());
            drop(earlier);
            later.join().unwrap()
        });
        assert_eq!(line_in(&dir).unwrap().holding[0].who, "later");
        drop(later);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
