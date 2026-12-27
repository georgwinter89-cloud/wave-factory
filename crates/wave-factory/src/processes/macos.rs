//! What libproc and sysctl say about the processes.

use std::ffi::{CStr, OsStr, OsString};
use std::fs::File;
use std::io::{Error, ErrorKind};
use std::mem::{size_of, zeroed};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

const VNODE: u32 = 1;
const VNODE_PATH_INFO: libc::c_int = 2;
const HAS_LOCK: u32 = 0x4000;
const STOPPED: u32 = 4;
const SHORT_INFO: libc::c_int = 13;

#[repr(C)]
struct ShortInfo {
    pid: u32,
    parent: u32,
    group: u32,
    status: u32,
    name: [u8; 16],
    flags: u32,
    user: u32,
    rest: [u32; 6],
}

#[repr(C)]
struct FileInfo {
    open_flags: u32,
    status: u32,
    offset: i64,
    kind: i32,
    guard_flags: u32,
}

#[repr(C)]
struct VnodeWithPath {
    file: FileInfo,
    vnode: libc::vnode_info_path,
}

pub struct OpenFile {
    pub path: PathBuf,
    pub device: u32,
    pub inode: u64,
    pub has_lock: bool,
}

pub fn all() -> impl Iterator<Item = u32> {
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    let mut pids = vec![0i32; usize::try_from(count).unwrap_or(0) + 64];
    let bytes = (pids.len() * size_of::<i32>()) as libc::c_int;
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), bytes) };
    pids.truncate(usize::try_from(count).unwrap_or(0));
    pids.into_iter()
        .filter_map(|pid| u32::try_from(pid).ok())
        .filter(|pid| *pid > 0)
}

pub fn name(pid: u32) -> String {
    let called = arguments(pid)
        .and_then(|text| {
            let (_, rest) = text.split_first_chunk::<4>()?;
            let end = rest.iter().position(|b| *b == 0)?;
            let path = OsStr::from_bytes(&rest[..end]);
            Some(Path::new(path).file_name()?.to_string_lossy().into_owned())
        })
        .filter(|name| !name.is_empty());
    called.unwrap_or_else(|| kernel_name(pid))
}

fn kernel_name(pid: u32) -> String {
    let mut name = [0u8; 256];
    let size = unsafe { libc::proc_name(pid as i32, name.as_mut_ptr().cast(), name.len() as u32) };
    String::from_utf8_lossy(&name[..usize::try_from(size).unwrap_or(0)]).into_owned()
}

pub fn words(pid: u32) -> Option<Vec<OsString>> {
    let (words, _) = started_with(pid)?;
    (!words.is_empty()).then_some(words)
}

pub fn set(pid: u32, key: &str) -> std::io::Result<Option<OsString>> {
    let (_, variables) = started_with(pid).ok_or_else(Error::last_os_error)?;
    if variables.is_empty() {
        let why = "macOS does not show the environment of this program";
        return Err(Error::new(ErrorKind::PermissionDenied, why));
    }
    let value = variables.iter().find_map(|set| {
        set.as_bytes()
            .strip_prefix(key.as_bytes())?
            .strip_prefix(b"=")
    });
    Ok(value.map(|value| OsStr::from_bytes(value).into()))
}

pub fn owner(pid: u32) -> Option<u32> {
    let found: ShortInfo = info(pid, SHORT_INFO)?;
    Some(found.user)
}

pub fn file(pid: u32) -> std::io::Result<File> {
    File::open(program(pid).ok_or_else(Error::last_os_error)?)
}

pub fn parent(pid: u32) -> Option<u32> {
    Some(basics(pid)?.pbi_ppid)
}

pub fn program(pid: u32) -> Option<PathBuf> {
    let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    let size =
        unsafe { libc::proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
    let path = &path[..usize::try_from(size).ok().filter(|size| *size > 0)?];
    Some(OsStr::from_bytes(path).into())
}

pub fn folder(pid: u32) -> Option<PathBuf> {
    let paths: libc::proc_vnodepathinfo = info(pid, libc::PROC_PIDVNODEPATHINFO)?;
    path_of(&paths.pvi_cdir)
}

pub fn is_paused(pid: u32) -> bool {
    basics(pid).is_some_and(|basics| basics.pbi_status == STOPPED)
}

pub fn times(pid: u32) -> Option<(u32, Duration)> {
    let parent = parent(pid)?;
    let used = unsafe {
        let mut used: libc::rusage_info_v1 = zeroed();
        let to = (&raw mut used).cast();
        if libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V1, to) != 0 {
            return None;
        }
        used
    };
    let units = used.ri_user_time
        + used.ri_system_time
        + used.ri_child_user_time
        + used.ri_child_system_time;
    Some((parent, in_nanoseconds(units)?))
}

pub fn open_files(pid: u32) -> Vec<OpenFile> {
    let numbers = descriptors(pid);
    let files = numbers.iter().filter(|fd| fd.proc_fdtype == VNODE);
    files
        .filter_map(|fd| {
            let size = size_of::<VnodeWithPath>() as libc::c_int;
            let found = unsafe {
                let mut found: VnodeWithPath = zeroed();
                let to = (&raw mut found).cast();
                let got = libc::proc_pidfdinfo(pid as i32, fd.proc_fd, VNODE_PATH_INFO, to, size);
                (got == size).then_some(found)?
            };
            let stat = &found.vnode.vip_vi.vi_stat;
            Some(OpenFile {
                path: path_of(&found.vnode)?,
                device: stat.vst_dev,
                inode: stat.vst_ino,
                has_lock: found.file.open_flags & HAS_LOCK != 0,
            })
        })
        .collect()
}

