//! Where the address of a picture leads. The page gets addresses, and an address names nothing: it is looked up here among
//! those that were given out, else among the pictures that git tells of. Looking them up in git reads the whole wave.

use super::pictures::{Side, checked};
use super::{At, Change, Commit, Folder, Wave};
use crate::ctx::Ctx;
use crate::gitfiles::GitFiles;
use crate::live::now_ms;
use crate::redact::Redactor;
use crate::runs;
use crate::source::Source;
use std::collections::HashMap;
use std::ffi::OsString;

/// The most addresses that are remembered. One answer gives out two for each of its changes at most.
const MOST: usize = 4 * super::CHANGES;

/// A change without its files, which are the same for all the addresses of one commit or folder.
#[derive(Clone, Debug)]
enum Place {
    Commit(Commit),
    Folder(Folder),
}

#[derive(Clone, Debug)]
pub struct Address {
    place: Place,
    path: OsString,
    side: Side,
}

/// The addresses given out for one run.
#[derive(Default)]
pub struct Addresses {
    run: String,
    all: HashMap<String, Address>,
}

impl Addresses {
    pub fn remember(&mut self, run: &str, new: Vec<(String, Address)>) {
        // Those of another wave go with it; those that go too early are looked up again.
        if self.run != run || self.all.len() + new.len() > MOST {
            self.run = run.into();
            self.all.clear();
        }
        self.all.extend(new.into_iter().take(MOST));
    }

    pub fn find(&self, run: &str, key: &str) -> Option<Address> {
        let all = Some(&self.all).filter(|_| self.run == run)?;
        all.get(key).cloned()
    }
}

impl Address {
    pub(super) fn of(change: &Change, side: Side) -> Address {
        let place = match change.at {
            At::Commit(c) => Place::Commit(Commit {
                files: Vec::new(),
                ..c.clone()
            }),
            At::Folder(f) => Place::Folder(f.bare()),
        };
        Address {
            place,
            path: change.file.path.clone(),
            side,
        }
    }

    /// Whether it still means what it meant when it was given out: what a folder has not committed changes with its last
    /// commit.
    fn holds(&self) -> bool {
        match &self.place {
            Place::Commit(_) => true,
            Place::Folder(f) => {
                let head = GitFiles::of(&f.path).and_then(|git| git.head());
                head.is_some() && head == f.head
            }
        }
    }

    /// The bytes with their kind. All that was looked at before the address was given out is looked at again: a file in a
    /// folder can have changed since.
    fn open(&self, red: &Redactor, src: &dyn Source) -> Option<(&'static str, Vec<u8>)> {
        let most = super::pictures::MOST;
        let blob = match &self.place {
            Place::Commit(c) => src.blob(c, self.side, &self.path, most),
            Place::Folder(f) => src.open_blob(f, self.side, &self.path, most),
        };
        checked(red, blob?)
    }
}

/// The picture of an address that was given out before, at once. None when it is not remembered or means something else by
/// now; within that None when there is no such picture any more.
pub fn remembered(
    ctx: &Ctx,
    src: &dyn Source,
    key: &str,
) -> Option<Option<(&'static str, Vec<u8>)>> {
    let address = ctx.kept.address(src.id(), key)?;
    address.holds().then(|| address.open(&ctx.rules.red, src))
}

/// The picture of any address that the changes of a run have.
pub fn picture(ctx: &Ctx, src: &dyn Source, key: &str) -> Option<(&'static str, Vec<u8>)> {
    if let Some(found) = remembered(ctx, src, key) {
        return found;
    }
    let red = &ctx.rules.red;
    let wave = Wave::read(&ctx.project, src, &runs::describe(red, src, now_ms()));
    let address = wave.address(red, key)?;
    let picture = address.open(red, src);
    let new = vec![(key.to_string(), address)];
    ctx.kept.remember_addresses(src.id(), new);
    picture
}
