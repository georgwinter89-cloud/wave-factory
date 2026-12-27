//! Programs of their own that agents use, such as Blender: those that the config names, and those that a wave calls again
//! and again without being told. Each gets a machine on the board.

use crate::classify::Call;
use crate::ctx::Ctx;
use crate::live::now_ms;
use crate::model::{Dir, Event, Kind};
use crate::project::plain_name;
use crate::rules::Rules;
use crate::runs::{self, Snapshot};
use crate::say::{Arg, Key, Say};
use crate::secrets::HIDDEN;
use crate::shell::{READERS, WRITERS};
use crate::source::Files;
use serde::Serialize;
use std::path::Path;

/// The board part of a program, before its name.
const PART: &str = "m:app-";

/// So many calls in one wave make a program that the config does not name worth a card.
const TIMES: u32 = 3;

/// What agents call by a bare name and what is still no program of its own, beside the readers and writers of `shell.rs`.
/// Into this list belongs what every Linux computer has for work with files, text, processes and services, what belongs to
/// the shell itself, what only runs a script or fetches packages, and what has another machine on the board. What a project
/// chooses for its work does not: a compiler of another language, a database, a converter for pictures.
const EVERYDAY: &str = "
    [ alias bg bind break builtin caller case cd command compgen complete continue coproc declare dirs disown do done echo
    elif else enable esac eval exec exit export false fc fg fi for function getopts hash help history if in jobs let local
    logout mapfile popd printf pushd pwd read readarray readonly return select set shift shopt source suspend test then time
    times trap true type typeset ulimit umask unalias unset until wait while

    arch b2sum base32 base64 basename basenc chattr chgrp chmod chown chroot cksum comm csplit cut date dd dir dircolors dirname
    env expand expr factor fmt fold groups head hostid id join link logname lsattr md5sum mkdir mkfifo mknod mktemp nice nl
    nohup nproc numfmt od paste pathchk pinky pr printenv ptx realpath rmdir runcon seq sha1sum sha224sum sha384sum
    sha512sum shred shuf sleep split stdbuf stty sum sync tac timeout tr tsort tty uname unexpand uniq unlink uptime users
    vdir whereis which who whoami yes

    ack ag bat bc col colordiff column cpio dc ed egrep ex exa eza fd fgrep fzf gawk getfacl hexdump iconv less locate
    look lsd man mawk mc more nano nvim patch pv rev setfacl strings tree updatedb vi view vim watch xargs xxd yq zcat zgrep

    7z bunzip2 bzip2 gunzip gzip lz4 tar unxz unzip xz zip zstd zstdcat

    at atop batch btop chrt chronyc cron crontab dmesg doas free fuser getent getconf hostname hostnamectl htop
    ionice iostat ipcs journalctl kill killall ldconfig ldd locale localectl logger loginctl lsblk lscpu lsipc lslocks lsmem
    lsmod lsns lsof lspci lsusb modinfo modprobe mount mountpoint mpstat nohup nsenter pgrep pidof pidstat pkexec pkill
    pmap prlimit ps pstree pwdx renice screen script service setpriv setsid slabtop ss su sudo swapoff swapon sysctl
    systemctl systemd-run taskset timedatectl tmux top udevadm umount unshare vmstat w
    blkid cal clear fallocate findmnt flock losetup namei reset tput xdg-open wl-copy wl-paste xclip

    dig ftp host ifconfig ip nc ncat netstat nslookup ping route rsync scp sftp ssh ssh-add ssh-agent ssh-keygen
    ssh-keyscan telnet tracepath traceroute whois

    awk bash busybox bun csh dash deno fish java ksh lua luajit node nodejs osascript perl php pwsh python ruby Rscript sh
    tclsh ts-node tsx zsh

    apk apt apt-cache apt-get brew bundle bundler composer conda corepack dnf dpkg emerge flatpak gem mamba makepkg nix nix-shell
    npm npx pacman paru pip pipenv pipx pnpm poetry port rpm rustup snap uv uvx yarn yay yum zypper

    cargo clippy-driver curl gh git rustc rustdoc rustfmt wave-factory wget
";

#[cfg(target_os = "macos")]
const EVERYDAY_HERE: &str = "
    open launchctl pbcopy pbpaste say sw_vers vm_stat diskutil defaults mdfind mdls plutil scutil caffeinate pmset
    system_profiler hdiutil ditto codesign xcrun xcode-select dscl networksetup screencapture afplay sips
";
#[cfg(not(target_os = "macos"))]
const EVERYDAY_HERE: &str = "";

/// How a script is called by its name; the shell runs `bash render.sh` as `render.sh`.
const SCRIPTS: [&str; 12] = [
    "sh", "bash", "zsh", "fish", "py", "pl", "rb", "js", "mjs", "ts", "lua", "php",
];

/// The program of the config that a command begins with.
pub fn configured<'a>(rules: &'a Rules, word: &str) -> Option<&'a str> {
    let mut all = rules.programs.iter();
    all.find(|p| p.is_called(word)).map(|p| p.name.as_str())
}

