//! The pictures of a wave's changes, before and after each. The page gets addresses, and an address names nothing: it
//! holds a hash, which is compared with those of the pictures that git tells of.

use super::addresses::Address;
use super::commits::Commit;
use super::folder::{Folder, opened};
use super::{At, Change, Wave};
use crate::git::read_most;
use crate::redact::Redactor;
use crate::secrets;
use crate::source::Source;
use serde::Serialize;
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::Path;

/// The most bytes of a picture. The address of a larger one is not given out.
pub const MOST: usize = 20 << 20;
/// The first bytes tell what it is. A drawing can have a long comment before it begins.
const HEAD: usize = 16 << 10;
/// Drawings are texts and are searched for what is to stay hidden. That takes about a second for 5 MB, and every other
/// answer waits for it: so this many bytes for one drawing, and for all of one answer.
const DRAWING: usize = 1 << 20;
const DRAWINGS: u64 = 2 * DRAWING as u64;

const ENDINGS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "bmp"];
const SVG: &str = "image/svg+xml";

/// What a pointer of git LFS begins with. It stands in git in the place of the picture itself.
const LFS: &str = "version https://git-lfs.github.com/spec/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Before,
    After,
}

/// The first bytes of a file on one side of a change, and how many it has.
#[derive(Debug, PartialEq, Eq)]
pub struct Blob {
    pub bytes: Vec<u8>,
    pub size: u64,
}

#[derive(Serialize, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    before: Option<Shown>,
    after: Option<Shown>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
