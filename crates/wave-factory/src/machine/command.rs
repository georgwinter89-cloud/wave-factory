//! `wave-factory machine`: how the computer is shared right now, one line each, and what `init` proposes.

use super::claude;
use super::memory::shown;
use super::owner::Owner;
use super::projects::projects;
use super::runtime;
use super::settings::Settings;
use super::state::{State, Work, state};
use crate::clock;
use crate::fail::Res;
use crate::out;
use crate::shell::quote;

pub fn print() -> Res<u8> {
    runtime::say_left();
    // A broken file is an error here, and not silently the defaults.
    let settings = Settings::load()?;
    let State {
        limit,
        used,
        shares,
        killed,
        total,
        available,
        slots,
        holding,
        waiting,
    } = state();
    let unknown = || "unknown".to_string();
    out::plain(match (limit, settings.limit()) {
        (Some(limit), _) => format!(
            "limit: {} for all protected projects together",
            shown(limit)
        ),
        (None, Some(limit)) => format!(
            "limit: {} for all protected projects together, from their next command on; none has run one since the login",
            shown(limit)
        ),
        (None, None) => "limit: unknown".into(),
    });
    let ended = match killed {
        Some(n) if n > 0 => format!(
            ", {} ended for lack of memory",
            out::count(n as usize, "program")
        ),
        _ => String::new(),
    };
    out::plain(format!(
        "used: {}{ended}",
        used.map_or("nothing".into(), shown)
    ));
    for share in shares {
        out::plain(format!("used by {}: {}", share.name, shown(share.bytes)));
    }
    out::plain(format!(
        "computer: {} free of {}; below {} free nothing new starts beside what runs",
        available.map_or_else(unknown, shown),
        total.map_or_else(unknown, shown),
        shown(settings.reserve())
    ));
    out::plain(match slots {
        Some(n) => format!(
            "slots: {n}, {} held, {} waiting",
            holding.len(),
            waiting.len()
        ),
        None => "slots: none, XDG_RUNTIME_DIR names no folder".into(),
    });
    holding
        .iter()
        .for_each(|work| out::plain(format!("holds: {}", said(work))));
    waiting
        .iter()
        .for_each(|work| out::plain(format!("waits: {}", said(work))));
    for project in projects()? {
        let protected = if project.protected {
            "protected"
        } else {
            "not protected"
        };
        let outside = if project.building_outside {
            ", builds outside the limit right now"
        } else {
            ""
        };
        let path = project.path.display();
        out::plain(format!(
            "project: {}, {protected}{outside}, {path}",
            project.name
        ));
    }
    Ok(0)
}

/// One holder of a slot, or one that waits.
pub fn said(work: &Work) -> String {
    let project = work.project.as_ref().map_or("no project", |p| &p.name);
    let agent = work.agent.as_ref().map(|agent| format!(", {agent}"));
    format!(
        "{project}{}: {} (pid {}, since {})",
        agent.unwrap_or_default(),
        work.what,
        work.pid,
        clock::local_time(work.since)
    )
}

/// What `init` says: the one line for Claude Code's settings, and the command that writes it after the owner's yes.
pub fn propose(root: &std::path::Path) -> Res<()> {
    let owner = Owner::named(root)?;
    let protects = Settings::load()?.protects(root);
    if protects && claude::entry(root)? == claude::Entry::Ours {
        return Ok(());
    }
    let value = claude::value(&owner)?;
    claude::write_script(&owner)?;
    let entry = format!(
        "{}: {}",
        serde_json::Value::from(claude::KEY),
        serde_json::Value::from(value)
    );
    out::say(format!(
        "to protect this computer's memory, after the owner's yes: `wave-factory machine protect {}`. All commands of all \
         protected projects then share one memory limit, so that a build is ended and not Claude Code with its sessions. \
         Their compilers and tests wait for a free slot instead of all running at once. It puts the project on the list of \
         protected ones and one line into `env` of {}, and holds from the next start of the session on:\n{entry}",
        quote(&root.display().to_string()),
        claude::SETTINGS
    ));
    Ok(())
}
