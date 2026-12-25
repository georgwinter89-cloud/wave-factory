//! Shell commands classified: the most telling simple command decides (a build beats a `cat`, a held device beats
//! everything), and every knowledge file the command touches lights its bank.

use crate::bash::{Simple, simple_commands};
use crate::classify::{Call, bank_of, base_name};
use crate::factory;
use crate::model::Kind;
use crate::programs;
use crate::python;
use crate::rules::{Place, Rules};
use crate::say::{Key, Say};
use crate::secrets;

pub const READERS: [&str; 22] = [
    "cat",
    "sed",
    "head",
    "tail",
    "grep",
    "rg",
    "ls",
    "find",
    "wc",
    "awk",
    "less",
    "diff",
    "cmp",
    "stat",
    "du",
    "df",
    "md5sum",
    "sha256sum",
    "jq",
    "sort",
    "file",
    "readlink",
];
pub const WRITERS: [&str; 8] = [
    "cp", "mv", "rm", "touch", "tee", "ln", "truncate", "install",
];

pub struct Pick {
    pub prio: u8,
    pub call: Call,
}

pub fn classify(rules: &Rules, cmd: &str, desk: bool) -> Call {
    let mut best: Option<Pick> = None;
    let (mut reads, mut writes) = (Vec::new(), Vec::new());
    let own = crate::bash::functions(cmd);
    let commands = simple_commands(cmd);
    for sc in &commands {
        banks_of(sc, &mut reads, &mut writes);
        if !sc.words.first().is_some_and(|w| own.contains(w))
            && let Some(p) = pick(rules, sc, desk)
            && best.as_ref().is_none_or(|b| p.prio > b.prio)
        {
            best = Some(p);
        }
    }
    if commands.iter().any(is_python) {
        let python::Touched {
            reads: r,
            writes: w,
            is_hidden,
        } = python::touched(cmd);
        r.iter().for_each(|b| add(&mut reads, Some(b)));
        w.iter().for_each(|b| add(&mut writes, Some(b)));
        if is_hidden {
            // `open(sys.argv[1], 'w')`
            let own = commands.iter().filter(|sc| is_python(sc));
            let own = own.flat_map(|sc| sc.words.iter().skip(1));
            own.for_each(|w| add(&mut writes, bank_of(w)));
        }
    }
    // What is read and written by one command is written.
    reads.retain(|b| !writes.contains(b));
    let mut call = best.map_or_else(|| Call::new(Kind::Other, "", Key::Shell), |p| p.call);
    if !writes.is_empty() && matches!(call.kind, Kind::Read | Kind::Other | Kind::Write) {
        if call.kind != Kind::Write {
            call.say = Key::Knowledge.into();
        }
        call.kind = Kind::Write;
        call.target = writes[0].clone();
    } else if !reads.is_empty() && call.target == "m:files" && call.kind == Kind::Read {
        call.target = reads[0].clone();
    }
    let reads = reads.into_iter().map(|b| (Kind::Read, b));
    let writes = writes.into_iter().map(|b| (Kind::Write, b));
    let others = reads.chain(writes).filter(|(_, b)| *b != call.target);
    call.also.extend(others);
    call.detail = if commands.iter().any(fills_secret_file) {
        secrets::HIDDEN.into()
    } else {
        rules.red.line(&crate::bash::drop_heredocs(cmd), 160)
    };
    call.secret = secrets::touches(cmd);
    if call.secret && call.kind == Kind::App {
        // The card of a program shows one of its calls as an example.
        call.detail = secrets::HIDDEN.into();
    }
    call
}

fn add(list: &mut Vec<String>, bank: Option<&str>) {
    if let Some(b) = bank
        && !list.iter().any(|x| x == b)
    {
        list.push(b.to_string());
    }
}

fn edits_in_place(w: &[String]) -> bool {
    matches!(w.first().map(String::as_str), Some("sed" | "perl"))
        && w.iter().any(|x| x.starts_with("-i"))
}

