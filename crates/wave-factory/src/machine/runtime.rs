//! The folder for what lives as long as the user is logged in: the queue's locks, the links that cargo calls, and the
//! marks of what was already said. It is the same for all projects, and nobody else gets into it.

use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::out;
use crate::processes;
use crate::project;
use std::ffi::OsString;
use std::fs::DirBuilder;
use std::io::ErrorKind;
#[cfg(target_os = "macos")]
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// The program under these names is `slot`: a wrapper that cargo calls is a path without arguments.
pub const RUSTC_LINK: &str = "rustc-slot";
pub const RUN_LINK: &str = "run-slot";

/// Where the folder is, whether it is there or not.
pub fn path() -> Res<PathBuf> {
    let set = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty());
    let above = set.map(PathBuf::from).unwrap_or_else(login_folder);
    if !above.is_absolute() || !above.is_dir() {
        return Err(broken(format!(
            "there is no folder {}, where a login keeps its running things (XDG_RUNTIME_DIR)",
            above.display()
        )));
    }
    Ok(above.join("wave-factory"))
}

#[cfg(target_os = "linux")]
fn login_folder() -> PathBuf {
    format!("/run/user/{}", processes::user()).into()
}

#[cfg(target_os = "macos")]
fn login_folder() -> PathBuf {
    let mut path = [0u8; libc::PATH_MAX as usize];
    let size = unsafe {
        libc::confstr(
            libc::_CS_DARWIN_USER_TEMP_DIR,
            path.as_mut_ptr().cast(),
            path.len(),
        )
    };
    let path = &path[..size.saturating_sub(1).min(path.len())];
    std::ffi::OsStr::from_bytes(path).into()
}

/// The folder, made when it is missing.
pub fn folder() -> Res<PathBuf> {
    let path = path()?;
    let doing = || format!("cannot use {}", path.display());
    match DirBuilder::new().mode(0o700).create(&path) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e).or_broken(doing),
        _ => {}
    }
    let meta = path.symlink_metadata().or_broken(doing)?;
    if !meta.is_dir() || meta.uid() != processes::user() {
        return Err(broken(format!(
            "{} is no folder of this user",
            path.display()
        )));
    }
    files::make_private_folder(&path)?;
    Ok(path)
}

/// Says something once, until [`forget`] or the next login: every command of every session would else begin with the same
/// line. Where no mark can be left nothing is said; `doctor` says it.
pub fn note_once(key: &str, text: &str) {
    let Ok(folder) = folder() else {
        return;
    };
    let mut mark = std::fs::OpenOptions::new();
    let mark = mark.write(true).create_new(true);
    if mark.open(said(&folder, key)).is_ok() {
        out::note(text);
    }
}

/// The notes that [`note_later`] may leave.
pub const STANDSTILL: &str = "standstill";
pub const NO_QUEUE: &str = "queue";

/// The same for a compiler that cargo has called: cargo keeps what a compiler writes and shows it again at each later build,
/// when nothing waits any more. So the text is left here, and [`say_left`] says it.
pub fn note_later(key: &str, text: &str) {
    if let Ok(folder) = folder()
        && !said(&folder, key).exists()
    {
        // Where nothing can be left nothing is said, as in `note_once`.
        let _ = files::replace_private(&left(&folder, key), text);
    }
}

/// Says what compilers have left to say since the last command.
pub fn say_left() {
    let Ok(folder) = path() else {
        return;
    };
    for key in [STANDSTILL, NO_QUEUE] {
        let left = left(&folder, key);
        if let Ok(Some(text)) = files::text(&left) {
            note_once(key, &text);
            // One that cannot be removed is not said twice: the mark is there.
            let _ = files::remove(&left);
        }
    }
}

fn left(folder: &Path, key: &str) -> PathBuf {
    folder.join(format!("later-{key}"))
}

fn said(folder: &Path, key: &str) -> PathBuf {
    folder.join(format!("said-{key}"))
}

