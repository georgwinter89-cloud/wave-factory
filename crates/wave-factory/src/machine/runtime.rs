//! The folder for what lives as long as the user is logged in: the queue's locks, the two links that cargo calls, and the
//! marks of what was already said. It is the same for all projects, and nobody else gets into it.

use crate::fail::{OrBroken, Res, broken};
use crate::files;
use crate::out;
use std::ffi::OsString;
use std::fs::DirBuilder;
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// The program under these names is `slot`: a wrapper that cargo calls is a path without arguments.
pub const RUSTC_LINK: &str = "rustc-slot";
pub const RUN_LINK: &str = "run-slot";

/// Where the folder is, whether it is there or not.
pub fn path() -> Res<PathBuf> {
    let set = std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty());
    let above = set.map(PathBuf::from).unwrap_or_else(|| {
        // SAFETY: getuid takes nothing and cannot fail.
        format!("/run/user/{}", unsafe { libc::getuid() }).into()
    });
    if !above.is_absolute() || !above.is_dir() {
        return Err(broken(format!(
            "there is no folder {}, where a login keeps its running things (XDG_RUNTIME_DIR)",
            above.display()
        )));
    }
    Ok(above.join("wave-factory"))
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
    // SAFETY: getuid takes nothing and cannot fail.
    if !meta.is_dir() || meta.uid() != unsafe { libc::getuid() } {
        return Err(broken(format!(
            "{} is no folder of this user",
            path.display()
        )));
    }
    files::make_private_folder(&path)?;
    Ok(path)
}

/// Says something at most once per login: every command of every session would else begin with the same line. Where no
/// mark can be left nothing is said; `doctor` says it.
pub fn note_once(key: &str, text: &str) {
    let Ok(folder) = folder() else {
        return;
    };
    let mut mark = std::fs::OpenOptions::new();
    let mark = mark.write(true).create_new(true);
    if mark.open(folder.join(format!("said-{key}"))).is_ok() {
        out::note(text);
    }
}

/// The path of a link to this program, made or turned when it points elsewhere.
pub fn link(folder: &Path, name: &str) -> Res<PathBuf> {
    let link = folder.join(name);
    let program = own_path()?;
    if std::fs::read_link(&link).is_ok_and(|to| to == program) {
        return Ok(link);
    }
    let doing = || format!("cannot make {}", link.display());
    // Beside, then renamed: a compiler of another project may be about to call it.
    let beside = folder.join(format!("{name}.{}", std::process::id()));
    match std::fs::remove_file(&beside) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e).or_broken(doing),
        _ => {}
    }
    std::os::unix::fs::symlink(&program, &beside).or_broken(doing)?;
    std::fs::rename(&beside, &link).or_broken(doing)?;
    Ok(link)
}

/// Where this program lies. After an update the kernel names the old file with a word behind it; the new one has its place.
pub fn own_path() -> Res<PathBuf> {
    let path = std::env::current_exe().or_broken(|| "cannot find this program".into())?;
    let name = path.as_os_str().to_string_lossy();
    let path = name
        .strip_suffix(" (deleted)")
        .map_or(path.clone(), PathBuf::from);
    if path.is_file() {
        Ok(path)
    } else {
        Err(broken(format!("{} is gone", path.display())))
    }
}

/// Whether a wrapper is this program itself, which would call itself for ever.
pub fn is_own(wrapper: &OsString) -> bool {
    let wrapper = Path::new(wrapper);
    let link = wrapper.file_name();
    wrapper.is_absolute()
        && (link.is_some_and(|n| n == RUSTC_LINK || n == RUN_LINK)
            || own_path().is_ok_and(|own| files::real(&own) == files::real(wrapper)))
}
