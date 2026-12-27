//! `wave-factory machine`: how the computer is shared right now, one line each, and what `init` proposes.

use super::claude;
use super::memory::shown;
use super::owner::Owner;
use super::projects::projects;
use super::runtime;
use super::settings::Settings;
use super::slice::{ONLY_QUEUE, Share};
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
    if cfg!(target_os = "macos") {
        let ignored = match settings.memory_gb {
            0 => String::new(),
            gb => format!(" (memory_gb = {gb} has no effect here)"),
        };
        out::plain(format!("limit: none, {ONLY_QUEUE}{ignored}"));
    } else {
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
    }
    let ended = match killed {
        Some(n) if n > 0 => format!(
            ", {} ended for lack of memory",
            out::count(n as usize, "program")
        ),
        _ => String::new(),
    };
    if cfg!(target_os = "linux") {
        out::plain(format!(
            "used: {}{ended}",
            used.map_or("nothing".into(), shown)
        ));
        used_by(&shares).into_iter().for_each(out::plain);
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

/// One line for each project; where two have the same name, with the folder.
fn used_by(shares: &[Share]) -> Vec<String> {
    let line = |share: &Share| {
        let is_one = shares.iter().filter(|s| s.name == share.name).count() == 1;
        let place = match &share.root {
            _ if is_one => String::new(),
            Some(root) => format!(", {}", root.display()),
            None => format!(", in a folder that is not known ({})", share.id),
        };
        format!("used by {}{place}: {}", share.name, shown(share.bytes))
    };
    shares.iter().map(line).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::GB;

    #[test]
    fn two_projects_of_one_name_are_told_apart_by_their_folder() {
        let share = |id: &str, name: &str, root: Option<&str>| Share {
            id: id.into(),
            name: name.into(),
            root: root.map(Into::into),
            bytes: 2 * GB,
        };
        let shares = [
            share("parser-1", "parser", Some("/home/alice/parser")),
            share("parser-2", "parser", None),
            share("notes-3", "notes", Some("/home/alice/notes")),
        ];
        assert_eq!(
            used_by(&shares),
            [
                "used by parser, /home/alice/parser: 2.0 GB",
                "used by parser, in a folder that is not known (parser-2): 2.0 GB",
                "used by notes: 2.0 GB",
            ]
        );
    }
}
