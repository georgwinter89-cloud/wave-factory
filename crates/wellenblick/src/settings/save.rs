//! Saving what the owner changed on the page. Everything is checked before anything is written, and when a later step
//! fails all the same, the earlier ones are taken back.

use super::config::{KEYS, Setting, shown};
use super::edit::edit;
use super::{Answer, Desk, Seen};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;
use wave_factory::machine::Change;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    seen: SentSeen,
    #[serde(default)]
    machine: Map<String, Value>,
    #[serde(default)]
    project: Map<String, Value>,
    #[serde(default)]
    protect: Vec<String>,
    #[serde(default)]
    unprotect: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SentSeen {
    machine: String,
    project: String,
}

#[derive(Serialize, Debug, PartialEq, Eq)]
pub struct Wrong {
    pub key: String,
    pub text: String,
}

#[derive(Debug)]
pub enum Refusal {
    /// Nothing can be changed here at all.
    Never(Vec<Wrong>),
    /// Somebody changed a file since the page read it.
    Stale,
    /// These values cannot be; nothing was written.
    Wrong(Vec<Wrong>),
    /// Writing failed; what had been written before is taken back.
    Failed(Vec<Wrong>),
}

#[derive(Serialize)]
pub struct Saved {
    #[serde(flatten)]
    now: Answer,
    /// The keys and folders that changed.
    done: Vec<String>,
    /// What the owner should hear about it, in the words of `wave-factory`.
    said: Vec<String>,
    /// wave-factory.toml has a change that nobody has committed: that is the desk's work.
    uncommitted: bool,
}

/// All of a request, checked.
struct Work {
    machine: Change,
    machine_keys: Vec<String>,
    /// The project's file before and after, and the keys that changed.
    config: Option<(String, String)>,
    config_keys: Vec<String>,
    protect: Vec<(String, PathBuf)>,
    unprotect: Vec<(String, PathBuf)>,
}

pub fn save(desk: &Desk, body: &[u8]) -> Result<Saved, Refusal> {
    let wrong = |key: &str, text: String| Wrong {
        key: key.into(),
        text: desk.red.line(&text, 300),
    };
    if let Some(why) = desk.why_not() {
        return Err(Refusal::Never(vec![wrong("", why.into())]));
    }
    let sent: Sent = serde_json::from_slice(body).map_err(|e| {
        Refusal::Wrong(vec![wrong(
            "",
            format!("this is no change of the settings: {e}"),
        )])
    })?;
    let seen = Seen {
        machine: sent.seen.machine.clone(),
        project: sent.seen.project.clone(),
    };
    if seen != desk.seen() {
        return Err(Refusal::Stale);
    }
    let mut errors = Vec::new();
    let work = check(desk, &sent, &mut |key, text| errors.push(wrong(key, text)));
    if !errors.is_empty() {
        return Err(Refusal::Wrong(errors));
    }
    let said =
        write(desk, &work).map_err(|(key, text)| Refusal::Failed(vec![wrong(&key, text)]))?;
    let folders = work.protect.iter().chain(&work.unprotect);
    let folders: Vec<String> = folders.map(|(shown, _)| shown.clone()).collect();
    Ok(Saved {
        now: desk.answer(),
        uncommitted: !work.config_keys.is_empty(),
        done: [work.machine_keys, work.config_keys, folders].concat(),
        said: said.iter().map(|s| desk.red.line(s, 300)).collect(),
    })
}

fn check(desk: &Desk, sent: &Sent, wrong: &mut dyn FnMut(&str, String)) -> Work {
    let mut work = Work {
        machine: Change::default(),
        machine_keys: sent.machine.keys().cloned().collect(),
        config: None,
        config_keys: sent.project.keys().cloned().collect(),
        protect: Vec::new(),
        unprotect: Vec::new(),
    };
    machine(desk, sent, &mut work, wrong);
    project(desk, sent, &mut work, wrong);
    folders(desk, sent, &mut work, wrong);
    work
}

fn machine(desk: &Desk, sent: &Sent, work: &mut Work, wrong: &mut dyn FnMut(&str, String)) {
    let mut is_good = true;
    for (key, v) in &sent.machine {
        let n = v.as_u64().ok_or("want a whole number that is not negative");
        let set = n.and_then(|n| {
            match key.as_str() {
                "memory_gb" => work.machine.memory_gb = Some(n),
                "reserve_gb" => work.machine.reserve_gb = Some(n),
                "slots" => work.machine.slots = Some(usize::try_from(n).map_err(|_| "too many")?),
                _ => return Err("this page cannot change that"),
            }
            Ok(())
        });
        if let Err(why) = set {
            is_good = false;
            wrong(key, why.into());
        }
    }
    if is_good
        && !sent.machine.is_empty()
        && let Err(e) = desk.computer.check(&work.machine)
    {
        // The values depend on each other: the message begins with the one it is about, if that was sent.
        let named = sent.machine.keys().find(|k| e.contains(&format!("{k} =")));
        let key = named.or(sent.machine.keys().next()).cloned();
        wrong(&key.unwrap_or_default(), e);
    }
}

