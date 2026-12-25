//! The queue for compilers and test programs. Slots are files that the kernel locks, the same for all projects: a killed
//! program frees its slot, whatever happened to it. Who waits blocks on one more lock, in the order they came, and only the
//! one that has it looks for a slot. One that is paused holds up nobody ([`turn`]).

mod turn;
mod watch;

use super::runtime;
use super::standstill;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::locks::{self, Holder, Lock, Task};
use crate::processes;
use std::path::{Path, PathBuf};
use std::time::Duration;
use turn::Turn;
pub use watch::Watch;

/// How often the first in the queue looks again.
const PAUSE: Duration = Duration::from_millis(20);
const SLOT: &str = "slot-";
const WAITER: &str = "wait-";

/// How long one steps back that came later and still got the queue's lock: at first. Each time it is twice as long, up to
/// [`PAUSE`], because the one before it may be on its way for a while.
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
        let turn = Turn::new(&self.folder)?;
        let me = || Holder::now(who, Some(task.clone()));
        let waiter = Waiter::new(&self.folder, &me())?;
        let mut back = STEP_BACK;
        loop {
            let first = turn.wait(&me())?;
            // The kernel serves in the order they came, but one that comes just when the lock changes hands can slip in, and
            // after a change of the file they line up as they wake.
            if self.somebody_is_before(&turn, waiter.number)? {
                drop(first);
                std::thread::sleep(back);
                back = (back * 2).min(PAUSE);
                continue;
            }
            back = STEP_BACK;
            if let Some(slot) = self.serve(&turn, &first, waiter.number, me, &mut may_start)? {
                drop(waiter);
                drop(first);
                return Ok(slot);
            }
        }
    }

    /// Looks until there is a slot. None when the turn is over: this one was paused, and the others went on without it, or
    /// one that came earlier goes on after a pause.
    fn serve(
        &self,
        turn: &Turn,
        first: &Lock,
        number: u64,
        me: impl Fn() -> Holder,
        may_start: &mut impl FnMut(usize) -> bool,
    ) -> Res<Option<Lock>> {
        while turn.is_with(first) {
            match self.look(&me, may_start) {
                Ok(None) => std::thread::sleep(PAUSE),
                Ok(Some(found)) => {
                    // Asked only now that the slot is held: whoever has the turn after a pause of this one counts it, so
                    // there is never one too many, wherever the pause was.
                    if !turn.is_with(first) || self.somebody_is_before(turn, number)? {
                        break;
                    }
                    if found.is_beside {
                        (self.note)(
                            runtime::STANDSTILL,
                            "whoever had a slot did not get on, perhaps because it waited for a program without one: that \
                             started beside them",
                        );
                    }
                    return Ok(Some(found.slot));
                }
                // Another one works with the same files by now.
                Err(_) if !turn.is_with(first) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    /// Takes the first free slot when it may. Only for who has the turn: but for a moment after a pause, nobody else tries
    /// these files.
    fn look(
        &self,
        me: &impl Fn() -> Holder,
        may_start: &mut impl FnMut(usize) -> bool,
    ) -> Res<Option<Found>> {
        let mut free = None;
        let mut held = Vec::new();
        let slots = self.numbered(SLOT)?;
        // Every file counts, whatever its number: their programs still run when the owner has just allowed fewer. A free
        // one is let go at once: one that is paused with it would keep it from the others.
        for (_, file) in &slots {
            match Lock::try_take(file)? {
                None => held.push(file.clone()),
                Some(_) => free = free.or(Some(file.clone())),
            }
        }
        let is_beside = !held.is_empty() && !may_start(held.len());
        if is_beside && !standstill::is_there(&self.folder.join("standstill.json"), &held)? {
            return Ok(None);
        }
        // Without a free one the lowest number that has no file yet.
        let file = free.unwrap_or_else(|| {
            let is_new = |n: &u64| slots.iter().all(|(known, _)| known != n);
            let n = (1..).find(is_new).expect("numbers do not end");
            self.folder.join(format!("{SLOT}{n}.lock"))
        });
        // Only this one was found free: when somebody else has it now, the count is wrong as well.
        let Some(mut slot) = Lock::try_take(&file)? else {
            return Ok(None);
        };
        slot.sign(&me())?;
        Ok(Some(Found { slot, is_beside }))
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
    /// it, and has its place again when it goes on. Nor does one that cannot come: a copy of the program from before hangs on
    /// the file of a paused one. Removes the files of those that were killed while they waited.
    fn somebody_is_before(&self, turn: &Turn, number: u64) -> Res<bool> {
        let mut is_there = false;
        for (n, file) in self.numbered(WAITER)? {
            match Lock::try_take(&file)? {
                None => is_there |= n < number && comes(turn, &file),
                Some(lock) if lock.is_at(&file) => files::remove(&file)?,
                Some(_) => {}
            }
        }
        Ok(is_there)
    }
}

/// A slot that is taken and signed.
struct Found {
    slot: Lock,
    /// Whether it is one more than there may be, because those that have one stand still.
    is_beside: bool,
}

/// Whether whoever waits with this file will take its turn. One that has not signed yet has just come. When the signer does
/// not have the lock, it was killed, and somebody is about to remove the file; that one may have been paused over it.
fn comes(turn: &Turn, file: &Path) -> bool {
    locks::holder(file).is_none_or(|holder| {
        let pid = holder.pid;
        !processes::is_paused(pid) && locks::has_lock(pid, file) && !turn.is_left_behind(pid)
    })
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
    fn new(folder: &Path, me: &Holder) -> Res<Waiter> {
        let number = clock::now_nanos();
        let file = folder.join(format!("{WAITER}{number}.lock"));
        loop {
            let mut lock = Lock::wait(&file)?;
            // Somebody may have swept it away between its making and the lock.
            if lock.is_at(&file) {
                lock.sign(me)?;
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

    fn task() -> Task {
        Task {
            project: "parser".into(),
            root: "/home/alice/parser".into(),
            what: "crate parser".into(),
        }
    }

    /// One that comes later waits, also when the queue's own lock is free for it and a slot as well.
    #[test]
    fn nobody_slips_in_before_one_that_came_earlier() {
        let dir = std::env::temp_dir().join(format!("wave-factory-queue-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let task = task();
        let earlier = Waiter::new(&dir, &Holder::now("earlier", Some(task.clone()))).unwrap();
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

    /// The one with the lowest number goes on after a pause: nobody is before it, and yet the turn is somebody else's by now.
    /// It may be paused before it looks for a slot, or with one already in its hands.
    #[test]
    fn whoever_has_lost_the_turn_takes_no_slot() {
        for has_room in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let me = || Holder::now("paused", Some(task()));
            let mut held = Lock::wait(&dir.path().join("slot-1.lock")).unwrap();
            held.sign(&me()).unwrap();
            let queue = Queue::new(dir.path().into(), runtime::note_once);
            let turn = Turn::new(dir.path()).unwrap();
            let waiter = Waiter::new(dir.path(), &me()).unwrap();
            let first = turn.wait(&me()).unwrap();
            let mut asked = 0;
            let mut may_start = |_| {
                asked += 1;
                assert_eq!(asked, 1, "it looks again without the turn");
                std::fs::remove_file(dir.path().join("queue.lock")).unwrap();
                has_room
            };
            let served = queue.serve(&turn, &first, waiter.number, me, &mut may_start);
            assert!(served.unwrap().is_none());
            assert_eq!(asked, 1);
            let holding = line_in(dir.path()).unwrap().holding;
            assert_eq!(holding.len(), 1, "{holding:?}");
        }
    }

    /// Whoever has the turn removes such a file, and may be paused at that very moment.
    #[test]
    fn the_place_of_a_killed_one_that_somebody_has_locked_holds_nobody_up() {
        let dir = tempfile::tempdir().unwrap();
        let mut killed = std::process::Command::new("true").spawn().unwrap();
        killed.wait().unwrap();
        let mut place = Lock::wait(&dir.path().join("wait-1.lock")).unwrap();
        let holder = Holder {
            pid: killed.id(),
            ..Holder::now("killed", None)
        };
        place.sign(&holder).unwrap();
        let queue = Queue::new(dir.path().into(), runtime::note_once);
        let slot = queue.take("later", &task(), |_| true).unwrap();
        drop((slot, place));
    }
}