struct Shown {
    url: Option<String>,
    bytes: u64,
    /// Why there is no address.
    #[serde(skip_serializing_if = "Option::is_none")]
    why: Option<Why>,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Why {
    Large,
    /// Git has only a pointer of git LFS. `bytes` is what the pointer says of the picture.
    Lfs,
}

/// What the first bytes of a file say it is.
fn kind_of(head: &[u8]) -> Option<&'static str> {
    let has = |at: usize, mark: &[u8]| head.get(at..).is_some_and(|rest| rest.starts_with(mark));
    if has(0, b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if has(0, b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if has(0, b"GIF87a") || has(0, b"GIF89a") {
        Some("image/gif")
    } else if has(0, b"RIFF") && has(8, b"WEBP") {
        Some("image/webp")
    } else if is_avif(head) {
        Some("image/avif")
    } else if is_bmp(head) {
        Some("image/bmp")
    } else {
        is_svg(head).then_some(SVG)
    }
}

/// The first box names the kinds of file that this one is: the main one, a version, and further ones.
fn is_avif(head: &[u8]) -> bool {
    let Some((length, rest)) = head.split_first_chunk::<4>() else {
        return false;
    };
    let length = usize::try_from(u32::from_be_bytes(*length)).unwrap_or(usize::MAX);
    let own = rest.get(..length.saturating_sub(4).min(rest.len()));
    let kinds = own.and_then(|own| own.strip_prefix(b"ftyp"));
    let mut kinds = kinds.into_iter().flat_map(|k| k.as_chunks::<4>().0);
    kinds.any(|k| matches!(k, b"avif" | b"avis"))
}

/// Two letters alone begin many a text: the length of the second header has to be one that exists.
fn is_bmp(head: &[u8]) -> bool {
    let length = head.get(14..18).map(|b| [b[0], b[1], b[2], b[3]]);
    let known = [12, 16, 40, 52, 56, 64, 108, 124];
    head.starts_with(b"BM") && length.is_some_and(|l| known.contains(&u32::from_le_bytes(l)))
}

/// An XML text whose first element is `svg`.
fn is_svg(head: &[u8]) -> bool {
    let text = String::from_utf8_lossy(head);
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    loop {
        let end = match rest {
            r if r.starts_with("<?") => "?>",
            r if r.starts_with("<!--") => "-->",
            // One with declarations of its own has further brackets inside.
            r if r.starts_with("<!DOCTYPE svg")
                && !r.split('>').next().unwrap_or("").contains('[') =>
            {
                ">"
            }
            r => {
                let name = r.strip_prefix("<svg");
                return name
                    .is_some_and(|n| n.starts_with(|c: char| c.is_whitespace() || c == '>'));
            }
        };
        let Some((_, behind)) = rest.split_once(end) else {
            return false;
        };
        rest = behind.trim_start();
    }
}

/// The most bytes that are given out of a picture of this kind.
fn most(kind: &str) -> usize {
    if kind == SVG { DRAWING } else { MOST }
}

/// The size of the picture that a pointer of git LFS stands for.
fn of_lfs(head: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.strip_prefix(LFS)?.lines();
    lines.find_map(|l| l.strip_prefix("size ")?.parse().ok())
}

/// What a commit has at a path, or what it had there before: for a merge that is what its first parent has.
pub fn blob_of(repo: &Path, c: &Commit, side: Side, path: &OsStr, most: usize) -> Option<Blob> {
    let revision = match side {
        Side::Before => format!("{}^1", c.hash),
        Side::After => c.hash.clone(),
    };
    blob(repo, &revision, path, most)
}

/// The same for a file that is changed and not committed.
pub fn blob_in(f: &Folder, side: Side, path: &OsStr, most: usize) -> Option<Blob> {
    if side == Side::Before {
        return blob(&f.path, "HEAD", path, most);
    }
    let (file, meta) = opened(&f.path, path)?;
    let mut bytes = Vec::new();
    file.take(most as u64).read_to_end(&mut bytes).ok()?;
    let size = meta.len();
    Some(Blob { bytes, size })
}

/// None where the revision has no such file.
pub fn blob(repo: &Path, revision: &str, path: &OsStr, most: usize) -> Option<Blob> {
    let mut name = OsString::from(format!("{revision}:"));
    name.push(path);
    let ask = |how: &str, most: usize| {
        let args = [OsStr::new("cat-file"), OsStr::new(how), &name];
        read_most(repo, &args, most).ok()
    };
    let (size, _) = ask("-s", 32)?;
    let size = String::from_utf8_lossy(&size).trim().parse().ok()?;
    let (bytes, _) = ask("blob", most)?;
    Some(Blob { bytes, size })
}

impl Change<'_> {
    fn blob(&self, src: &dyn Source, side: Side, most: usize) -> Option<Blob> {
        match self.at {
            At::Commit(commit) => src.blob(commit, side, &self.file.path, most),
            At::Folder(folder) => src.open_blob(folder, side, &self.file.path, most),
        }
    }

    /// What stands for one side of this change in an address.
    fn key(&self, side: Side) -> String {
        let place = match self.at {
            At::Commit(commit) => ("commit", &commit.hash),
            At::Folder(folder) => ("open", &folder.lane),
        };
        crate::settings::mark((place, &self.file.path, side))
    }

    /// Whether the name is a picture's, and nothing in it is to stay hidden: a picture itself cannot be redacted.
    fn may_be_a_picture(&self, red: &Redactor) -> bool {
        let name = self.file.path.to_string_lossy();
        let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        ENDINGS.contains(&ending.to_ascii_lowercase().as_str())
            && !secrets::is_secret_file(&name)
            && !red.holds_hidden(&name)
    }

    /// The pictures of this change, None when it is of another file. Nothing is said of a drawing that is beyond their limit.
    pub fn picture(
        &self,
        red: &Redactor,
        src: &dyn Source,
        given: &mut Given,
    ) -> Result<Option<Picture>, TooMany> {
        if !self.may_be_a_picture(red) {
            return Ok(None);
        }
        let mut picture = Picture::default();
        let mut addresses = Vec::new();
        for side in [Side::Before, Side::After] {
            let Some(blob) = self.blob(src, side, HEAD) else {
                continue;
            };
            let bytes = blob.size;
            let shown = if let Some(bytes) = of_lfs(&blob.bytes) {
                Shown {
                    url: None,
                    bytes,
                    why: Some(Why::Lfs),
                }
            } else {
                // One side that is no picture makes the whole change one of another kind.
                let Some(kind) = kind_of(&blob.bytes) else {
                    return Ok(None);
                };
                let is_large = bytes > most(kind) as u64;
                if kind == SVG && !is_large {
                    given.drawn += bytes;
                    if given.drawn > DRAWINGS {
                        return Err(TooMany);
                    }
                    let whole = self.blob(src, side, DRAWING);
                    if whole.is_none_or(|b| red.holds_hidden(&String::from_utf8_lossy(&b.bytes))) {
                        return Ok(None);
                    }
                }
                let key = (!is_large).then(|| self.key(side));
                let url = key.as_ref();
                let url = url.map(|key| format!("/api/picture?run={}&key={key}", src.id()));
                addresses.extend(key.map(|key| (key, Address::of(self, side))));
                Shown {
                    url,
                    bytes,
                    why: is_large.then_some(Why::Large),
                }
            };
            match side {
                Side::Before => picture.before = Some(shown),
                Side::After => picture.after = Some(shown),
            }
        }
        given.addresses.extend(addresses);
        let is_there = picture.before.is_some() || picture.after.is_some();
        Ok(is_there.then_some(picture))
    }
}

/// The drawings of one answer are more than are searched.
pub struct TooMany;

/// What one answer has given out so far.
#[derive(Default)]
pub struct Given {
    /// The bytes of the drawings that were read for it.
    drawn: u64,
    pub addresses: Vec<(String, Address)>,
}

/// The picture with its kind, None for what may not be given out.
pub fn checked(red: &Redactor, blob: Blob) -> Option<(&'static str, Vec<u8>)> {
    let kind = kind_of(&blob.bytes[..blob.bytes.len().min(HEAD)])?;
    let is_hidden = || kind == SVG && red.holds_hidden(&String::from_utf8_lossy(&blob.bytes));
    (blob.size <= most(kind) as u64 && !is_hidden()).then_some((kind, blob.bytes))
}

impl Wave {
    /// Where the address with this key leads, if this wave's changes gave it out.
    pub fn address(&self, red: &Redactor, key: &str) -> Option<Address> {
        let changes = self.changes(red);
        let (change, side) = changes
            .iter()
            .flat_map(|c| [(c, Side::Before), (c, Side::After)])
            .find(|(c, side)| c.may_be_a_picture(red) && c.key(*side) == key)?;
        Some(Address::of(change, side))
    }
}
