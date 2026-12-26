//! Whose turn it is to look for a slot: the one that has the lock on `queue.lock`. When that one is paused, somebody has to
//! notice, though everybody else blocks on the same lock, and may be paused as well. So all who wait share a few numbers in
//! memory. Whoever sees there that nobody has looked for a while does it for all: it takes a paused one's file away, and
//! everybody lines up at a new one. The paused one finds that out when it goes on.

use super::watch::Watch;
use crate::clock;
use crate::fail::{OrBroken, Res};
use crate::files;
use crate::locks::{self, Holder, Lock};
use crate::processes;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
#[cfg(target_os = "macos")]
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// So often one of all that wait looks whether the holder is paused, in milliseconds.
const LOOK: u64 = 500;
/// So long after a change of the file somebody may still hang on the old one, in milliseconds. A copy of the program from
/// before knows no change and hangs there until the paused one goes on.
const GRACE: u64 = 1000;

/// Ignored by whoever does not ask for it, so one that comes late does no harm.
const WAKE: libc::c_int = libc::SIGURG;

pub struct Turn {
    line: PathBuf,
    board: Arc<Board>,
}

impl Turn {
    pub fn new(folder: &Path) -> Res<Turn> {
        Ok(Turn {
            line: folder.join("queue.lock"),
            board: Arc::new(Board::open(&folder.join("queue.seen"))?),
        })
    }

    /// Waits for the lock and signs it.
    pub fn wait(&self, me: &Holder) -> Res<Lock> {
        let mut lock = match Lock::try_take(&self.line)? {
            Some(lock) if self.is_with(&lock) => lock,
            _ => self.blocked()?,
        };
        lock.sign(me)?;
        Ok(lock)
    }

    /// Whether the lock still gives the turn: whoever was paused with it may have lost it.
    pub fn is_with(&self, lock: &Lock) -> bool {
        lock.is_at(&self.line)
    }

    /// Whether that one hangs on a file that was taken away, and will not line up again by itself.
    pub fn is_left_behind(&self, pid: u32) -> bool {
        let changed = self.board.changed.load(Ordering::Acquire);
        clock::now_ms().abs_diff(changed) > GRACE && locks::has_removed(pid, &self.line)
    }

    fn blocked(&self) -> Res<Lock> {
        be_interrupted().or_broken(|| "cannot wait for a slot".into())?;
        // The file it blocks on, 0 while it does not.
        let on = Arc::new(AtomicU64::new(0));
        // As a plain number: with musl it is a pointer, which may not go to another thread.
        // SAFETY: it only asks for this thread's own number.
        let thread = unsafe { libc::pthread_self() } as usize;
        let (line, board, blocked_on) = (self.line.clone(), self.board.clone(), on.clone());
        let _watch = Watch::start(move || {
            board.look(&line);
            let on = blocked_on.load(Ordering::Acquire);
            if on != 0 && board.is_another(on) {
                // SAFETY: it is the number that pthread_self gave, whole, and the thread is there: it waits for the end of
                // this one before it leaves the function.
                unsafe { libc::pthread_kill(thread as libc::pthread_t, WAKE) };
            }
        });
        loop {
            // A signal that comes just before it blocks is lost, and the next look sends another one.
            let lock = Lock::wait_unless_interrupted(&self.line, |file| {
                on.store(file, Ordering::Release);
            })?;
            on.store(0, Ordering::Release);
            if let Some(lock) = lock.filter(|lock| self.is_with(lock)) {
                return Ok(lock);
            }
        }
    }
}

extern "C" fn nothing(_: libc::c_int) {}

