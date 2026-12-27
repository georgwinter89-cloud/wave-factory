//! `machine protect` that fails after it began to write: the project is as it was before, to the byte.

use super::{KEY, SETTINGS, protect, settings_file, unprotect};
use crate::harness::{PLAIN, World, write};
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// The files of `.claude` and git's list of what it leaves out, with their texts; the folder itself has none.
fn all(w: &World) -> BTreeMap<PathBuf, Option<String>> {
    let folder = w.root.join(".claude");
    let mut paths = vec![folder.clone(), w.root.join(".git/info/exclude")];
    let files = std::fs::read_dir(&folder).into_iter().flatten();
    paths.extend(files.map(|file| file.unwrap().path()));
    let there = paths.into_iter().filter(|path| path.exists());
    there
        .map(|path| (path.clone(), std::fs::read_to_string(path).ok()))
        .collect()
}

/// Runs `protect` while nobody can write into the folder `closed`.
#[track_caller]
fn fails_with(w: &World, closed: &Path) {
    let mode = |mode| std::fs::set_permissions(closed, PermissionsExt::from_mode(mode)).unwrap();
    // Open to others, the program would close it to them, and with that open it to itself.
    mode(0o500);
    let ran = protect(w);
    mode(0o755);
    ran.expect(2, &["cannot write", closed.to_str().unwrap()]);
}

#[test]
fn whatever_was_there_before_is_there_again() {
    let line = format!("/{SETTINGS}");
    let listed = format!("# mine\n{line}\n/other\n");
    let settings = "{\"env\": {}}";
    let other = ".claude/settings.json";
    for (case, files, exclude) in [
        ("nothing", &[][..], None),
        ("no line end", &[], Some("/other")),
        ("the folder with another file", &[(other, "{}")], Some("")),
        ("the file", &[(SETTINGS, settings)], Some("# mine\n")),
        ("the line", &[], Some(&*listed)),
    ] {
        let w = World::new(PLAIN);
        let list = w.root.join(".git/info/exclude");
        match exclude {
            Some(text) => write(&list, text),
            None => std::fs::remove_dir_all(list.parent().unwrap()).unwrap(),
        }
        for (path, text) in files {
            w.write(path, text);
        }
        let config = settings_file(&w).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&config).unwrap();
        let before = all(&w);
        fails_with(&w, &config);
        assert_eq!(all(&w), before, "{case}");
        assert_eq!(list.parent().unwrap().exists(), exclude.is_some(), "{case}");
        // It was nothing but the closed folder.
        protect(&w).expect(0, &["is protected from the next start"]);
        assert!(
            all(&w)[&w.root.join(SETTINGS)]
                .as_ref()
                .unwrap()
                .contains(KEY)
        );
    }
}

/// The list may be a link into a folder that the owner keeps for such files, also one that leads to no file yet.
#[test]
fn a_list_that_is_a_link_stays_one_and_its_file_is_as_before() {
    for text in [Some("# mine\n"), None] {
        let w = World::new(PLAIN);
        let list = w.root.join(".git/info/exclude");
        let real = w.dir.path().join("dot/exclude");
        std::fs::create_dir_all(real.parent().unwrap()).unwrap();
        if let Some(text) = text {
            write(&real, text);
        }
        std::fs::remove_file(&list).unwrap();
        std::os::unix::fs::symlink(&real, &list).unwrap();
        let config = settings_file(&w).parent().unwrap().to_path_buf();
        std::fs::create_dir_all(&config).unwrap();
        fails_with(&w, &config);
        assert_eq!(std::fs::read_link(&list).unwrap(), real);
        assert_eq!(std::fs::read_to_string(&real).ok().as_deref(), text);
        protect(&w).expect(0, &["is protected from the next start"]);
        let now = std::fs::read_to_string(&real).unwrap();
        assert!(now.ends_with(&format!("/{SETTINGS}\n")), "{now}");
    }
}

/// The line for git is written first, and the script and the entry can fail after it.
#[test]
fn a_failure_before_the_entry_takes_the_line_back() {
    let w = World::new(PLAIN);
    let state = w.dir.path().join("state/wave-factory");
    std::fs::create_dir_all(&state).unwrap();
    // Known already, so that the closed folder is first needed for the script.
    protect(&w).expect(0, &[]);
    unprotect(&w).expect(0, &[]);
    std::fs::remove_dir_all(w.root.join(".claude")).unwrap();
    write(&w.root.join(".git/info/exclude"), "/other\n");
    let before = all(&w);
    let folders = std::fs::read_dir(&state).unwrap();
    let folder = folders
        .map(|f| f.unwrap().path())
        .find(|path| path.join("claude-shell").exists())
        .unwrap();
    fails_with(&w, &folder);
    assert_eq!(all(&w), before);
    // A folder that cannot be made: the root itself is closed.
    let mode = |mode| std::fs::set_permissions(&w.root, PermissionsExt::from_mode(mode)).unwrap();
    mode(0o555);
    let ran = protect(&w);
    mode(0o755);
    ran.expect(2, &["cannot make", ".claude"]);
    assert_eq!(all(&w), before);
}

/// Nearly full, a disk takes the beginning of the line. A limit for the size of a file does the same here, but on macOS it does
/// not stop this write.
#[test]
#[cfg(target_os = "linux")]
fn a_line_that_was_written_in_part_is_taken_back() {
    use std::os::unix::process::CommandExt;
    const LIMIT: usize = 8192;
    for (end, room) in [("\n", 10), ("", 10), ("", 1), ("\n", 0)] {
        let w = World::new(PLAIN);
        let list = w.root.join(".git/info/exclude");
        write(
            &list,
            &format!("# {}{end}", "x".repeat(LIMIT - 2 - end.len() - room)),
        );
        let before = all(&w);
        let mut command = w.program(&w.root, &["machine", "protect", "."]);
        // SAFETY: between fork and exec only these two are called, which is allowed there.
        unsafe {
            command.pre_exec(|| {
                // A write beyond the limit gives an error then, and does not kill.
                libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
                let limit = libc::rlimit {
                    rlim_cur: LIMIT as libc::rlim_t,
                    rlim_max: LIMIT as libc::rlim_t,
                };
                match libc::setrlimit(libc::RLIMIT_FSIZE, &limit) {
                    0 => Ok(()),
                    _ => Err(std::io::Error::last_os_error()),
                }
            });
        }
        let ran = crate::harness::Ran::of(command.output().unwrap());
        ran.expect(2, &["cannot write", list.to_str().unwrap()]);
        assert_eq!(all(&w), before, "{end:?}, room for {room}");
    }
}
