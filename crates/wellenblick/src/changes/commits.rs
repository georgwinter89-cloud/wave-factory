//! The commits of a wave's branches with the files they changed, and one file's patch out of one of them.

use super::desk::{self, Main};
use super::{Patch, Touched};
use crate::git::{read_most, read_parts};
use crate::gitlog::{COMMITS, of_branch, rails};
use crate::long::LONG;
use crate::plan::Plan;
use crate::runs::since;
use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use wave_factory::git::WAVE_AGENT;

/// The most bytes of one branch's log.
const LOG: usize = 16 << 20;

/// The most bytes read of one patch: one more than the page gets, so that the text is cut at the end of a line.
pub const ONE: usize = LONG + 1;

/// How every diff is made: as git itself makes it, whatever the user's settings add to that. A renamed file is one that
/// went and one that came.
pub const PLAIN: [&str; 6] = [
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-renames",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// The mark before each commit, its full and its short hash, its time, its parents, who made it, its subject.
fn format() -> String {
    format!(
        "--format=%x01%H%x00%h%x00%ct%x00%P%x00\
         %(trailers:key={WAVE_AGENT},valueonly,separator=%x2C)%x00%s"
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Commit {
    /// The lane whose branch it is on, or the integrator; empty on the main branch.
    pub lane: String,
    pub hash: String,
    pub short: String,
    /// In seconds.
    pub time: i64,
    pub merge: bool,
    /// What its `Wave-Agent` lines name, with commas between them.
    pub agent: String,
    pub subject: String,
    pub files: Vec<Touched>,
}

impl Commit {
    /// The desk made it itself, beside the wave.
    pub fn on_main(&self) -> bool {
        self.lane.is_empty()
    }

    /// The same without its files.
    pub fn bare(&self) -> Commit {
        Commit {
            lane: self.lane.clone(),
            hash: self.hash.clone(),
            short: self.short.clone(),
            time: self.time,
            merge: self.merge,
            agent: self.agent.clone(),
            subject: self.subject.clone(),
            files: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Commits {
    pub list: Vec<Commit>,
    /// There are more.
    pub cut: bool,
}

/// Every commit of the wave's branches from its first commit on, and those that the desk made meanwhile. One that a later
/// lane inherited belongs to the first branch that has it.
pub fn commits(repo: &Path, plan: &Plan, main: &Main) -> Result<Commits, String> {
    let (mut out, mut seen) = (Commits::default(), HashSet::new());
    for (rail, branch) in rails(repo, plan)? {
        // A lane may work longer than the board shows: only where nothing else bounds the log the time does.
        let since = format!("--since=@{}", since(main.start).max(0) / 1000);
        let (found, cut) = of_branch(plan, &branch, |range, is_whole| {
            log(repo, range, is_whole.then_some(since.as_str()))
        })?;
        out.cut |= cut;
        let new = found.into_iter().filter(|c| seen.insert(c.hash.clone()));
        out.list.extend(new.map(|c| Commit {
            lane: rail.clone(),
            ..c
        }));
    }
    // Without them the list is not whole, and says so.
    let (own, cut) = desk::commits(repo, plan, main, &seen).unwrap_or((Vec::new(), true));
    out.cut |= cut;
    out.list.extend(own);
    // A merge changes what the lanes changed; only what it did on top of them is its own.
    let merges: Vec<&str> = out
        .list
        .iter()
        .filter(|c| c.merge)
        .map(|c| &*c.hash)
        .collect();
    if !merges.is_empty() {
        let own = log_of(repo, &["--remerge-diff"], &merges);
        let (own, cut) = own.unwrap_or((Vec::new(), true));
        out.cut |= cut;
        for c in out.list.iter_mut().filter(|c| c.merge) {
            c.files = found(&own, &c.hash).map_or(Vec::new(), |m| m.files.clone());
        }
    }
    Ok(out)
}

/// The oldest commit first.
fn log(repo: &Path, range: &str, since: Option<&str>) -> Result<(Vec<Commit>, bool), String> {
    let most = (COMMITS + 1).to_string();
    let how = ["log", "--first-parent", "--diff-merges=off", "-n", &most];
    let args = [&how[..], since.as_slice(), &[range]].concat();
    let (text, short) = numbers(repo, &args)?;
    let mut all = parse(&text);
    let cut = short || all.len() > COMMITS;
    all.truncate(COMMITS);
    all.reverse();
    Ok((all, cut))
}

pub fn found<'a>(all: &'a [Commit], hash: &str) -> Option<&'a Commit> {
    all.iter().find(|c| c.hash == hash)
}

/// These commits and no other ones. With `--remerge-diff` a merge has what it changed itself: its files against those the
/// merge would have given without anybody's hand.
pub fn log_of(repo: &Path, how: &[&str], hashes: &[&str]) -> Result<(Vec<Commit>, bool), String> {
    let args = [&["log", "--no-walk=unsorted"], how, hashes].concat();
    let (text, short) = numbers(repo, &args)?;
    Ok((parse(&text), short))
}

fn numbers(repo: &Path, args: &[&str]) -> Result<(Vec<u8>, bool), String> {
    let (command, rest) = args.split_at(1);
    let format = format();
    let all = [
        command,
        &PLAIN[..],
        &["--numstat", "-z", &format],
        rest,
        &["--"],
    ]
    .concat();
    let all: Vec<&OsStr> = all.into_iter().map(OsStr::new).collect();
    read_parts(repo, &all, LOG)
}

fn parse(text: &[u8]) -> Vec<Commit> {
    let mut out: Vec<Commit> = Vec::new();
    let mut fields = text.split(|b| *b == 0);
    while let Some(field) = fields.next() {
        if let Some(hash) = field.strip_prefix(b"\x01") {
            let mut next =
                || String::from_utf8_lossy(fields.next().unwrap_or_default()).into_owned();
            let (short, time, parents, agent, subject) = (next(), next(), next(), next(), next());
            let Ok(time) = time.parse() else { continue };
            out.push(Commit {
                lane: String::new(),
                hash: String::from_utf8_lossy(hash).into_owned(),
                short,
                time,
                merge: parents.split_whitespace().count() > 1,
                agent,
                subject,
                files: Vec::new(),
            });
        } else if let (Some(c), Some(file)) = (out.last_mut(), touched(field)) {
            c.files.push(file);
        }
    }
    out
}

/// `12\t3\tpath`, or `-\t-\tpath` for a binary file. The first one of a commit stands after a line end.
pub fn touched(field: &[u8]) -> Option<Touched> {
    let field = field.strip_prefix(b"\n").unwrap_or(field);
    let mut parts = field.splitn(3, |b| *b == b'\t');
    let mut number = || std::str::from_utf8(parts.next()?).ok();
    let (added, removed) = (number()?, number()?);
    let path = parts.next().filter(|p| !p.is_empty())?;
    Some(Touched {
        path: OsString::from(OsStr::from_bytes(path)),
        added: added.parse().ok(),
        removed: removed.parse().ok(),
    })
}

/// One file's part of a commit.
pub fn patch_of(repo: &Path, c: &Commit, path: &OsStr) -> Option<Patch> {
    let merges = if c.merge {
        "--remerge-diff"
    } else {
        "--diff-merges=off"
    };
    let how = ["--literal-pathspecs", "show", "--format=", merges];
    let mut args: Vec<&OsStr> = how.iter().chain(&PLAIN).map(OsStr::new).collect();
    args.extend([OsStr::new(&c.hash), OsStr::new("--"), path]);
    first_file(read_most(repo, &args, ONE).ok()?)
}

/// The part of the first path. That may since have become a folder, and then git names every file in it. A file that
/// became a link has two parts, one that goes and one that comes.
pub fn first_file((bytes, cut): (Vec<u8>, bool)) -> Option<Patch> {
    let text = String::from_utf8_lossy(&bytes);
    let text = text.trim_start_matches('\n');
    let head = text.lines().next()?;
    let other = text
        .match_indices("\ndiff --git ")
        .map(|(at, _)| at + 1)
        // Where the text is cut in the middle of a head, nobody can say whose it is.
        .find(|at| text[*at..].lines().next() != Some(head));
    let is_cut = cut && other.is_none_or(|at| !text[at..].contains('\n'));
    Some((text[..other.unwrap_or(text.len())].to_string(), is_cut))
}
