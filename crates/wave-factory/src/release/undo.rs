//! Taking back a release that is not out: only what this run has made, and only while it still is as this run made it.

use super::checks::{Plan, link_in};
use crate::fail::{Fail, OrBroken, Res, broken, refused};
use crate::git;
use crate::project::Project;
use crate::shell;
use std::io::ErrorKind;

/// What a run has done so far.
#[derive(Default)]
pub struct Work {
    written: Vec<Written>,
    /// Set just before the commit is made, because a stopped git may have made it all the same.
    pub committing: bool,
    /// The hash of the tag's object.
    pub tag: Option<String>,
}

/// A file this run has changed.
struct Written {
    name: String,
    before: Vec<u8>,
    after: Vec<u8>,
}

impl Work {
    /// Lets `change` change the file and keeps what it was and what it is now.
    pub fn write(&mut self, p: &Project, name: &str, change: impl FnOnce() -> Res<()>) -> Res<()> {
        let there = || read(p, name)?.ok_or_else(|| broken(format!("{name} is gone")));
        let before = there()?;
        let done = change();
        self.written.push(Written {
            name: name.into(),
            before,
            after: there()?,
        });
        done
    }

    pub fn wrote(&self, name: &str) -> bool {
        self.written.iter().any(|w| w.name == name)
    }

    /// Refuses when somebody else has changed a file of the release since this run wrote it: that change was neither
    /// tested nor scanned.
    pub fn unchanged(&self, p: &Project) -> Res<()> {
        for w in &self.written {
            let what = match read(p, &w.name)? {
                Some(now) if now == w.after => continue,
                Some(_) => "changed",
                None => "removed",
            };
            return Err(refused(format!(
                "{} was {what} while the release was made",
                w.name
            )));
        }
        Ok(())
    }

    /// Undoes tag, commit and versions, and puts what became of them before the reason.
    pub fn take_back(&self, p: &Project, plan: &Plan, why: Fail) -> Fail {
        match self.undo(p, plan) {
            Ok(left) if left.is_empty() => {
                why.after("nothing was published, and the checkout is as it was")
            }
            Ok(left) => why.after(&format!("nothing was published; {}", left.join("; "))),
            Err(e) => broken(format!(
                "nothing was published ({why}), but the checkout could not be put back to {}: {e}",
                &plan.head[..12]
            )),
        }
    }

    /// Gives what is not as it was, because it is not this run's.
    fn undo(&self, p: &Project, plan: &Plan) -> Res<Vec<String>> {
        let mut left = Vec::new();
        if let Some(hash) = &self.tag {
            let name = format!("refs/tags/{}", plan.tag());
            git::read(&p.root, &["update-ref", "-d", &name, hash])?;
        }
        if git::head(&p.root)? != plan.head {
            let theirs = format!("{} has got another commit meanwhile", plan.main);
            if !self.committing {
                left.push(format!("{theirs}, and it stays"));
            } else if is_ours(p, plan)? {
                // Only the commit goes; the files are put back below, one by one, and what a hook made stays.
                git::read(&p.root, &["reset", "--quiet", "--mixed", &plan.head])?;
            } else {
                return Err(broken(theirs));
            }
        }
        // One that cannot be put back does not keep the others from it.
        let mut stuck = Vec::new();
        let mut theirs = Vec::new();
        for w in &self.written {
            match put_back(p, w) {
                Ok(true) => {}
                Ok(false) => {
                    theirs.push(&*w.name);
                    left.push(format!(
                        "{} holds a change of somebody else and stays as it is, with the version {}",
                        w.name, plan.version
                    ));
                }
                Err(why) => stuck.push((shell::quote(&w.name), why.to_string())),
            }
        }
        if !stuck.is_empty() {
            let (names, whys): (Vec<_>, Vec<_>) = stuck.into_iter().unzip();
            left.splice(0..0, whys);
            return Err(broken(format!(
                "{}. When the cause is gone, run in {}: git restore -- {}",
                left.join("; "),
                p.root.display(),
                names.join(" ")
            )));
        }
        let mut changes = git::changes(&p.root)?;
        // A file that was put back can still differ, in its mode when the build had removed it.
        changes.retain(|line| !line.get(3..).is_some_and(|name| theirs.contains(&name)));
        if !changes.is_empty() {
            left.push(format!("left over: {}", git::shorten(&changes)));
        }
        Ok(left)
    }
}

/// Whether main's newest commit is this release's own, directly on what was checked.
fn is_ours(p: &Project, plan: &Plan) -> Res<bool> {
    let subject = git::read(
        &p.root,
        &["log", "-1", "--no-show-signature", "--format=%s"],
    )?;
    Ok(subject == plan.title() && git::parents(&p.root, "HEAD")? == [&plan.head[..]])
}

/// Gives the file its old text. A file that is gone gets it too: nobody's work is lost with that. False when it holds a
/// change that is not this run's, and then it stays.
fn put_back(p: &Project, w: &Written) -> Res<bool> {
    // Writing would go through a link that the build has put there, to a file that is none of ours.
    match link_in(&p.root, &w.name) {
        Ok(None) => {}
        Ok(Some(link)) => {
            return Err(broken(format!(
                "{} is a link now, so {} cannot be put back",
                link.display(),
                w.name
            )));
        }
        // The file, or a folder on the way to it: it is made anew below.
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e).or_broken(|| format!("cannot read {}", w.name)),
    }
    let now = read(p, &w.name)?;
    if now.as_ref() == Some(&w.before) {
        return Ok(true);
    }
    if now.is_some_and(|now| now != w.after) {
        return Ok(false);
    }
    let path = p.root.join(&w.name);
    path.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&path, &w.before))
        .or_broken(|| format!("cannot write {}", w.name))?;
    Ok(true)
}

/// None when the file is gone.
fn read(p: &Project, name: &str) -> Res<Option<Vec<u8>>> {
    match std::fs::read(p.root.join(name)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        read => read.map(Some).or_broken(|| format!("cannot read {name}")),
    }
}
