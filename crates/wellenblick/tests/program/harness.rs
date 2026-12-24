//! The programs, started as their user starts them.

use std::fs::Permissions;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::{OnceLock, mpsc};
use std::time::{Duration, Instant};

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_wellenblick");

/// The other program of the workspace. cargo builds only this package's programs for its tests, so it is built here,
/// from the same sources and beside this one.
pub fn wave_factory() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let folder = Path::new(PROGRAM).parent().unwrap();
        let mut build = Command::new(env!("CARGO"));
        build
            .args(["build", "--quiet", "--offline", "--package", "wave-factory"])
            .arg("--target-dir")
            .arg(folder.parent().unwrap())
            .current_dir(env!("CARGO_MANIFEST_DIR"));
        if folder.ends_with("release") {
            build.arg("--release");
        }
        assert!(build.status().unwrap().success());
        folder.join("wave-factory")
    })
}

/// A program with a home of its own, so that nothing of the user's is read or written: neither their settings of the
/// computer nor the memory their builds share.
pub fn at_home(home: &Path, program: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(program);
    for (key, _) in std::env::vars_os() {
        let name = key.to_string_lossy();
        // The tests may run inside a wave, a gate or a slot.
        let is_runner = name.starts_with("CARGO_TARGET_") && name.ends_with("_RUNNER");
        if name.starts_with("WAVE_FACTORY_") || is_runner {
            c.env_remove(key);
        }
    }
    // Only a folder that is there and this user's own is taken.
    let runtime = home.join("runtime");
    std::fs::create_dir_all(&runtime).unwrap();
    std::fs::set_permissions(&runtime, Permissions::from_mode(0o700)).unwrap();
    c.args(args)
        .current_dir(home)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_RUNTIME_DIR", runtime)
        .env("WAVE_FACTORY_SLICE", "app-wavefactorytest.slice")
        .env("CLAUDE_CONFIG_DIR", home.join("claude"))
        // It leads to the user's systemd, wherever the runtime folder is.
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        // cargo-nextest sets it, and below it `slot` writes no record.
        .env_remove("NEXTEST")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTC_WORKSPACE_WRAPPER");
    c
}

pub fn program(home: &Path, args: &[&str]) -> Command {
    at_home(home, Path::new(PROGRAM), args)
}

pub struct Running {
    child: Child,
    pub port: u16,
}

impl Running {
    pub fn start(command: &mut Command) -> Self {
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let out = child.stdout.take().unwrap();
        // Built before anything can fail, so that the program is stopped in any case.
        let mut running = Running { child, port: 0 };
        let (tell, told) = mpsc::channel();
        std::thread::spawn(move || {
            let mut line = String::new();
            // A test that has stopped waiting no longer listens.
            let _ = tell.send(BufReader::new(out).read_line(&mut line).map(|_| line));
        });
        let line = told.recv_timeout(Duration::from_secs(20));
        let line = line.expect("the program prints its address").unwrap();
        let port = line
            .trim_end()
            .rsplit_once(" http://127.0.0.1:")
            .and_then(|(_, port)| port.trim_end_matches('/').parse().ok());
        running.port = port.unwrap_or_else(|| panic!("no address in {line:?}"));
        running
    }

    pub fn get(&self, path: &str) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let host = format!("Host: 127.0.0.1:{}", self.port);
        write!(
            s,
            "GET {path} HTTP/1.1\r\n{host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        answer
    }

    /// Saves settings as the page does: the status and the answer.
    pub fn save(&self, body: &str) -> (u16, String) {
        self.post("/api/settings", body)
    }

    /// Changes something as the page does: the status and the answer.
    pub fn post(&self, path: &str, body: &str) -> (u16, String) {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let (host, n) = (format!("127.0.0.1:{}", self.port), body.len());
        let head =
            format!("Host: {host}\r\nOrigin: http://{host}\r\nContent-Type: application/json");
        write!(
            s,
            "POST {path} HTTP/1.1\r\n{head}\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{body}"
        )
        .unwrap();
        let mut answer = String::new();
        s.read_to_string(&mut answer).unwrap();
        let (head, body) = answer.split_once("\r\n\r\n").unwrap();
        (head[9..12].parse().unwrap(), body.into())
    }

    /// Reads the live board from its first message on until `there` finds what it waits for. Gives the open stream.
    #[track_caller]
    pub fn live(&self, what: &str, there: impl Fn(&str) -> bool) -> TcpStream {
        let mut s = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        let host = format!("Host: 127.0.0.1:{}", self.port);
        write!(s, "GET /api/live HTTP/1.1\r\n{host}\r\n\r\n").unwrap();
        let end = Instant::now() + Duration::from_secs(30);
        let (mut bytes, mut part) = (Vec::new(), [0; 4096]);
        while !there(&String::from_utf8_lossy(&bytes)) {
            let n = s.read(&mut part).unwrap_or(0);
            bytes.extend(&part[..n]);
            let said = String::from_utf8_lossy(&bytes);
            assert!(n > 0 && Instant::now() < end, "{what} is not in:\n{said}");
        }
        s
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}

pub fn write(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

pub fn git(folder: &Path, args: &[&str]) {
    let mut c = Command::new("git");
    for (name, _) in std::env::vars().filter(|(n, _)| n.starts_with("GIT_")) {
        c.env_remove(name);
    }
    let alice = [
        "-c",
        "user.name=alice",
        "-c",
        "user.email=alice@example.org",
    ];
    let out = c
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .arg("-C")
        .arg(folder)
        .args(alice)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
}

/// Runs the program to its end; one that goes on instead is stopped, and the test fails.
pub fn ends(command: &mut Command) -> Output {
    let piped = command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = piped.spawn().unwrap();
    let end = Instant::now() + Duration::from_secs(20);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > end {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("{command:?} does not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}
