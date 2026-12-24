//! The forms of names and paths in wave-factory.toml and in a wave file.

use std::path::{Component, Path, PathBuf};

/// Lower-case letters, digits and dashes.
pub fn is_plain_name(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    !name.is_empty() && name.bytes().all(plain)
}

fn fits_a_file(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

/// A name that becomes part of a file name.
pub fn file_name(what: &str, name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with(['.', '-']) || !name.chars().all(fits_a_file) {
        return Err(format!(
            "{what} is {name:?}: want letters, digits, dashes, underscores and dots"
        ));
    }
    Ok(())
}

/// A folder's name with a dash for everything that [`file_name`] refuses, a space for example. Empty when nothing is left.
pub fn plain_name(folder: &str) -> String {
    let words: Vec<&str> = folder
        .split(|c| !fits_a_file(c))
        .filter(|w| !w.is_empty())
        .collect();
    words.join("-").trim_start_matches(['.', '-']).into()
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
