//! The slice and its limit. These tests need the user's systemd. Each has a slice of its own and takes it away again;
//! where there is no systemd, in a container perhaps, they say so and pass.

use super::{protected, ran, shell, shows};
use crate::harness::{World, finish, pid_in, spawn, until};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};

struct Sliced {
    w: World,
    slice: String,
}

impl Drop for Sliced {
    fn drop(&mut self) {
        systemctl(&["stop", &self.slice]);
        // systemd would keep the limits until the user logs out. `systemctl revert` removes them as well, but makes the
        // user's systemd read all its units anew, and it answers nobody meanwhile.
        let kept = self.w.dir.path().join("run/systemd/user.control");
        let _ = std::fs::remove_dir_all(kept.join(format!("{}.d", self.slice)));
    }
}

fn systemctl(args: &[&str]) -> bool {
    let mut command = Command::new("systemctl");
    let quiet = command
        .arg("--user")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    quiet
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A protected project whose commands may use a slice. `limit` is given to it before, in megabytes: machine.toml only
/// knows whole gigabytes.
fn sliced(settings: &str, limit: Option<u32>) -> Option<Sliced> {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    let runtime = runtime.filter(|r| r.join("bus").exists());
    let (Some(runtime), true) = (runtime, systemctl(&["show", "--property=Version"])) else {
        eprintln!("not tested: there is no systemd for this user");
        return None;
    };
    let w = protected(settings);
    for name in ["bus", "systemd"] {
        symlink(runtime.join(name), w.dir.path().join("run").join(name)).unwrap();
    }
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let slice = format!("app-wavefactorytest{}x{n}.slice", std::process::id());
    let s = Sliced { w, slice };
    if let Some(mb) = limit {
        let limit = format!("MemoryMax={mb}M");
        assert!(systemctl(&[
            "set-property",
            "--runtime",
            &s.slice,
            &limit,
            "MemorySwapMax=0"
        ]));
    }
    Some(s)
}

impl Sliced {
    fn shell(&self, line: &str) -> Command {
        self.with(shell(&self.w, line))
    }

    fn run(&self, args: &[&str]) -> crate::harness::Ran {
        ran(&mut self.with(self.w.program(&self.w.root, args)))
    }

    fn with(&self, mut command: Command) -> Command {
        command.env("WAVE_FACTORY_SLICE", &self.slice);
        command
    }

    /// The slice in the kernel's tree, as a process in it sees itself.
    fn folder(&self) -> PathBuf {
        let own = ran(&mut self.shell("cat /proc/self/cgroup")).out;
        let path = own.trim().strip_prefix("0::/").unwrap();
        let end = path.find(&self.slice).expect("it is in the slice") + self.slice.len();
        Path::new("/sys/fs/cgroup").join(&path[..end])
    }
}

#[test]
fn the_neighbour_of_a_greedy_program_lives_and_the_killed_one_says_why() {
    let Some(s) = sliced("reserve_gb = 0", Some(60)) else {
        return;
    };
    // Nobody else asks for memory meanwhile: while the killed one's is not free yet, the kernel would end the next one.
    let pid = s.w.dir.path().join("pid");
    let line = format!("echo $$ > '{}'; read word; echo $word", pid.display());
    let mut neighbour = spawn(s.shell(&line).stdin(Stdio::piped()));
    pid_in(&pid);
    // `dd` reads one block of that size, which is more than the limit.
    let program = env!("CARGO_BIN_EXE_wave-factory");
    let line = format!(
        "'{program}' slot dd if=/dev/zero of=/dev/null bs=150M count=1; echo $?; echo goes on"
    );
    let ran = ran(&mut s.shell(&line)).expect(
        0,
        &[
            "137\ngoes on\n",
            "dd was ended because",
            "shared memory limit",
            "The code is not the reason",
            "run it again",
        ],
    );
    assert_eq!(
        ran.err.matches("was ended because").count(),
        1,
        "{}",
        ran.err
    );
    let listed = s.run(&["machine"]).expect(0, &["limit: 60 MB"]).out;
    assert!(listed.contains("ended for lack of memory"), "{listed}");
    assert!(listed.contains("used by parser: "), "{listed}");
    let mut words = neighbour.stdin.take().unwrap();
    words.write_all(b"lives\n").unwrap();
    finish(neighbour).expect(0, &["lives"]);
}

#[test]
fn the_first_command_sets_the_limit_and_the_next_ones_ask_nobody() {
    let Some(s) = sliced("memory_gb = 3\nreserve_gb = 1", None) else {
        return;
    };
    let (go, pid) = (s.w.dir.path().join("go"), s.w.dir.path().join("pid"));
    let line = format!(
        "echo $$ > '{}'; {}",
        pid.display(),
        until(go.to_str().unwrap())
    );
    let holds = spawn(&mut s.shell(&line));
    pid_in(&pid);
    let folder = s.folder();
    let limit = |name: &str| {
        std::fs::read_to_string(folder.join(name))
            .unwrap()
            .trim()
            .to_string()
    };
    assert_eq!(limit("memory.max"), (3u64 << 30).to_string());
    assert_eq!(limit("memory.swap.max"), "0");
    s.run(&["machine", "set", "--memory-gb", "2"])
        .expect(0, &["the limit is 2.0 GB now"]);
    assert_eq!(limit("memory.max"), (2u64 << 30).to_string());

    // With the limit there, a command asks systemd once, to be moved. One inside a command asks nothing.
    let calls = s.w.dir.path().join("calls");
    let script = format!(
        "echo \"$*\" >> '{}'; PATH=${{PATH#*:}} exec busctl \"$@\"",
        calls.display()
    );
    s.w.fake("busctl", &script);
    let program = env!("CARGO_BIN_EXE_wave-factory");
    let line = format!("cat /proc/self/cgroup; '{program}' shell 'echo inner'; '{program}' doctor");
    let said = "ok      shared memory: this shell is in the shared slice: a limit of 2.0 GB";
    let ran = ran(&mut s.shell(&line)).expect(0, &["inner\n", said]);
    let calls = std::fs::read_to_string(calls).unwrap();
    assert_eq!(calls.lines().count(), 1, "{calls}");
    assert!(calls.contains("StartTransientUnit"), "{calls}");
    // The project has a slice of its own below.
    let stem = s.slice.trim_end_matches(".slice");
    let own = ran.out.lines().next().unwrap();
    assert!(
        own.contains(&format!("/{stem}-parser\\x2d")) && own.ends_with(".scope"),
        "{own}"
    );
    assert!(!ran.err.contains("does not hold"), "{}", ran.err);
    std::fs::write(go, "").unwrap();
    finish(holds).expect(0, &[]);
}

#[test]
fn files_the_kernel_keeps_do_not_fill_the_slice() {
    let Some(s) = sliced("reserve_gb = 0", Some(150)) else {
        return;
    };
    // On a disk: in a folder that is memory itself the file would rightly count.
    let disk = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("kept-{}", std::process::id()));
    let go = s.w.dir.path().join("go");
    let ready = s.w.dir.path().join("ready");
    let line = format!(
        "head -c 90m /dev/zero > '{0}'; cat '{0}' > /dev/null; echo $$ > '{1}'; {2}",
        disk.display(),
        ready.display(),
        until(go.to_str().unwrap())
    );
    let holds = spawn(&mut s.shell(&line));
    pid_in(&ready);
    let folder = s.folder();
    let all: u64 = std::fs::read_to_string(folder.join("memory.current"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let out = s.run(&["machine"]).expect(0, &[]).out;
    let used = out.lines().find_map(|l| l.strip_prefix("used: ")).unwrap();
    let used: u64 = used.split(' ').next().unwrap().parse().unwrap();
    std::fs::remove_file(&disk).unwrap();
    std::fs::write(go, "").unwrap();
    finish(holds).expect(0, &[]);
    assert!(all >> 20 >= 80, "the kernel counts the file: {all}");
    assert!(used < 40, "{out}");
}

#[test]
fn a_slice_without_room_starts_one_at_a_time() {
    // The reserve is far above the limit, so there is never room.
    let Some(s) = sliced("slots = 4\nreserve_gb = 1", Some(150)) else {
        return;
    };
    let program = env!("CARGO_BIN_EXE_wave-factory");
    let log = s.w.dir.path().join("log");
    let one = format!(
        "'{program}' slot sh -c 'echo start >> \"{0}\"; sleep 0.1; echo end >> \"{0}\"'",
        log.display()
    );
    let ran = ran(&mut s.shell(&format!("{one} & {one} & {one} & wait"))).expect(0, &[]);
    assert_eq!(ran.err, "");
    let text = std::fs::read_to_string(log).unwrap();
    assert_eq!(text, "start\nend\n".repeat(3));
}

#[test]
fn a_gate_that_is_started_by_hand_joins_the_slice() {
    let Some(s) = sliced("reserve_gb = 0", Some(150)) else {
        return;
    };
    let config = "[project]\nname = \"parser\"\n[gate]\nmin_free_gb = 0\n[[gate.a]]\nname = \"where\"\n\
                  run = \"cat /proc/self/cgroup; exit 1\"\n";
    s.w.write("wave-factory.toml", config);
    s.w.commit("A gate that says where it is");
    s.run(&["gate", "a", "--wave", "001-parser"])
        .expect(1, &[&format!("/{}/", s.slice)]);
    shows(&s.w, &["slots: "]);
}

#[test]
fn a_build_outside_the_slice_is_seen() {
    let Some(s) = sliced("reserve_gb = 0", Some(150)) else {
        return;
    };
    // A shell with cargo's name, in a worktree of the project, that is there while it asks.
    s.w.git(&s.w.root, &["worktree", "add", "--quiet", "../elsewhere"]);
    let tree = s.w.root.parent().unwrap().join("elsewhere");
    let cargo = s.w.dir.path().join("cargo");
    symlink("/bin/sh", &cargo).unwrap();
    let asks = format!("'{}' machine; :", env!("CARGO_BIN_EXE_wave-factory"));
    let mut outside = Command::new(&cargo);
    s.w.prepare(outside.args(["-c", &asks]).current_dir(&tree));
    ran(&mut s.with(outside)).expect(
        0,
        &["project: parser, protected, builds outside the limit right now"],
    );
    let line = format!(
        "cd '{}'; '{}' -c \"{asks}\"",
        tree.display(),
        cargo.display()
    );
    ran(&mut s.shell(&line)).expect(0, &["project: parser, protected, /"]);
}
