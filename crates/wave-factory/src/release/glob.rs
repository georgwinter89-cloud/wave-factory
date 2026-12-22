//! The patterns of `artifacts`: `*` and `?` inside a name, `**` for any depth of folders.

use std::io;
use std::path::{Path, PathBuf};

/// The files below `root` that the pattern names, sorted. Only folders the pattern can reach are read.
pub fn files(root: &Path, pattern: &str) -> io::Result<Vec<PathBuf>> {
    let parts: Vec<&str> = pattern
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    let mut found = Vec::new();
    walk(root, &parts, &mut found)?;
    found.sort();
    found.dedup();
    Ok(found)
}

fn walk(at: &Path, parts: &[&str], found: &mut Vec<PathBuf>) -> io::Result<()> {
    let Some((part, rest)) = parts.split_first() else {
        return Ok(());
    };
    if *part == "**" {
        walk(at, rest, found)?;
    }
    for entry in std::fs::read_dir(at)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_folder = entry.file_type()?.is_dir();
        if *part == "**" {
            // Links to folders are not followed, or a circle of them would never end.
            if is_folder {
                walk(&path, parts, found)?;
            }
        } else if matches(part, &name) {
            if rest.is_empty() {
                if path.is_file() {
                    found.push(path);
                }
            } else if path.is_dir() {
                walk(&path, rest, found)?;
            }
        }
    }
    Ok(())
}

fn matches(pattern: &str, name: &str) -> bool {
    let (pattern, name): (Vec<char>, Vec<char>) =
        (pattern.chars().collect(), name.chars().collect());
    // After a mismatch the last star takes one character more.
    let (mut p, mut n, mut star) = (0, 0, None);
    while n < name.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, n));
                p += 1;
            }
            Some(c) if *c == '?' || *c == name[n] => {
                p += 1;
                n += 1;
            }
            _ => {
                let Some((at, taken)) = star else {
                    return false;
                };
                star = Some((at, taken + 1));
                p = at + 1;
                n = taken + 1;
            }
        }
    }
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_match_inside_a_name() {
        for (pattern, name, want) in [
            ("*.tar.gz", "parser-1.tar.gz", true),
            ("parser-?", "parser-1", true),
            ("parser-?", "parser-", false),
            ("*a*b", "xaybzb", true),
            ("*a*b", "xayc", false),
            ("parser", "parser2", false),
            ("*", "", true),
        ] {
            assert_eq!(matches(pattern, name), want, "{pattern} {name}");
        }
    }

    #[test]
    fn patterns_find_files_below_the_root() {
        let dir = tempfile::tempdir().unwrap();
        for file in ["dist/a.gz", "dist/deep/er/b.gz", "dist/c.txt", "top.gz"] {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let find = |pattern: &str| -> Vec<String> {
            let found = files(dir.path(), pattern).unwrap();
            found
                .iter()
                .map(|f| f.strip_prefix(dir.path()).unwrap().display().to_string())
                .collect()
        };
        assert_eq!(find("dist/*.gz"), ["dist/a.gz"]);
        assert_eq!(find("dist/**/*.gz"), ["dist/a.gz", "dist/deep/er/b.gz"]);
        assert_eq!(find("**/*.gz").len(), 3);
        assert_eq!(find("./top.gz"), ["top.gz"]);
        assert!(find("dist/deep").is_empty());
    }
}
