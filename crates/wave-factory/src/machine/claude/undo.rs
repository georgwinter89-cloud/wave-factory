//! Taking back what a protection that failed has already written into a project.

use super::remove as remove_entry;
use crate::fail::{Res, broken};
use crate::files;
use crate::git::Excluded;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What one call of `protect` has made and changed.
#[derive(Debug, Default)]
pub struct Undo {
    /// In git's list of what it leaves out.
    pub excluded: Excluded,
    /// The settings' folder, when it was not there before.
    folder: Option<PathBuf>,
    settings: Option<Changed>,
}

/// The file of the settings.
#[derive(Debug)]
struct Changed {
    file: PathBuf,
    /// None when the file was not there.
    before: Option<String>,
    after: Option<String>,
    ours: Ours,
}

/// What of the file is this call's own, for the case that somebody else has changed the rest since.
#[derive(Debug)]
pub enum Ours {
    /// Our entry in the settings of the project with this main checkout.
    Entry(PathBuf),
}

impl Undo {
    pub fn made(&mut self, folder: &Path) {
        self.folder = Some(folder.into());
    }

    /// `file` is the path without links: another file is put in its place.
    pub fn changed(
        &mut self,
        file: &Path,
        before: Option<String>,
        after: Option<String>,
        ours: Ours,
    ) {
        self.settings = Some(Changed {
            file: file.into(),
            before,
            after,
            ours,
        });
    }

    /// Puts back what was there. Gives what stays and why, for the message.
    pub fn back(self) -> Vec<String> {
        let mut stays = Vec::new();
        let mut note = |what: &str, path: &Path, taken: Res<()>| {
            if let Err(e) = taken {
                stays.push(format!("the {what} {} stays ({e})", path.display()));
            }
        };
        if let Some(settings) = &self.settings {
            note("entry in", &settings.file, settings.back());
        }
        note("line in", &self.excluded.file, take_out(&self.excluded));
        // They are empty only now.
        for folder in self.folder.iter().chain(&self.excluded.folder) {
            note("folder", folder, remove_folder(folder));
        }
        stays
    }
}

/// One that holds something by now is somebody else's as well.
fn remove_folder(folder: &Path) -> Res<()> {
    match std::fs::remove_dir(folder) {
        Err(e) if !matches!(e.kind(), ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound) => {
            Err(broken(e.to_string()))
        }
        _ => Ok(()),
    }
}

impl Changed {
    fn back(&self) -> Res<()> {
        let Some(now) = files::text(&self.file)? else {
            return Ok(());
        };
        let Ours::Entry(root) = &self.ours;
        match &self.before {
            _ if self.after.as_ref() != Some(&now) => remove_entry(root).map(drop),
            None => files::remove(&self.file),
            Some(before) => write(&self.file, before),
        }
    }
}

fn write(file: &Path, text: &str) -> Res<()> {
    let mode = files::mode(file).unwrap_or(0o600);
    files::replace_as(file, text, mode)
}

/// Takes exactly our text out of git's list as that is by now.
fn take_out(ours: &Excluded) -> Res<()> {
    let now = files::text(&ours.file)?;
    match now.as_deref().and_then(|now| without(now, ours)) {
        Some(left) if left.is_empty() && ours.is_new => files::remove(&ours.file),
        Some(left) if Some(&left) != now.as_ref() => write(&ours.file, &left),
        _ => Ok(()),
    }
}

