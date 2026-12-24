//! Taking back what a protection that failed has already written into a project.

use super::remove as remove_entry;
use crate::fail::Res;
use crate::files;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What one call of `protect` has made and changed, in that order.
#[derive(Debug, Default)]
pub struct Undo {
    done: Vec<Done>,
}

#[derive(Debug)]
enum Done {
    /// A folder that was not there before.
    Folder(PathBuf),
    File(Changed),
}

#[derive(Debug)]
struct Changed {
    file: PathBuf,
    /// None when the file was not there.
    before: Option<String>,
    /// None when somebody else has changed it at the same time.
    after: Option<String>,
    ours: Ours,
}

/// What of the file is this call's own, for the case that somebody else has changed the rest since.
#[derive(Debug)]
pub enum Ours {
    /// Our entry in the settings of the project with this main checkout.
    Entry(PathBuf),
    /// One line of a list.
    Line(String),
}

impl Undo {
    pub fn made(&mut self, folder: &Path) {
        self.done.push(Done::Folder(folder.into()));
    }

    /// `file` is the path without links: another file is put in its place. `after` is None when more has changed since `before`
    /// than `ours`.
    pub fn changed(
        &mut self,
        file: &Path,
        before: Option<String>,
        after: Option<String>,
        ours: Ours,
    ) {
        self.done.push(Done::File(Changed {
            file: file.into(),
            before,
            after,
            ours,
        }));
    }

    /// Puts back what was there, the last change first. Gives what stays and why, for the message.
    pub fn back(self) -> Vec<String> {
        let mut stays = Vec::new();
        for done in self.done.into_iter().rev() {
            match done {
                Done::Folder(folder) => match std::fs::remove_dir(&folder) {
                    // One that holds something by now is somebody else's as well.
                    Err(e)
                        if !matches!(
                            e.kind(),
                            ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound
                        ) =>
                    {
                        stays.push(format!("the folder {} stays ({e})", folder.display()));
                    }
                    _ => {}
                },
                Done::File(changed) => {
                    if let Err(e) = changed.back() {
                        let what = match changed.ours {
                            Ours::Entry(_) => "entry",
                            Ours::Line(_) => "line",
                        };
                        stays.push(format!(
                            "the {what} in {} stays ({e})",
                            changed.file.display()
                        ));
                    }
                }
            }
        }
        stays
    }
}

impl Changed {
    fn back(&self) -> Res<()> {
        let Some(now) = files::text(&self.file)? else {
            return Ok(());
        };
        let is_untouched = self.after.as_ref() == Some(&now);
        match (&self.before, &self.ours) {
            (None, _) if is_untouched => files::remove(&self.file),
            (Some(before), _) if is_untouched => self.write(before),
            (_, Ours::Entry(root)) => remove_entry(root).map(drop),
            (_, Ours::Line(line)) => self.write(&without(&now, line)),
        }
    }

    fn write(&self, text: &str) -> Res<()> {
        let mode = files::mode(&self.file).unwrap_or(0o600);
        files::replace_as(&self.file, text, mode)
    }
}

/// The text without the last line that is this one: ours was added at the end.
fn without(text: &str, line: &str) -> String {
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    if let Some(at) = lines.iter().rposition(|l| l.trim() == line) {
        lines.remove(at);
    }
    lines.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::claude::KEY;

    /// Claude Code or the owner may write between the change and the failure: that stays, and only what is ours goes.
    #[test]
    fn what_somebody_else_has_changed_since_stays() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (folder, exclude) = (root.join(".claude"), root.join("exclude"));
        let settings = folder.join("settings.local.json");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(&settings, "{\"theirs\": 1}\n").unwrap();
        std::fs::write(&exclude, "/ours\n/theirs\n").unwrap();
        let mut undo = Undo::default();
        undo.made(&folder);
        undo.changed(
            &exclude,
            None,
            Some("/ours\n".into()),
            Ours::Line("/ours".into()),
        );
        let after = format!("{{\"env\": {{\"{KEY}\": \"x\"}}}}\n");
        undo.changed(&settings, None, Some(after), Ours::Entry(root.clone()));
        assert_eq!(undo.back(), Vec::<String>::new());
        let text = |path: &Path| std::fs::read_to_string(path).unwrap();
        assert_eq!(text(&settings), "{\"theirs\": 1}\n");
        assert_eq!(text(&exclude), "/theirs\n");
    }

    /// Between the look before the change and the one after it somebody else may have written as well.
    #[test]
    fn what_came_at_the_same_time_stays() {
        let dir = tempfile::tempdir().unwrap();
        let exclude = dir.path().join("exclude");
        std::fs::write(&exclude, "/theirs\n/ours\n").unwrap();
        let mut undo = Undo::default();
        undo.changed(&exclude, None, None, Ours::Line("/ours".into()));
        assert_eq!(undo.back(), Vec::<String>::new());
        assert_eq!(std::fs::read_to_string(&exclude).unwrap(), "/theirs\n");
    }

    /// A file that is gone by itself is as good as taken back, and one that cannot be is named.
    #[test]
    fn what_cannot_be_taken_back_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let (gone, folder) = (dir.path().join("gone"), dir.path().join("folder"));
        std::fs::create_dir(&folder).unwrap();
        let mut undo = Undo::default();
        for file in [&gone, &folder] {
            undo.changed(file, None, Some(String::new()), Ours::Line("/ours".into()));
        }
        let stays = undo.back();
        assert_eq!(stays.len(), 1, "{stays:?}");
        assert!(stays[0].starts_with(&format!("the line in {} stays (", folder.display())));
    }
}