/// From now on [`WAKE`] ends a system call that waits. A program that is started later has the signal as it was by default.
fn be_interrupted() -> io::Result<()> {
    let nothing = nothing as extern "C" fn(libc::c_int) as libc::sighandler_t;
    // SAFETY: the struct is plain data, for which zero is valid, and outlives the call; the handler does nothing. Without
    // SA_RESTART the call is not taken up again, which is the point.
    let done = unsafe {
        let mut new: libc::sigaction = std::mem::zeroed();
        new.sa_sigaction = nothing;
        libc::sigaction(WAKE, &new, std::ptr::null_mut())
    };
    if done == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Another kernel hands the lock to a paused one that waits for it, and leaves that one no time to sign: so the holder of the
/// file is not who says it, and every one who waits is asked.
#[cfg(target_os = "macos")]
fn is_paused_in_line(line: &Path) -> bool {
    let Some(folder) = line.parent() else {
        return false;
    };
    let waiting = locks::held_in(folder).unwrap_or_default();
    waiting.iter().any(|(name, holder)| {
        name.starts_with(super::WAITER)
            && processes::is_paused(holder.pid)
            && locks::has_open(holder.pid, line)
    })
}

/// What all who wait know together. It is memory and no lock: nobody can be paused with it, and to read it costs nothing.
/// Any number in it does no harm: at worst somebody looks once too often, or lines up again.
#[repr(C)]
struct Numbers {
    /// When somebody last looked at the holder, in unix milliseconds.
    looked: AtomicU64,
    /// The number of the file that the queue stands at, 0 when nobody has looked yet.
    file: AtomicU64,
    /// When that became another one.
    changed: AtomicU64,
}

struct Board {
    numbers: NonNull<Numbers>,
}

// SAFETY: it points to memory that stays until it is dropped, and holds nothing but atomics.
unsafe impl Send for Board {}
// SAFETY: as above.
unsafe impl Sync for Board {}

const SIZE: usize = size_of::<Numbers>();

impl std::ops::Deref for Board {
    type Target = Numbers;

    fn deref(&self) -> &Numbers {
        // SAFETY: the mapping has this size and begins at a page, and every value is a valid atomic.
        unsafe { self.numbers.as_ref() }
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        // SAFETY: it was mapped with this size, and nobody has a reference to it any more.
        unsafe { libc::munmap(self.numbers.as_ptr().cast(), SIZE) };
    }
}

#[cfg(target_os = "macos")]
fn make_room(file: &File) -> io::Result<()> {
    let metadata = file.metadata()?;
    let zeros = [0u8; SIZE];
    let len = usize::try_from(metadata.len()).unwrap_or(SIZE);
    if len < SIZE {
        file.write_all_at(&zeros[len..], len as u64)
    } else if std::os::unix::fs::MetadataExt::blocks(&metadata) == 0 {
        file.write_all_at(&zeros, 0)
    } else {
        Ok(())
    }
}

impl Board {
    fn open(path: &Path) -> Res<Board> {
        let doing = || format!("cannot use {}", path.display());
        let mut open = OpenOptions::new();
        let open = open.read(true).write(true).create(true).truncate(false);
        let file: File = open.open(path).or_broken(doing)?;
        // Memory that the file has no room for would end the program that touches it. So it only grows, and the room is taken
        // now: on a full disk that is an error like any other.
        #[cfg(target_os = "macos")]
        make_room(&file).or_broken(doing)?;
        // SAFETY: it takes numbers alone, and the descriptor is open.
        #[cfg(target_os = "linux")]
        let done = unsafe { libc::posix_fallocate(file.as_raw_fd(), 0, SIZE as libc::off_t) };
        #[cfg(target_os = "linux")]
        if done != 0 {
            return Err(io::Error::from_raw_os_error(done)).or_broken(doing);
        }
        // SAFETY: a new mapping at a place that the kernel chooses; it outlives the descriptor.
        let at = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                SIZE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if at == libc::MAP_FAILED {
            return Err(io::Error::last_os_error()).or_broken(doing);
        }
        let numbers = NonNull::new(at.cast()).expect("the kernel gives no null");
        Ok(Board { numbers })
    }

    fn is_another(&self, file: u64) -> bool {
        let now = self.file.load(Ordering::Acquire);
        now != 0 && now != file
    }

    /// Whether it is the caller who looks now: one of all, whoever else may be paused.
    fn is_mine_to_look(&self, now: u64) -> bool {
        let last = self.looked.load(Ordering::Acquire);
        // One in the future comes from a clock that was set back.
        now.abs_diff(last) >= LOOK
            && self
                .looked
                .compare_exchange(last, now, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
    }

    /// When it is time: takes the file of a paused holder away, and says which file counts. What fails here is tried again
    /// at the next look, and until then everybody waits as they are.
    fn look(&self, line: &Path) {
        let now = clock::now_ms();
        if !self.is_mine_to_look(now) {
            return;
        }
        // One that has not signed counts as not paused: a copy from before never does, and would not find out that its turn
        // is over.
        if locks::signed_holder(line).is_some_and(|holder| processes::is_paused(holder.pid)) {
            let _ = files::remove(line);
        }
        #[cfg(target_os = "macos")]
        if is_paused_in_line(line) {
            let _ = files::remove(line);
        }
        // Said anew at each look: whoever was to say it may have been paused in between.
        if let Ok(file) = locks::number(line)
            && self.file.load(Ordering::Acquire) != file
        {
            self.changed.store(now, Ordering::Release);
            self.file.store(file, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Else whoever touches it first is killed when the disk is full by then.
    #[test]
    fn the_room_for_the_numbers_is_taken_when_the_file_is_opened() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.seen");
        // One that somebody has made without it, too.
        File::create(&path).unwrap().set_len(SIZE as u64).unwrap();
        drop(Board::open(&path).unwrap());
        assert!(std::os::unix::fs::MetadataExt::blocks(&path.metadata().unwrap()) > 0);
    }

    /// However many wait, there is one look in each period, and nobody has to be there for the next one.
    #[test]
    fn of_all_that_wait_one_looks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.seen");
        // Each one that waits is a process, and has the file for itself.
        let boards: Vec<Board> = (0..30).map(|_| Board::open(&path).unwrap()).collect();
        let looks = |now: u64| {
            let count = AtomicU64::new(0);
            std::thread::scope(|scope| {
                for board in &boards {
                    scope.spawn(|| {
                        if board.is_mine_to_look(now) {
                            count.fetch_add(1, Ordering::Relaxed);
                        }
                    });
                }
            });
            count.into_inner()
        };
        let start = 1_000_000;
        let periods = [start, start + LOOK - 1, start + LOOK, start + 9 * LOOK];
        assert_eq!(periods.map(looks), [1, 0, 1, 1]);
        assert_eq!(looks(start), 1, "the clock was set back");
    }
}
