//! The slice and its limit. These tests need the user's systemd. Each has a slice of its own and takes it away again;
//! where there is no systemd, in a container perhaps, they say so and pass.

use super::{PROGRAM, list, protected, ran, settings_file, shell, shows, waits};
use crate::harness::{World, finish, pid_in, spawn, wait_for, write};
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
        // A slice that got a limit and never ran anything is none that systemd could stop, and its folder in the kernel's tree
        // stays. After most tests it is gone by now. The kernel removes no folder that is in use, and a panic in here would
        // end all tests.
        let Some(folder) = place(&self.slice) else {
            return;
        };
        let below = std::fs::read_dir(&folder).into_iter().flatten().flatten();
        let stem = self.slice.trim_end_matches(".slice");
        for part in below.filter(|e| e.file_name().to_string_lossy().starts_with(stem)) {
            let _ = std::fs::remove_dir(part.path());
        }
        let _ = std::fs::remove_dir(folder);
    }
}

/// The folder of a test's slice in the kernel's tree, whether it is there or not. Only a name that [`sliced`] made in this
/// process has one, because it gets removed.
fn place(slice: &str) -> Option<PathBuf> {
    if !slice.starts_with(&format!("app-wavefactorytest{}x", std::process::id())) {
        return None;
    }
    let asked = Command::new("systemctl")
        .args(["--user", "show", "--property=ControlGroup", "--value"])
        .output()
        .ok()?;
    let manager = String::from_utf8(asked.stdout).ok()?;
    let manager = manager.trim().strip_prefix('/')?;
    let apps = Path::new("/sys/fs/cgroup").join(manager).join("app.slice");
    Some(apps.join(slice))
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

/// A protected project whose commands may use a slice.
fn sliced(settings: &str) -> Option<Sliced> {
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
    Some(Sliced { w, slice })
}

impl Sliced {
    /// Gives the slice a limit that machine.toml cannot name, which knows whole gigabytes. The next command that joins
    /// would take it back, so those that need it are in the slice by now.
    fn limit_to(&self, mb: u32) {
        let limit = format!("MemoryMax={mb}M");
        let args = ["set-property", "--runtime", &self.slice, &limit];
        assert!(systemctl(&args));
    }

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
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    // Nobody else asks for memory meanwhile: while the killed one's is not free yet, the kernel would end the next one.
    let at = |name: &str| s.w.dir.path().join(name);
    let (pid, greedy, go) = (at("pid"), at("greedy"), at("go"));
    let line = format!("echo $$ > '{}'; read word; echo $word", pid.display());
    let mut neighbour = spawn(s.shell(&line).stdin(Stdio::piped()));
    pid_in(&pid);
    // One that somebody kills hears nothing about memory. Then `dd` reads one block of that size, which is more than the
    // limit.
    let line = format!(
        "{}; '{PROGRAM}' slot sh -c 'kill -KILL $$'; echo $?; \
         '{PROGRAM}' slot dd if=/dev/zero of=/dev/null bs=150M count=1; echo $?; echo goes on",
        waits(&greedy, &go)
    );
    let greedy_one = spawn(&mut s.shell(&line));
    pid_in(&greedy);
    s.limit_to(60);
    std::fs::write(go, "").unwrap();
    let ran = finish(greedy_one).expect(
        0,
        &[
            "137\n137\ngoes on\n",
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

/// systemd makes the folder with the limit, before anything runs in the slice.
#[test]
fn a_test_takes_its_slice_away_also_when_nothing_ran_in_it() {
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let folder = place(&s.slice).expect("the tree of the user's systemd");
    // Refused behind the limit, as it goes when systemd is too busy.
    let half = "case \"$*\" in *StartTransientUnit*) echo 'not now' >&2; exit 1;; esac\n\
                PATH=${PATH#*:} exec busctl \"$@\"";
    s.w.fake("busctl", half);
    ran(&mut s.shell("true")).expect(0, &["the shared memory limit does not hold here"]);
    assert!(folder.join("memory.max").exists(), "{}", folder.display());
    drop(s);
    assert!(!folder.exists(), "{}", folder.display());

    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let folder = place(&s.slice).unwrap();
    assert_eq!(folder, s.folder());
    drop(s);
    assert!(!folder.exists(), "{}", folder.display());
    assert_eq!(place("app-wavefactory.slice"), None);
}

/// Two of one name have a number each, and the folder says whose it is.
#[test]
fn two_projects_of_one_name_have_a_share_each() {
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let other = s.w.root.with_file_name("other");
    let clone = ["clone", "--quiet", ".", other.to_str().unwrap()];
    s.w.git(&s.w.root, &clone);
    let settings = std::fs::read_to_string(settings_file(&s.w)).unwrap();
    let both = format!("{settings}[[project]]\npath = \"{}\"\n", other.display());
    std::fs::write(settings_file(&s.w), both).unwrap();
    let go = s.w.dir.path().join("go");
    let start = |(n, root): (usize, &PathBuf)| {
        let pid = s.w.dir.path().join(format!("pid{n}"));
        let line = waits(&pid, &go);
        let child = spawn(&mut s.with(s.w.program(root, &["shell", "--", &line])));
        pid_in(&pid);
        child
    };
    let roots = [&s.w.root, &other];
    let held: Vec<_> = roots.into_iter().enumerate().map(start).collect();
    let listed = s.run(&["machine"]).expect(0, &[]).out;
    for root in roots {
        let line = format!("used by parser, {}: ", root.display());
        assert!(listed.contains(&line), "{line}\n{listed}");
    }
    // Off the list, it still uses memory.
    std::fs::write(settings_file(&s.w), settings).unwrap();
    let words = "used by parser, in a folder that is not known (parser-";
    s.run(&["machine"]).expect(0, &[words]);
    // Nor does a list that nobody can read take the numbers away.
    let known = s.w.dir.path().join("state/wave-factory/projects.json");
    write(&known, "no list");
    let listed = s.run(&["machine"]).expect(2, &["is no list of folders"]);
    assert_eq!(listed.out.matches(words).count(), 2, "{}", listed.out);
    std::fs::write(&go, "").unwrap();
    for child in held {
        finish(child).expect(0, &[]);
    }
}

#[test]
fn the_first_command_sets_the_limit_and_the_next_ones_ask_nobody() {
    let Some(s) = sliced("memory_gb = 3\nreserve_gb = 1") else {
        return;
    };
    let (go, pid) = (s.w.dir.path().join("go"), s.w.dir.path().join("pid"));
    let holds = spawn(&mut s.shell(&waits(&pid, &go)));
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
    // One that is written by hand holds from the next command on.
    list(&s.w, "memory_gb = 4\nreserve_gb = 1");
    ran(&mut s.shell("true")).expect(0, &[]);
    assert_eq!(limit("memory.max"), (4u64 << 30).to_string());
    s.run(&["machine", "set", "--memory-gb", "2"])
        .expect(0, &["the limit is 2.0 GB now"]);
    assert_eq!(limit("memory.max"), (2u64 << 30).to_string());
    // A slip of the finger does not lift it for everything that runs.
    let good = std::fs::read_to_string(settings_file(&s.w)).unwrap();
    std::fs::write(settings_file(&s.w), format!("slot = 3\n{good}")).unwrap();
    ran(&mut s.shell("true")).expect(0, &["until that is repaired the defaults hold"]);
    assert_eq!(limit("memory.max"), (2u64 << 30).to_string());
    std::fs::write(settings_file(&s.w), good).unwrap();

    // With the limit there, a command asks systemd once, to be moved. One inside a command asks nothing.
    let calls = s.w.dir.path().join("calls");
    let script = format!(
        "echo \"$*\" >> '{}'; PATH=${{PATH#*:}} exec busctl \"$@\"",
        calls.display()
    );
    s.w.fake("busctl", &script);
    let line = format!("cat /proc/self/cgroup; '{PROGRAM}' shell 'echo inner'; '{PROGRAM}' doctor");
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
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    // On a disk: in a folder that is memory itself the file would rightly count.
    let disk = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("kept-{}", std::process::id()));
    let go = s.w.dir.path().join("go");
    let ready = s.w.dir.path().join("ready");
    let line = format!(
        "head -c 90m /dev/zero > '{0}'; cat '{0}' > /dev/null; {1}",
        disk.display(),
        waits(&ready, &go)
    );
    let holds = spawn(&mut s.shell(&line));
    pid_in(&ready);
    let folder = s.folder();
    let used = || {
        let out = s.run(&["machine"]).expect(0, &[]).out;
        let used = out.lines().find_map(|l| l.strip_prefix("used: ")).unwrap();
        let mb = used.strip_suffix(" MB").unwrap_or("9999");
        mb.parse::<u64>().unwrap()
    };
    // The kernel brings `memory.stat` up to date up to two seconds after `memory.current`.
    wait_for("less than 40 MB in use", || (used() < 40).then_some(()));
    let all = std::fs::read_to_string(folder.join("memory.current")).unwrap();
    let all: u64 = all.trim().parse().unwrap();
    std::fs::remove_file(&disk).unwrap();
    std::fs::write(go, "").unwrap();
    finish(holds).expect(0, &[]);
    assert!(all >> 20 >= 80, "the kernel still counts the file: {all}");
}

#[test]
fn a_slice_without_room_starts_one_at_a_time() {
    // The reserve is far above the limit, so there is never room.
    let Some(s) = sliced("slots = 4\nreserve_gb = 1") else {
        return;
    };
    let at = |name: &str| s.w.dir.path().join(name);
    let (log, pid, go) = (at("log"), at("pid"), at("go"));
    let one = format!(
        "'{PROGRAM}' slot sh -c 'echo start >> \"{0}\"; sleep 0.1; echo end >> \"{0}\"'",
        log.display()
    );
    let line = format!("{}; {one} & {one} & {one} & wait", waits(&pid, &go));
    let all = spawn(&mut s.shell(&line));
    pid_in(&pid);
    s.limit_to(150);
    std::fs::write(go, "").unwrap();
    let ran = finish(all).expect(0, &[]);
    assert_eq!(ran.err, "");
    let text = std::fs::read_to_string(log).unwrap();
    assert_eq!(text, "start\nend\n".repeat(3));
}

/// systemd before version 253 knows no OOMPolicy for a scope and refuses the whole call. And after a time without the limit
/// the next one is said again.
#[test]
fn an_older_systemd_is_asked_without_what_it_does_not_know() {
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    let note = "the shared memory limit does not hold here";
    let said = || ran(&mut s.shell("cat /proc/self/cgroup"));
    s.w.fake("busctl", "echo 'not now' >&2; exit 1");
    assert!(said().err.contains(note));
    assert_eq!(said().err, "");
    let old = "case \"$*\" in *OOMPolicy*) echo 'Cannot set property OOMPolicy, or unknown property.' >&2; exit 1;; esac\n\
               PATH=${PATH#*:} exec busctl \"$@\"";
    s.w.fake("busctl", old);
    let joined = said();
    assert!(joined.out.contains(&s.slice), "{}", joined.out);
    assert_eq!(joined.err, "");
    s.w.fake("busctl", "echo 'not now' >&2; exit 1");
    let again = said();
    assert!(again.err.contains(note), "{}", again.err);
}

#[test]
fn a_gate_that_is_started_by_hand_joins_the_slice() {
    let Some(s) = sliced("reserve_gb = 0") else {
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
    let Some(s) = sliced("reserve_gb = 0") else {
        return;
    };
    // A shell with cargo's name, in a worktree of the project, that is there while it asks.
    s.w.git(&s.w.root, &["worktree", "add", "--quiet", "../elsewhere"]);
    let tree = s.w.root.parent().unwrap().join("elsewhere");
    let cargo = s.w.dir.path().join("cargo");
    symlink("/bin/sh", &cargo).unwrap();
    let asks = format!("'{PROGRAM}' machine; :");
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