/// `echo NAME=value >> .env`: the command itself holds what the file is there to keep.
fn fills_secret_file(sc: &Simple) -> bool {
    let into = |w: &String| secrets::touches(w);
    let args = edits_in_place(&sc.words) || sc.words.first().is_some_and(|w| w == "tee");
    sc.writes_to.as_ref().is_some_and(into) || (args && sc.words.iter().skip(1).any(into))
}

fn banks_of(sc: &Simple, reads: &mut Vec<String>, writes: &mut Vec<String>) {
    let head = sc.words.first().map(String::as_str).unwrap_or("");
    let writer = edits_in_place(&sc.words) || WRITERS.contains(&head);
    // A copy or a link reads all that it names but the last one.
    let copies = matches!(head, "cp" | "ln" | "install");
    let last = sc.words.iter().rposition(|w| !w.starts_with('-'));
    for (i, w) in sc.words.iter().enumerate().skip(1) {
        let is_written = writer && (!copies || Some(i) == last);
        add(if is_written { writes } else { reads }, bank_of(w));
    }
    add(writes, sc.writes_to.as_deref().and_then(bank_of));
}

fn is_python(sc: &Simple) -> bool {
    let head = sc.words.first().map_or("", String::as_str);
    let name = head.rsplit('/').next();
    name.is_some_and(|name| name.starts_with("python"))
}

/// What one simple command does. A higher `prio` is more telling.
pub fn pick(rules: &Rules, sc: &Simple, desk: bool) -> Option<Pick> {
    let (prio, mut call) = sort(rules, sc, desk)?;
    call.bg = sc.background;
    Some(Pick { prio, call })
}

fn sort(rules: &Rules, sc: &Simple, desk: bool) -> Option<(u8, Call)> {
    let w = &sc.words;
    let head = w.first()?.as_str();
    let last = || base_name(rules, w.last().map(String::as_str).unwrap_or(""));
    if head.rsplit('/').next() == Some("wave-factory") {
        return Some(factory::call(rules, w, desk));
    }
    if let Some((name, place)) = rules.step(w) {
        let say = Say::new(Key::Step).with("name", rules.red.line(name, 40));
        return Some(match (place, desk) {
            (Place::Precheck, _) => (85, Call::new(Kind::Precheck, "m:precheck", say)),
            (Place::GateA, true) => (90, Call::new(Kind::Test, "g:A", say)),
            (Place::GateB, true) => (90, Call::new(Kind::Test, "g:B", say)),
            // An agent that runs a gate's command tests its own work; it is not the gate.
            (_, false) => (85, Call::new(Kind::Test, "m:tests", say)),
        });
    }
    if head == "cargo" {
        return cargo(rules, w);
    }
    if head == "git" {
        return git(rules, w, desk);
    }
    if let Some(name) = programs::configured(rules, head) {
        return Some((66, programs::call(name)));
    }
    if head == "gh" {
        return Some((70, Call::new(Kind::Web, "m:web", Key::GitHub)));
    }
    if matches!(head, "curl" | "wget") {
        return Some((70, Call::new(Kind::Web, "m:web", Key::Fetches)));
    }
    let waits_for_process = head == "tail" && w.iter().any(|x| x.starts_with("--pid"));
    if waits_for_process || matches!(head, "sleep" | "wait" | "until") {
        return Some((50, Call::new(Kind::Wait, "", Key::Waits)));
    }
    if let Some(name) = programs::of_its_own(rules, head) {
        return Some((65, programs::call(&name)));
    }
    let store = |key: Key, file: String| {
        Call::new(Kind::Write, "m:files", Say::new(key).with("file", file))
    };
    if edits_in_place(w) {
        return Some((60, store(Key::Edits, last())));
    }
    if WRITERS.contains(&head) {
        return Some((55, store(Key::Stores, last())));
    }
    if let Some(to) = sc.writes_to.as_deref().filter(|t| !t.starts_with("/dev/")) {
        return Some((55, store(Key::Writes, base_name(rules, to))));
    }
    if head.starts_with("python") {
        return Some((35, Call::new(Kind::Read, "m:files", Key::Python)));
    }
    if READERS.contains(&head) {
        return Some((
            30,
            Call::new(Kind::Read, "m:files", reading(rules, head, w)),
        ));
    }
    Some((10, Call::new(Kind::Other, "", Key::Shell)))
}

