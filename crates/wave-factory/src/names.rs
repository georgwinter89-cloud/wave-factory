//! The forms of names and paths in wave-factory.toml and in a wave file.

use std::path::{Component, Path, PathBuf};

/// Lower-case letters, digits and dashes.
pub fn is_plain_name(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    !name.is_empty() && name.bytes().all(plain)
}

/// A name that becomes part of a file name.
pub fn file_name(what: &str, name: &str) -> Result<(), String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    if name.is_empty() || name.starts_with(['.', '-']) || !name.bytes().all(plain) {
        return Err(format!(
            "{what} is {name:?}: want letters, digits, dashes, underscores and dots"
        ));
    }
    Ok(())
}

/// A path below the project's root in its plain form: no `./`, no slash at the end. `..` and absolute paths leave
/// the project and are refused, and so is the root itself.
pub fn inside(path: &str) -> Result<PathBuf, String> {
    let mut plain = PathBuf::new();
    for part in Path::new(path).components() {
        match part {
            Component::Normal(p) => plain.push(p),
            Component::CurDir => {}
            _ => {
                return Err(format!(
                    "the path {path:?} leaves the project: write it relative to the project's root"
                ));
            }
        }
    }
    if plain.as_os_str().is_empty() {
        return Err(format!(
            "the path {path:?} is the whole project: name the folders or files"
        ));
    }
    Ok(plain)
}