fn descriptors(pid: u32) -> Vec<libc::proc_fdinfo> {
    let one = size_of::<libc::proc_fdinfo>();
    let mut room = 64;
    loop {
        let mut list: Vec<libc::proc_fdinfo> = Vec::with_capacity(room);
        let bytes = (room * one) as libc::c_int;
        let got = unsafe {
            libc::proc_pidinfo(
                pid as i32,
                libc::PROC_PIDLISTFDS,
                0,
                list.as_mut_ptr().cast(),
                bytes,
            )
        };
        let count = usize::try_from(got).unwrap_or(0) / one;
        if count < room {
            unsafe { list.set_len(count) };
            return list;
        }
        room *= 2;
    }
}

fn basics(pid: u32) -> Option<libc::proc_bsdinfo> {
    info(pid, libc::PROC_PIDTBSDINFO)
}

fn info<T>(pid: u32, what: libc::c_int) -> Option<T> {
    let size = size_of::<T>() as libc::c_int;
    unsafe {
        let mut found: T = zeroed();
        let got = libc::proc_pidinfo(pid as i32, what, 0, (&raw mut found).cast(), size);
        (got == size).then_some(found)
    }
}

fn path_of(vnode: &libc::vnode_info_path) -> Option<PathBuf> {
    let path = unsafe { CStr::from_ptr(vnode.vip_path.as_ptr().cast()) };
    (!path.is_empty()).then(|| OsStr::from_bytes(path.to_bytes()).into())
}

#[allow(deprecated)]
fn in_nanoseconds(units: u64) -> Option<Duration> {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    if unsafe { libc::mach_timebase_info(&mut base) } != 0 || base.denom == 0 {
        return None;
    }
    let nanoseconds = u128::from(units) * u128::from(base.numer) / u128::from(base.denom);
    Some(Duration::from_nanos(u64::try_from(nanoseconds).ok()?))
}

fn started_with(pid: u32) -> Option<(Vec<OsString>, Vec<OsString>)> {
    taken_apart(&arguments(pid)?)
}

fn arguments(pid: u32) -> Option<Vec<u8>> {
    let mut ask = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid as i32];
    let mut size = 0;
    let mut text = Vec::new();
    for _ in 0..2 {
        text.resize(size, 0u8);
        let to = if size == 0 {
            std::ptr::null_mut()
        } else {
            text.as_mut_ptr().cast()
        };
        let done =
            unsafe { libc::sysctl(ask.as_mut_ptr(), 3, to, &mut size, std::ptr::null_mut(), 0) };
        if done != 0 {
            return None;
        }
    }
    text.truncate(size);
    Some(text)
}

fn taken_apart(text: &[u8]) -> Option<(Vec<OsString>, Vec<OsString>)> {
    let (count, rest) = text.split_first_chunk::<4>()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let end_of_path = rest.iter().position(|b| *b == 0)?;
    let rest = &rest[end_of_path..];
    let first = rest.iter().position(|b| *b != 0).unwrap_or(rest.len());
    let mut parts = rest[first..].split(|b| *b == 0);
    let words: Vec<OsString> = parts
        .by_ref()
        .take(count)
        .map(|word| OsStr::from_bytes(word).into())
        .collect();
    let variables = parts
        .take_while(|set| !set.is_empty())
        .map(|set| OsStr::from_bytes(set).into())
        .collect();
    (words.len() == count).then_some((words, variables))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_variables_are_told_apart() {
        let text = [
            &2i32.to_ne_bytes()[..],
            b"/bin/a\0\0\0a\0-b\0K=v\0L=w x\0\0",
        ]
        .concat();
        let (words, variables) = taken_apart(&text).unwrap();
        assert_eq!(words, ["a", "-b"]);
        assert_eq!(variables, ["K=v", "L=w x"]);
        assert_eq!(taken_apart(b"\x01"), None);
    }

    #[test]
    fn a_variable_that_is_not_set_is_told_from_one_that_macos_hides() {
        let own = std::process::id();
        assert_eq!(set(own, "PATH").unwrap(), std::env::var_os("PATH"));
        assert_eq!(set(own, "NEVER_SET_BY_ANYBODY").unwrap(), None);
        let mut hidden = std::process::Command::new("/bin/sleep")
            .arg("40")
            .env("PROBE", "x")
            .spawn()
            .unwrap();
        let sleeps = || words(hidden.id()).is_some_and(|words| words[0] == "/bin/sleep");
        for _ in 0..500 {
            if sleeps() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let found = set(hidden.id(), "PROBE");
        hidden.kill().unwrap();
        hidden.wait().unwrap();
        assert!(!matches!(found, Ok(None)), "hidden, and said to be not set");
        set(hidden.id(), "PROBE").unwrap_err();
    }

    #[test]
    fn the_owner_is_known_for_a_process_of_any_user_and_the_file_can_be_read() {
        use std::os::unix::fs::MetadataExt;
        let own = std::process::id();
        assert_eq!(owner(own), Some(unsafe { libc::getuid() }));
        assert_eq!(owner(1), Some(0));
        assert_eq!(owner(u32::MAX >> 1), None);
        let there = std::fs::metadata(std::env::current_exe().unwrap()).unwrap();
        assert_eq!(file(own).unwrap().metadata().unwrap().ino(), there.ino());
    }

    #[test]
    fn a_lock_is_seen_on_the_one_that_has_it() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().canonicalize().unwrap().join("lock");
        let file = std::fs::File::create(&path).unwrap();
        let has_lock = || {
            let files = open_files(std::process::id());
            files.iter().any(|open| open.path == path && open.has_lock)
        };
        assert!(!has_lock());
        file.lock().unwrap();
        assert!(has_lock());
        drop(file);
        assert!(!has_lock());
    }
}
