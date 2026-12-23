//! Between a program and the caller: every byte goes on as it came, and is heard on the way.

use crate::fail::{OrBroken, Res};
use std::fs::File;
use std::io::{self, IsTerminal, PipeReader, Read, Write};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::os::unix::fs::MetadataExt;
use std::process::Command;

/// How often it looks whether the program has ended, in milliseconds. Its output does not wait for that.
const TICK: libc::c_int = 50;
/// A pipe that says it has room takes this much without making the writer wait (PIPE_BUF).
const ROOM: usize = 4096;

/// Gets every piece of the output.
type Hear<'a> = Box<dyn FnMut(&[u8]) + 'a>;

pub struct Tee<'a> {
    from: PipeReader,
    to: File,
    hear: Hear<'a>,
}

impl<'a> Tee<'a> {
    /// Gives the program a pipe for its standard output. Standard error stays as it is, except when both lead to the same
    /// place: two ways there would change the order of the lines. A terminal is left alone, because a program that writes
    /// to a pipe shows it without colours.
    pub fn between(command: &mut Command, hear: impl FnMut(&[u8]) + 'a) -> Res<Option<Tee<'a>>> {
        let (out, err) = (io::stdout(), io::stderr());
        if out.is_terminal() {
            return Ok(None);
        }
        let doing = || "cannot listen to its output".into();
        let is_same =
            place(out.as_fd()).or_broken(doing)? == place(err.as_fd()).or_broken(doing)?;
        let to = out.as_fd().try_clone_to_owned().or_broken(doing)?.into();
        let (from, writer) = io::pipe().or_broken(doing)?;
        if is_same {
            command.stderr(writer.try_clone().or_broken(doing)?);
        }
        command.stdout(writer);
        Ok(Some(Tee {
            from,
            to,
            hear: Box::new(hear),
        }))
    }

    /// Passes on until the program has closed its output or has ended. What it leaves running may hold the pipe for ever and
    /// is not waited for: it finds the pipe closed, and its next write there usually ends it. When the caller is gone the
    /// pipe is closed as well, so that the program meets what it would meet alone. An error means that output is lost for
    /// another reason, a full disk for example; the program may still run then.
    /// The command is dropped by now: it holds the pipe's other end.
    pub fn pass_on(mut self, has_ended: impl Fn() -> io::Result<bool>) -> io::Result<()> {
        let mut buffer = vec![0; 64 * 1024];
        // What was read and has not gone on yet.
        let mut waiting = 0..0;
        // How much of the program's own output is left in the pipe, known from its end on.
        let mut left = None;
        while left != Some(0) || !waiting.is_empty() {
            let (from, to) = self.poll(!waiting.is_empty())?;
            if to & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                return Ok(());
            }
            if to & libc::POLLOUT != 0 {
                let end = waiting.end.min(waiting.start + ROOM);
                match self.to.write(&buffer[waiting.start..end]) {
                    Ok(n) => waiting.start += n,
                    Err(e) if is_for_now(&e) => {}
                    // The caller is gone.
                    Err(e) if e.kind() == io::ErrorKind::BrokenPipe => return Ok(()),
                    Err(e) => return Err(e),
                }
            } else if from != 0 {
                let most = left.map_or(buffer.len(), |left: usize| left.min(buffer.len()));
                match self.from.read(&mut buffer[..most]) {
                    Ok(0) => return Ok(()),
                    Ok(n) => {
                        (self.hear)(&buffer[..n]);
                        waiting = 0..n;
                        left = left.map(|left| left - n);
                    }
                    Err(e) if is_for_now(&e) => {}
                    Err(e) => return Err(e),
                }
            }
            if left.is_none() && has_ended()? {
                left = Some(self.in_pipe()?);
            }
        }
        Ok(())
    }

    /// Waits a tick at most. Gives what is to say about the pipe, which is not asked while something waits to go on, and
    /// about the caller's side, which is always asked whether it is still there.
    fn poll(&self, is_waiting: bool) -> io::Result<(libc::c_short, libc::c_short)> {
        let ask = |fd, events| libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        let from = if is_waiting {
            -1
        } else {
            self.from.as_raw_fd()
        };
        let room = if is_waiting { libc::POLLOUT } else { 0 };
        let mut both = [ask(from, libc::POLLIN), ask(self.to.as_raw_fd(), room)];
        // SAFETY: two valid pollfds, which outlive the call.
        if unsafe { libc::poll(both.as_mut_ptr(), 2, TICK) } < 0 {
            let e = io::Error::last_os_error();
            return if is_for_now(&e) { Ok((0, 0)) } else { Err(e) };
        }
        Ok((both[0].revents, both[1].revents))
    }

    /// How many bytes lie in the pipe.
    fn in_pipe(&self) -> io::Result<usize> {
        let mut bytes: libc::c_int = 0;
        // SAFETY: the request writes one int, and the pointer is to one that outlives the call.
        if unsafe { libc::ioctl(self.from.as_raw_fd(), libc::FIONREAD, &mut bytes) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(bytes.max(0) as usize)
    }
}

/// A signal came between, or the caller's side is one that says so instead of making the writer wait.
fn is_for_now(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
    )
}

/// What a descriptor leads to.
fn place(fd: BorrowedFd) -> io::Result<(u64, u64)> {
    let meta = File::from(fd.try_clone_to_owned()?).metadata()?;
    Ok((meta.dev(), meta.ino()))
}