/// None when it is gone. When somebody has written before it since, the nearest line that begins with it counts; but a part of
/// our line that is neither in its place nor at the end may be the beginning of one of theirs.
fn without(now: &str, ours: &Excluded) -> Option<String> {
    let line = ours.text.trim_start();
    let places = now.match_indices(line).map(|(at, _)| at);
    let starts = places.filter(|at| *at == 0 || now[..*at].ends_with('\n'));
    let at = starts.min_by_key(|at| at.abs_diff(ours.at))?;
    let (before, behind) = (&now[..at], &now[at + line.len()..]);
    if !line.ends_with('\n') && at != ours.at && !behind.is_empty() {
        return None;
    }
    // The line end that we put in front stays when somebody has written behind ours, or their line would begin in another.
    let gap = &ours.text[..ours.text.len() - line.len()];
    let before = before
        .strip_suffix(gap)
        .filter(|_| behind.is_empty() && at == ours.at);
    Some(before.unwrap_or(&now[..at]).to_string() + behind)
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
        let folder = root.join(".claude");
        let settings = folder.join("settings.local.json");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(&settings, "{\"theirs\": 1}\n").unwrap();
        let mut undo = Undo::default();
        undo.made(&folder);
        let after = format!("{{\"env\": {{\"{KEY}\": \"x\"}}}}\n");
        undo.changed(&settings, None, Some(after), Ours::Entry(root.clone()));
        assert_eq!(undo.back(), Vec::<String>::new());
        let text = std::fs::read_to_string(&settings).unwrap();
        assert_eq!(text, "{\"theirs\": 1}\n");
    }

    fn excluded(file: &Path, is_new: bool, at: usize, text: &str) -> Excluded {
        Excluded {
            folder: is_new.then(|| file.parent().unwrap().into()),
            file: file.into(),
            is_new,
            text: text.into(),
            at,
        }
    }

    /// `now` is the list after the failure, and `at` where our line began when it was written.
    #[test]
    fn only_our_text_goes_out_of_the_list() {
        let (all, gap, part) = ("/ours\n", "\n/ours\n", "/ou");
        for (now, at, added, left) in [
            ("/ours\n", 0, all, Some("")),
            ("a\n/ours\n", 2, all, Some("a\n")),
            // Theirs behind ours, before it, on both sides, and with other words before it.
            ("a\n/ours\nb\n", 2, all, Some("a\nb\n")),
            ("a\nb\n/ours\n", 2, all, Some("a\nb\n")),
            ("b\n/ours\nc\n", 0, all, Some("b\nc\n")),
            ("xyz\n/ours\n", 2, all, Some("xyz\n")),
            // There was no line end before.
            ("a\n/ours\n", 2, gap, Some("a")),
            ("a\n/ours\nb\n", 2, gap, Some("a\nb\n")),
            ("a\nb\n/ours\n", 2, gap, Some("a\nb\n")),
            // Only a part was written, and theirs may stand right behind it.
            ("a\n/ou", 2, part, Some("a\n")),
            ("a\n/oub\n", 2, part, Some("a\nb\n")),
            ("a\nb\n/ou", 2, part, Some("a\nb\n")),
            ("a\n", 2, "\n", Some("a")),
            ("a\nb\n", 2, "\n", Some("a\nb\n")),
            ("a\n", 2, "", Some("a\n")),
            // Lines of theirs that look like ours.
            ("!/ours\n", 1, all, None),
            ("b\n/ours\n!/ours\n", 2, all, Some("b\n!/ours\n")),
            ("b\n/outer\n", 0, part, None),
            // Gone, and with it more than that.
            ("a\n", 2, all, None),
            ("", 2, all, None),
        ] {
            let ours = excluded(Path::new("/list"), false, at, added);
            assert_eq!(without(now, &ours).as_deref(), left, "{now:?}, {added:?}");
        }
    }

    #[test]
    fn a_list_that_was_not_there_goes_only_when_nothing_else_is_in_it() {
        for (now, is_new, left) in [
            ("/ours\n", true, None),
            ("/ours\n", false, Some("")),
            ("/ours\n/theirs\n", true, Some("/theirs\n")),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("info/exclude");
            std::fs::create_dir(file.parent().unwrap()).unwrap();
            std::fs::write(&file, now).unwrap();
            let undo = Undo {
                excluded: excluded(&file, is_new, 0, "/ours\n"),
                ..Undo::default()
            };
            assert_eq!(undo.back(), Vec::<String>::new());
            assert_eq!(std::fs::read_to_string(&file).ok().as_deref(), left);
            assert_eq!(file.parent().unwrap().exists(), left.is_some());
        }
    }

    /// A file that is gone by itself is as good as taken back, and one that cannot be is named.
    #[test]
    fn what_cannot_be_taken_back_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let (gone, folder) = (dir.path().join("gone"), dir.path().join("folder"));
        std::fs::create_dir(&folder).unwrap();
        for (file, stays) in [(&gone, 0), (&folder, 1)] {
            let undo = Undo {
                excluded: excluded(file, false, 0, "/ours\n"),
                ..Undo::default()
            };
            let said = undo.back();
            assert_eq!(said.len(), stays, "{said:?}");
            let line = format!("the line in {} stays (", folder.display());
            assert!(said.iter().all(|said| said.starts_with(&line)), "{said:?}");
        }
    }
}