/// The name of a program that the config does not know, when it is plausible that the word is one: a bare name or a path
/// outside of the project, and nothing that a shell command needs anyway.
pub fn of_its_own(rules: &Rules, word: &str) -> Option<String> {
    let path = rules.red.whole_path(word);
    let path = wave_factory::project::plain(Path::new(&path));
    if word.contains('/') && (!path.is_absolute() || rules.is_own(&path)) {
        return None;
    }
    let name = path.file_name()?.to_str()?;
    let is_script = |(_, end): (&str, &str)| SCRIPTS.contains(&end);
    // `g++`: here the name is only shown, and becomes no part of a path.
    let is_one = plain_name(&name.replace('+', ""))
        && name.contains(|c: char| c.is_ascii_alphabetic())
        && !is_everyday(name)
        && !name.rsplit_once('.').is_some_and(is_script)
        // A name that is to stay hidden is none that a card could show.
        && rules.red.line(name, name.len()) == name;
    is_one.then(|| name.to_string())
}

/// `python3.12` is `python`.
fn is_everyday(name: &str) -> bool {
    let bare = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    let is_known = |name: &str| {
        READERS.contains(&name)
            || WRITERS.contains(&name)
            || EVERYDAY
                .split_whitespace()
                .chain(EVERYDAY_HERE.split_whitespace())
                .any(|x| x == name)
    };
    is_known(name) || is_known(bare)
}

pub fn call(name: &str) -> Call {
    Call::new(
        Kind::App,
        &format!("{PART}{name}"),
        Say::new(Key::Program).with("name", name),
    )
}

/// A program of the board and how often it was called.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Seen {
    pub name: String,
    pub calls: u32,
}

/// Every program that a wave called, in the order of the first call.
#[derive(Default)]
pub struct Calls(Vec<Seen>);

impl Calls {
    /// Counts the calls among these events. Each program gets one name in all of them, that of the config or else that of its
    /// first call: `Blender` of a flatpak is the same as `blender`. Says whether an event got another name.
    pub fn add(&mut self, rules: &Rules, events: &mut [Event]) -> bool {
        let mut is_other = false;
        for e in events.iter_mut().filter(|e| e.kind == Kind::App) {
            let Some(called) = e.target.strip_prefix(PART) else {
                continue;
            };
            let known = configured(rules, called);
            let is_it = |s: &Seen| s.name.eq_ignore_ascii_case(known.unwrap_or(called));
            let at = self.0.iter().position(is_it).unwrap_or_else(|| {
                self.0.push(Seen {
                    name: known.unwrap_or(called).into(),
                    calls: 0,
                });
                self.0.len() - 1
            });
            let seen = &mut self.0[at];
            seen.calls += u32::from(e.dir == Dir::Out);
            if seen.name != called {
                e.target = format!("{PART}{}", seen.name);
                e.say.args.insert("name", Arg::Text(seen.name.clone()));
                is_other = true;
            }
        }
        is_other
    }

    /// Those that the config does not name and that were called often enough. This is the only place that knows how often.
    pub fn noticed(&self, rules: &Rules) -> Vec<Seen> {
        let is_named = |s: &Seen| rules.programs.iter().any(|p| p.name == s.name);
        let often = self.0.iter().filter(|s| s.calls >= TIMES);
        often.filter(|s| !is_named(s)).cloned().collect()
    }
}

/// What `--programs` says about a noticed program.
#[derive(Serialize)]
struct Report {
    name: String,
    calls: u32,
    failed: usize,
    agents: Vec<String>,
    example: String,
}

/// The noticed programs of the named wave, or of the newest one, as JSON; an empty list when there is no wave.
pub fn report(ctx: &Ctx, run: Option<&str>) -> Result<String, String> {
    let now = now_ms();
    let ours = ctx.runs().into_iter().filter(|rd| ctx.is_ours(rd));
    let rd = match run {
        Some(id) => Some(ctx.wave(id)?),
        None => ours.max_by_key(|rd| {
            let src = Files { ctx, rd };
            runs::began(&runs::describe(&ctx.rules.red, &src, now).run)
        }),
    };
    let all = rd.map_or(Vec::new(), |rd| {
        told(&runs::snapshot(&ctx.rules, &Files { ctx, rd: &rd }, 0, now))
    });
    serde_json::to_string_pretty(&all).map_err(|e| e.to_string())
}

fn told(wave: &Snapshot) -> Vec<Report> {
    let label = |who: &str| {
        let agent = wave.agents.iter().find(|a| a.id == who);
        agent.map_or(who, |a| &a.label).to_string()
    };
    let one = |seen: &Seen| {
        let target = format!("{PART}{}", seen.name);
        let its = wave.events.iter().filter(|e| e.target == target);
        let mut agents = Vec::new();
        for e in its.clone() {
            let who = label(&e.who);
            if !agents.contains(&who) {
                agents.push(who);
            }
        }
        let mut calls = its.clone().filter(|e| e.dir == Dir::Out);
        let example = calls.find(|e| e.detail != HIDDEN);
        Report {
            name: seen.name.clone(),
            calls: seen.calls,
            failed: its.filter(|e| e.ok == Some(false)).count(),
            agents,
            example: example.map_or(String::new(), |e| e.detail.clone()),
        }
    };
    wave.noticed.iter().map(one).collect()
}
