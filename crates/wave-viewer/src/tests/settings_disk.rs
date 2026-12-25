//! Reading and replacing a settings file on the disk.

use super::{CONFIG, Disk};
use crate::computer::{Computer, Here};
use crate::notes::Places;
use crate::settings::file::{can_write, text};
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt, symlink};

fn here(d: &Disk) -> Here {
    Here {
        places: Places::of(&d.project()),
    }
}

#[test]
fn a_file_is_replaced_whole_with_its_mode_and_behind_its_link() {
    let d = Disk::configured();
    let link = d.root().join(wave_factory::config::FILE);
    let file = d.base().join("a file.toml");
    fs::rename(&link, &file).unwrap();
    fs::set_permissions(&file, Permissions::from_mode(0o666)).unwrap();
    symlink(&file, &link).unwrap();
    here(&d).write_config(CONFIG, "new").unwrap();
    assert!(link.is_symlink());
    assert_eq!(text(&link), Ok(Some("new".into())));
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o666,
        "whatever the umask takes from a new file"
    );
    // What is there and is no text is no missing file.
    fs::write(&file, b"\xff\xfe").unwrap();
    assert!(text(&link).is_err() && text(&d.base()).is_err());
    fs::write(&file, vec![b'#'; (1 << 20) + 1]).unwrap();
    assert!(text(&link).is_err());
    assert_eq!(text(&d.base().join("none.toml")), Ok(None));
    let mut left = fs::read_dir(d.base()).unwrap().flatten();
    assert!(!left.any(|e| e.file_name().to_string_lossy().starts_with(".a file")));
}

#[test]
fn whether_a_file_can_be_written_is_told_without_writing() {
    let d = Disk::new();
    let folder = d.base().join("own");
    let file = folder.join("a.toml");
    assert!(can_write(&file), "the folder would be made");
    d.write(&file, "x");
    assert!(can_write(&file));
    fs::set_permissions(&file, Permissions::from_mode(0o444)).unwrap();
    assert!(!can_write(&file));
    fs::set_permissions(&file, Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();
    assert!(!can_write(&file));
    fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
    assert_eq!(text(&file), Ok(Some("x".into())));
}

#[test]
fn a_file_that_changed_a_moment_ago_is_not_written_over() {
    let d = Disk::configured();
    let file = d.root().join(wave_factory::config::FILE);
    let here = here(&d);
    assert!(here.write_config("what the page read", "new").is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), CONFIG);
    here.write_config(CONFIG, "new").unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "new");
}