fn project(desk: &Desk, sent: &Sent, work: &mut Work, wrong: &mut dyn FnMut(&str, String)) {
    if sent.project.is_empty() {
        return;
    }
    let before = desk.computer.config_text().unwrap_or_default();
    let (_, locked) = shown(desk.red, Some(&before));
    let mut text = before.clone();
    // In the page's order, whatever the order of the request.
    let known = KEYS.iter().filter_map(|k| sent.project.get_key_value(*k));
    let others = sent
        .project
        .iter()
        .filter(|(k, _)| !KEYS.contains(&k.as_str()));
    for (key, v) in known.chain(others) {
        let new = Setting::sent(key, v).and_then(|new| {
            if locked.contains(&key.as_str()) {
                return Err("this can only be changed in wave-factory.toml itself".into());
            }
            if !new.is_plain(desk.red) {
                return Err(
                    "this looks like something to hide, and wave-factory.toml is committed".into(),
                );
            }
            edit(&text, key, &new)
        });
        match new {
            Ok(edited) => text = edited,
            Err(why) => wrong(key, why),
        }
    }
    work.config = Some((before, text));
}

fn folders(desk: &Desk, sent: &Sent, work: &mut Work, wrong: &mut dyn FnMut(&str, String)) {
    if sent.protect.is_empty() && sent.unprotect.is_empty() {
        return;
    }
    let listed = match desk.computer.projects() {
        Ok(listed) => listed,
        Err(e) => return wrong("", e),
    };
    for path in &sent.protect {
        let known = |p: &PathBuf| listed.iter().any(|l| l.protected && l.path == *p);
        match desk.meant(&listed, path) {
            _ if sent.unprotect.contains(path) => {
                wrong(path, "both with and without protection".into());
            }
            None => wrong(path, "want a folder from / or ~/ on".into()),
            Some(p) if known(&p) => wrong(path, "this project is protected already".into()),
            Some(p) => match desk.computer.may_protect(&p) {
                Ok(()) => work.protect.push((path.clone(), p)),
                Err(e) => wrong(path, e),
            },
        }
    }
    for path in &sent.unprotect {
        let is_it =
            |l: &&wave_factory::machine::Listed| l.protected && desk.shown(&l.path) == *path;
        match listed.iter().find(is_it) {
            Some(l) => work.unprotect.push((path.clone(), l.path.clone())),
            None => wrong(path, "this project is not protected".into()),
        }
    }
}

/// Writes it all, or says at which key it failed.
fn write(desk: &Desk, work: &Work) -> Result<Vec<String>, (String, String)> {
    let c = desk.computer;
    let mut said = Vec::new();
    // What takes back each step that was done.
    let mut undo: Vec<Box<dyn Fn() -> Result<(), String> + '_>> = Vec::new();
    let done = (|| {
        for (shown, folder) in &work.protect {
            said.extend(c.protect(folder).map_err(|e| (shown.clone(), e))?);
            undo.push(Box::new(|| c.unprotect(folder).map(|_| ())));
        }
        for (shown, folder) in &work.unprotect {
            said.extend(c.unprotect(folder).map_err(|e| (shown.clone(), e))?);
            undo.push(Box::new(|| c.protect(folder).map(|_| ())));
        }
        if let Some((before, after)) = &work.config {
            let key = work.config_keys.first().cloned().unwrap_or_default();
            c.write_config(before, after).map_err(|e| (key, e))?;
            undo.push(Box::new(|| c.write_config(after, before)));
        }
        if !work.machine_keys.is_empty() {
            match c.set(&work.machine) {
                Ok(more) => said.extend(more),
                // The file can be written although the builds that run keep the old limit.
                Err(e) if holds(desk, &work.machine) => said.push(e),
                Err(e) => return Err((work.machine_keys[0].clone(), e)),
            }
        }
        Ok(())
    })();
    let Err((key, mut why)) = done else {
        return Ok(said);
    };
    for back in undo.iter().rev() {
        if let Err(e) = back() {
            why = format!("{why}; and what was saved before it stays: {e}");
        }
    }
    Err((key, why))
}

/// Whether machine.toml has these values now.
fn holds(desk: &Desk, change: &Change) -> bool {
    desk.computer.settings().is_ok_and(|s| {
        change.memory_gb.is_none_or(|n| n == s.memory_gb)
            && change.slots.is_none_or(|n| n == s.slots)
            && change.reserve_gb.is_none_or(|n| Some(n) == s.reserve_gb)
    })
}
