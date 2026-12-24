//! A temporary project and the program run in it.

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};
use tempfile::TempDir;

pub struct World {
    /// Holds everything: the project, its worktrees, the state, fake programs.
    pub dir: TempDir,
    /// The main checkout.
    pub root: PathBuf,
}

pub struct Ran {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Ran {
    pub fn of(output: Output) -> Ran {
        Ran {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    /// The run ended with this code and said each of the words somewhere.
    #[track_caller]
    pub fn expect(self, code: i32, words: &[&str]) -> Ran {
        let all = format!("{}{}", self.out, self.err);
        assert_eq!(self.code, code, "{all}");
        for word in words {
            assert!(all.contains(word), "{word:?} is not in:\n{all}");
        }
        self
    }

    pub fn last_line(&self) -> &str {
        self.out.lines().last().unwrap_or("")
    }
}

/// A project with one area and a gate part A that is green.
pub const PLAIN: &str = "[[gate.a]]\nname = \"tests\"\nrun = \"echo tested\"\n";

pub const REDS_HEAD: &str = "# Known reds\n\n| test | message | class | owner | first | last | due | state |\n\
                             |---|---|---|---|---|---|---|---|\n";

impl World {
    /// A folder with git's settings and nothing else.
    pub fn empty() -> World {
        World::empty_named("parser")
    }

    fn empty_named(folder: &str) -> World {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap().join(folder);
        std::fs::create_dir(&root).unwrap();
        for folder in ["bin", "run"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        // Without the last table git would read the developer's own list of ignored files.
        let settings = "[user]\nname = alice\nemail = alice@example.com\n[init]\ndefaultBranch = main\n\
                        [core]\nexcludesFile = /dev/null\nattributesFile = /dev/null\n";
        std::fs::write(dir.path().join("gitconfig"), settings).unwrap();
        World { dir, root }
    }

    /// A committed project; `config` follows the tables [project], [gate] and [areas.*].
    pub fn new(config: &str) -> World {
        World::named("parser", config)
    }

    /// The same in a folder with a name of its own; the project is still called parser.
    pub fn named(folder: &str, config: &str) -> World {
        let world = World::empty_named(folder);
        world.git(&world.root, &["init", "--quiet"]);
        world.write("wave-factory.toml", &with_basics(config));
        world.write("factory/KNOWN-REDS.md", REDS_HEAD);
        world.write("src/lib.rs", "pub fn parse() {}\n");
        world.write(".gitignore", "target/\n");
        world.commit("The parser");
        world
    }

    pub fn write(&self, path: &str, text: &str) {
        write(&self.root.join(path), text);
    }

    pub fn commit(&self, message: &str) -> String {
        self.commit_in(&self.root.clone(), message)
    }

    pub fn commit_in(&self, folder: &Path, message: &str) -> String {
        self.git(folder, &["add", "--all"]);
        self.git(folder, &["commit", "--quiet", "-m", message]);
        self.git(folder, &["rev-parse", "HEAD"])
    }

    pub fn prepare(&self, command: &mut Command) {
        let path = std::env::var("PATH").unwrap();
        for (key, _) in std::env::vars_os() {
            let name = key.to_string_lossy();
            // git sets its own for a hook: a test run started by one would work on the surrounding repository. The other
            // ones are there when the tests run inside a wave, a gate or a slot.
            let is_runner = name.starts_with("CARGO_TARGET_") && name.ends_with("_RUNNER");
            if name.starts_with("GIT_") || name.starts_with("WAVE_FACTORY_") || is_runner {
                command.env_remove(key);
            }
        }
        command
            .env(
                "PATH",
                format!("{}:{path}", self.dir.path().join("bin").display()),
            )
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
            .env("XDG_RUNTIME_DIR", self.dir.path().join("run"))
            .env("WAVE_FACTORY_SLICE", "app-wavefactorytest.slice")
            .env("GIT_CONFIG_GLOBAL", self.dir.path().join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1");
        for key in [
            // It leads to the user's systemd, wherever the runtime folder is.
            "DBUS_SESSION_BUS_ADDRESS",
            // A developer's own settings for the compiler.
            "CARGO_TARGET_DIR",
            "CARGO_BUILD_TARGET_DIR",
            "RUSTFLAGS",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_BUILD_RUSTFLAGS",
            "RUSTC_WRAPPER",
            "CARGO_BUILD_RUSTC_WRAPPER",
            "RUSTC_WORKSPACE_WRAPPER",
            // Set when nextest runs these tests; a test program then leaves no record.
            "NEXTEST",
        ] {
            command.env_remove(key);
        }
    }

    pub fn git_ran(&self, folder: &Path, args: &[&str]) -> Ran {
        let mut git = Command::new("git");
        git.current_dir(folder).args(args);
        self.prepare(&mut git);
        Ran::of(git.output().unwrap())
    }

    pub fn git(&self, folder: &Path, args: &[&str]) -> String {
        let ran = self.git_ran(folder, args);
        assert_eq!(ran.code, 0, "git {args:?}: {}{}", ran.out, ran.err);
        ran.out.trim_end().to_string()
    }

    /// The agent that the last commit names, read as Wellenblick reads it.
    pub fn agent_of_head(&self, folder: &Path) -> String {
        let key = wave_factory::git::WAVE_AGENT;
        let format = format!("--format=%(trailers:key={key},valueonly)");
        self.git(folder, &["log", "-1", &format])
    }

    /// The program, ready to run in `folder`.
    pub fn program(&self, folder: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_wave-factory"));
        command.current_dir(folder).args(args).stdin(Stdio::null());
        self.prepare(&mut command);
        // A test run in the background of a script has Ctrl-C ignored, and its children inherit that.
        // SAFETY: between fork and exec only signal is called, which is allowed there.
        unsafe {
            command.pre_exec(|| {
                for signal in [libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGHUP] {
                    libc::signal(signal, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        command
    }

    pub fn run(&self, args: &[&str]) -> Ran {
        self.run_in(&self.root, args)
    }

    pub fn run_in(&self, folder: &Path, args: &[&str]) -> Ran {
        Ran::of(self.program(folder, args).output().unwrap())
    }

    pub fn run_as_agent(&self, folder: &Path, args: &[&str]) -> Ran {
        Ran::of(
            self.program(folder, args)
                .env("WAVE_FACTORY_AGENT", "build PA")
                .output()
                .unwrap(),
        )
    }

    /// Starts the program and keeps what it prints.
    pub fn start(&self, args: &[&str]) -> Child {
        spawn(&mut self.program(&self.root, args))
    }

    /// The project's folder below the state folder.
    pub fn state(&self) -> PathBuf {
        let config: Value =
            serde_json::from_str(&self.run(&["config", "--json"]).expect(0, &[]).out).unwrap();
        config["state"].as_str().unwrap().into()
    }

    pub fn record(&self, run: &str) -> Value {
        let file = self.state().join("results").join(run).join("run.json");
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
    }

    /// Plans a wave with these lanes, given as id and owned path.
    pub fn plan(&self, wave: &str, size: &str, lanes: &[(&str, &str)]) -> Ran {
        let lanes: Vec<Value> = lanes.iter().map(|(id, owned)| lane(id, owned)).collect();
        self.plan_file(&wave_file(wave, size, lanes))
    }

    pub fn plan_file(&self, wave: &Value) -> Ran {
        let file = self.dir.path().join("wave.json");
        std::fs::write(&file, wave.to_string()).unwrap();
        self.run(&["plan", file.to_str().unwrap()])
    }

    /// A small wave whose lane PA has added `file`, up to a green gate in the lane's worktree. Gives the worktree.
    pub fn finished_wave(&self, wave: &str, file: &str) -> PathBuf {
        self.plan(wave, "small", &[("PA", "src/")]).expect(0, &[]);
        self.run(&["worktree", "add", "PA", wave, "main"])
            .expect(0, &[]);
        let lane = self.worktree(wave, "PA");
        write(&lane.join(file), "pub fn new() {}\n");
        self.commit_in(&lane, "PA: a new function");
        self.run_in(&lane, &["gate", "all", "--wave", wave])
            .expect(0, &["GREEN"]);
        lane
    }

    pub fn worktree(&self, wave: &str, id: &str) -> PathBuf {
        self.root
            .parent()
            .unwrap()
            .join(format!("parser-wt/{wave}-{id}"))
    }

    /// Puts a shell script in front of everything else on PATH.
    pub fn fake(&self, name: &str, script: &str) {
        self.script(&self.dir.path().join("bin").join(name), script);
    }

    /// Makes the script a hook of the project's repository.
    pub fn hook(&self, name: &str, script: &str) {
        self.script(&self.root.join(".git/hooks").join(name), script);
    }

    pub fn script(&self, file: &Path, text: &str) {
        use std::os::unix::fs::PermissionsExt;
        write(file, &format!("#!/bin/sh\n{text}\n"));
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A script in front of git: the shell lines run before the real one, which `$GIT` starts.
    pub fn fake_git(&self, script: &str) {
        let real = which("git");
        self.fake(
            "git",
            &format!("GIT='{real}'\n{script}\nexec \"$GIT\" \"$@\""),
        );
    }
}

fn which(program: &str) -> String {
    let path = std::env::var("PATH").unwrap();
    let mut all = path.split(':').map(|folder| format!("{folder}/{program}"));
    all.find(|file| Path::new(file).is_file()).unwrap()
}

fn with_basics(config: &str) -> String {
    format!(
        "[project]\nname = \"parser\"\n[areas.core]\npaths = [\"src/\"]\n[areas.docs]\npaths = [\"docs/\"]\n\
         [gate]\nmin_free_gb = 0\n{config}"
    )
}

pub fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

pub fn lane(id: &str, owned: &str) -> Value {
    serde_json::json!({ "id": id, "title": "A lane", "areas": ["core"], "owned": [owned], "text": "Do it." })
}

pub fn wave_file(wave: &str, size: &str, lanes: Vec<Value>) -> Value {
    serde_json::json!({ "wave": wave, "size": size, "goal": "A better parser", "base": "main", "lanes": lanes })
}

/// A script beside the plugin's own tests.
pub fn plugin_test(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin/tests");
    folder.join(name)
}

/// Waits until `there` gives something.
#[track_caller]
pub fn wait_for<T>(what: &str, mut there: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = there() {
            return found;
        }
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "{what} did not come"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Shell words that wait for a file, but not for ever: after a failed test nobody is left to write it. They also end
/// with the test, whose folder is gone then.
pub fn until(file: &str) -> String {
    format!(
        "n=0; while [ ! -e '{file}' ] && [ $n -lt 1000 ] && env pwd >/dev/null 2>&1; do sleep 0.02; n=$((n+1)); done"
    )
}

/// The first line the program says on standard error; fails when none comes.
#[track_caller]
pub fn first_word(child: &mut Child) -> String {
    let words = child.stderr.take().unwrap();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let read = BufReader::new(words).read_line(&mut line);
        // Nobody listens any more when the test has failed.
        let _ = send.send(read.map(|_| line));
    });
    receive
        .recv_timeout(Duration::from_secs(10))
        .expect("a line on standard error")
        .unwrap()
}

pub fn spawn(command: &mut Command) -> Child {
    let piped = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    piped.spawn().unwrap()
}

/// Waits for the end, but not for ever: a run that hangs is a failed test, not a hanging one.
#[track_caller]
pub fn finish(child: Child) -> Ran {
    finish_within(child, 30)
}

#[track_caller]
pub fn finish_within(child: Child, seconds: u64) -> Ran {
    let pid = child.id();
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // Nobody listens any more when the time is over.
        let _ = send.send(child.wait_with_output());
    });
    match receive.recv_timeout(Duration::from_secs(seconds)) {
        Ok(output) => Ran::of(output.unwrap()),
        Err(_) => {
            // TERM lets the program stop what it has started.
            crate::harness::send(pid, "TERM");
            panic!("the run was not over after {seconds} s");
        }
    }
}

pub fn send(pid: u32, signal: &str) {
    send_to(&pid.to_string(), signal);
}

/// To every process of the group, as a terminal does it.
pub fn send_to_group(pid: u32, signal: &str) {
    send_to(&format!("-{pid}"), signal);
}

fn send_to(whom: &str, signal: &str) {
    let sent = Command::new("kill")
        .args([&format!("-{signal}"), "--", whom])
        .status()
        .unwrap();
    assert!(sent.success());
}

/// Whether the process runs; one that has ended and waits for its parent does not.
pub fn runs(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.rsplit_once(") ")
        .is_some_and(|(_, rest)| !rest.starts_with('Z'))
}

/// The process id a script wrote into a file.
pub fn pid_in(path: &Path) -> u32 {
    wait_for("the process id", || {
        std::fs::read_to_string(path).ok()?.trim().parse().ok()
    })
}