/// What the note was about works again: the next time it does not, it is said again.
pub fn forget(key: &str) {
    if let Ok(folder) = path() {
        // A mark that cannot be removed costs no more than that second note.
        let _ = files::remove(&said(&folder, key));
    }
}

/// The path of a link to this program, made or turned when it points elsewhere. Each program file has a folder for its own
/// ones: another copy, which may be gone a moment later, cannot turn those that running builds call.
pub fn link(name: &str) -> Res<PathBuf> {
    let program = own_path()?;
    let folder = folder()?.join(project::short_hash(&program));
    files::make_private_folder(&folder)?;
    let link = folder.join(name);
    if std::fs::read_link(&link).is_ok_and(|to| to == program) {
        return Ok(link);
    }
    let doing = || format!("cannot make {}", link.display());
    // Beside, then renamed: a compiler of another project may be about to call it.
    let beside = folder.join(format!("{name}.{}", std::process::id()));
    files::remove(&beside)?;
    std::os::unix::fs::symlink(&program, &beside).or_broken(doing)?;
    std::fs::rename(&beside, &link).or_broken(doing)?;
    Ok(link)
}

/// Where this program lies. After an update the kernel names the old file with a word behind it; the new one has its place.
pub fn own_path() -> Res<PathBuf> {
    let path = now_at(std::env::current_exe().or_broken(|| "cannot find this program".into())?);
    if path.is_file() {
        Ok(path)
    } else {
        Err(broken(format!("{} is gone", path.display())))
    }
}

fn now_at(path: PathBuf) -> PathBuf {
    let name = path.as_os_str().to_string_lossy();
    let new = name.strip_suffix(" (deleted)").map(PathBuf::from);
    let path = new.unwrap_or(path);
    #[cfg(target_os = "macos")]
    if !path.is_file() {
        return in_homebrew_opt(&path).unwrap_or(path);
    }
    path
}

#[cfg(target_os = "macos")]
fn in_homebrew_opt(path: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = path.components().collect();
    let cellar = parts.iter().position(|part| part.as_os_str() == "Cellar")?;
    let [formula, _version, rest @ ..] = parts.get(cellar + 1..)? else {
        return None;
    };
    let mut stable: PathBuf = parts[..cellar].iter().collect();
    stable.push("opt");
    stable.push(formula);
    stable.extend(rest);
    stable.is_file().then_some(stable)
}

/// Whether a wrapper is this program itself, which would call itself for ever.
pub fn is_own(wrapper: &OsString) -> bool {
    let wrapper = Path::new(wrapper);
    let link = wrapper.file_name();
    wrapper.is_absolute()
        && (link.is_some_and(|n| n == RUSTC_LINK || n == RUN_LINK)
            || own_path().is_ok_and(|own| files::real(&own) == files::real(wrapper)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn a_program_whose_homebrew_folder_was_replaced_lies_where_homebrew_keeps_it() {
        let prefix = tempfile::tempdir().unwrap();
        let (old, stable) = (
            "Cellar/wave-factory/0.1.0/bin/wave-factory",
            "opt/wave-factory/bin/wave-factory",
        );
        let old = prefix.path().join(old);
        let stable = prefix.path().join(stable);
        assert_eq!(now_at(old.clone()), old);
        std::fs::create_dir_all(stable.parent().unwrap()).unwrap();
        std::fs::write(&stable, "").unwrap();
        assert_eq!(now_at(old), stable);
        assert_eq!(now_at(stable.clone()), stable);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn the_login_folder_is_one_that_is_there() {
        let folder = login_folder();
        assert!(
            folder.is_absolute() && folder.is_dir(),
            "{}",
            folder.display()
        );
    }

    #[test]
    fn a_program_that_was_updated_while_it_runs_lies_where_it_lay() {
        for path in [
            "/home/alice/bin/wave-factory (deleted)",
            "/home/alice/bin/wave-factory",
        ] {
            assert_eq!(
                now_at(path.into()),
                Path::new("/home/alice/bin/wave-factory")
            );
        }
    }
}