fn reading(rules: &Rules, head: &str, w: &[String]) -> Say {
    match head {
        "grep" | "rg" | "find" => Key::Searches.into(),
        "ls" | "du" | "df" | "stat" => Key::Lists.into(),
        _ => {
            let file = |x: &&String| !x.starts_with('-') && x.contains(['/', '.']);
            match w.iter().skip(1).rev().find(file) {
                Some(f) => Say::new(Key::Reads).with("file", base_name(rules, f)),
                None => Key::ReadsFiles.into(),
            }
        }
    }
}

fn cargo(rules: &Rules, w: &[String]) -> Option<(u8, Call)> {
    let sub = w
        .iter()
        .skip(1)
        .find(|x| !x.starts_with('-') && !x.starts_with('+'))?
        .as_str();
    let after = |flag: &str| w.iter().position(|x| x == flag).and_then(|i| w.get(i + 1));
    let package = after("-p").or_else(|| after("--package"));
    let say = |one: Key, all: Key| match package {
        Some(p) => Say::new(one).with("what", rules.red.line(p, 40)),
        None => all.into(),
    };
    let compiler = |say: Say| Call::new(Kind::Build, "m:compiler", say);
    Some(match sub {
        "build" | "rustc" => (80, compiler(say(Key::Build, Key::BuildAll))),
        "check" => (80, compiler(say(Key::Check, Key::CheckAll))),
        "clippy" => (80, compiler(say(Key::Clippy, Key::ClippyAll))),
        "run" => (80, compiler(Key::RunsProgram.into())),
        "doc" | "rustdoc" => (80, compiler(Key::Docs.into())),
        "test" | "nextest" | "bench" => (
            85,
            Call::new(Kind::Test, "m:tests", say(Key::Test, Key::TestAll)),
        ),
        "fmt" => (40, Call::new(Kind::Write, "m:files", Key::Fmt)),
        _ => (
            40,
            compiler(Say::new(Key::Cargo).with("sub", rules.red.line(sub, 24))),
        ),
    })
}

fn git(rules: &Rules, w: &[String], desk: bool) -> Option<(u8, Call)> {
    let mut i = 1;
    while i < w.len() && w[i].starts_with('-') {
        i += if matches!(w[i].as_str(), "-C" | "-c") {
            2
        } else {
            1
        };
    }
    let sub = w.get(i)?.as_str();
    let rest = &w[i + 1..];
    let wave_branch = |x: &String| x.starts_with("int/") || x.starts_with("lane/");
    let branch = rest
        .iter()
        .find(|x| wave_branch(x))
        .or(rest.iter().find(|x| !x.starts_with('-')));
    let write = |say: Say| (75, Call::new(Kind::Git, "m:git", say));
    let named = |key: Key| {
        Say::new(key).with(
            "what",
            rules.red.line(branch.map(String::as_str).unwrap_or(""), 40),
        )
    };
    Some(match sub {
        "commit" => write(Key::Commits.into()),
        "merge" if desk && rest.iter().any(wave_branch) => {
            (78, Call::new(Kind::Git, "r:main", named(Key::MergesMain)))
        }
        "merge" => write(named(Key::Merges)),
        "push" => write(Key::Pushes.into()),
        "worktree" if rest.first().is_some_and(|x| x == "add") => write(Key::Worktree.into()),
        "rebase" | "cherry-pick" | "revert" | "reset" | "am" | "apply" | "stash" | "tag"
        | "checkout" | "switch" => write(Say::new(Key::Git).with("sub", sub)),
        _ => (40, Call::new(Kind::Read, "m:git", Key::GitLog)),
    })
}
