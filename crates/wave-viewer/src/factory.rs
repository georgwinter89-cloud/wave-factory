//! Calls of the program `wave-factory`, by its subcommands (SPEC.md, section 3.3).

use crate::bash::simple_of;
use crate::classify::Call;
use crate::model::Kind;
use crate::rules::Rules;
use crate::say::{Key, Say};
use crate::shell::pick;

/// How telling the call is, and the call. `w` starts with the program's name.
pub fn call(rules: &Rules, w: &[String], desk: bool) -> (u8, Call) {
    let arg = |i: usize| w.get(i).map(String::as_str).unwrap_or("");
    let short = |s: &str| rules.red.line(s, 40);
    let say = |key: Key, name: &'static str, value: &str| Say::new(key).with(name, short(value));
    match (arg(1), arg(2)) {
        ("device", "hold") => (100, hold(rules, w, desk)),
        ("device", _) => (30, Call::new(Kind::Read, "", Key::DeviceStatus)),
        ("gate", "all") => {
            let mut c = Call::new(Kind::Test, "g:A", Key::GateAll);
            c.also.push((c.kind, "g:B".into()));
            (95, c)
        }
        ("gate", part) => {
            let place = if part == "b" { "g:B" } else { "g:A" };
            (
                95,
                Call::new(
                    Kind::Test,
                    place,
                    say(Key::Gate, "part", &part.to_uppercase()),
                ),
            )
        }
        ("merge", wave) => {
            let mut c = Call::new(Kind::Git, "r:main", say(Key::MergesMain, "what", wave));
            c.also.push((c.kind, "r:yes".into()));
            (95, c)
        }
        ("release", "publish") => (
            95,
            Call::new(
                Kind::Git,
                "r:publish",
                say(Key::ReleasePublish, "version", arg(3)),
            ),
        ),
        ("release", _) => (
            95,
            Call::new(Kind::Git, "r:dry", say(Key::ReleaseDry, "version", arg(3))),
        ),
        ("precheck", _) => (85, Call::new(Kind::Precheck, "m:precheck", Key::Precheck)),
        ("worktree", "add" | "remove") => (75, Call::new(Kind::Git, "m:git", Key::Worktree)),
        ("worktree", _) => (40, Call::new(Kind::Read, "m:git", Key::GitLog)),
        ("plan", _) => (80, Call::new(Kind::Msg, "x:next", Key::Plan)),
        ("reds", "rerun") => (85, Call::new(Kind::Test, "g:reds", Key::RedsRerun)),
        ("reds", _) => (40, Call::new(Kind::Read, "b:reds", Key::RedsList)),
        ("await", _) => (50, Call::new(Kind::Wait, "", Key::Waits)),
        (sub, _) => (
            30,
            Call::new(Kind::Other, "", say(Key::Factory, "sub", sub)),
        ),
    }
}

/// `device hold <name> --who W --minutes M -- <command>`: the device, and the machine its command uses.
fn hold(rules: &Rules, w: &[String], desk: bool) -> Call {
    let split = w.iter().position(|x| x == "--").unwrap_or(w.len());
    let mut name = "";
    let mut i = 3;
    while i < split {
        if w[i].starts_with("--") {
            i += if w[i].contains('=') { 1 } else { 2 };
        } else {
            name = &w[i];
            break;
        }
    }
    let name = rules.red.line(name, 40);
    let mut c = Call::new(
        Kind::Device,
        &format!("m:dev-{name}"),
        Say::new(Key::Device).with("name", name.as_str()),
    );
    let inner = simple_of(w.get(split + 1..).unwrap_or(&[]).to_vec());
    let work = inner
        .iter()
        .filter_map(|s| pick(rules, s, desk))
        .max_by_key(|p| p.prio);
    if let Some(p) = work.filter(|p| matches!(p.call.kind, Kind::Build | Kind::Test)) {
        c.also.push((c.kind, p.call.target));
    }
    c
}
