//! Taking back a release that is not out: only what this run has made, and only while it still is as this run made it.

use super::checks::Plan;
use crate::fail::{Fail, OrBroken, Res, broken, refused};
use crate::git;
use crate::project::Project;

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
        let before = read(p, name)?;
        let done = change();
        self.written.push(Written {
            name: name.into(),
            before,
            after: read(p, name)?,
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
            if read(p, &w.name)? != w.after {
                return Err(refused(format!(
                    "{} was changed while the release was made",
                    w.name
                )));
            }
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
        for w in &self.written {
            let now = read(p, &w.name)?;
            if now == w.after {
                std::fs::write(p.root.join(&w.name), &w.before)
                    .or_broken(|| format!("cannot write {}", w.name))?;
            } else if now != w.before {
                left.push(format!(
                    "{} holds a change of somebody else and stays as it is, with the version {}",
                    w.name, plan.version
                ));
            }
        }
        let mut changes = git::changes(&p.root)?;
        changes.retain(|line| !line.get(3..).is_some_and(|name| self.wrote(name)));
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

fn read(p: &Project, name: &str) -> Res<Vec<u8>> {
    std::fs::read(p.root.join(name)).or_broken(|| format!("cannot read {name}"))
}
