//! Writing what a click changes. Somebody else may write the same files at the same moment, the desk above all: then the
//! click is applied once more to what they say now.

use super::apply::{Edit, apply};
use super::{Answer, Change, Desk, LINE, Now, Texts, Unwritten};
use crate::settings::{Refusal, Wrong};
use serde::{Deserialize, Serialize};

/// How often a click is applied before it is given up.
const TRIES: usize = 5;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sent {
    change: Change,
}

#[derive(Serialize)]
pub struct Saved {
    #[serde(flatten)]
    now: Answer,
    /// What the owner should hear beside what the page shows.
    said: Vec<String>,
}

pub fn save(desk: &Desk, body: &[u8]) -> Result<Saved, Refusal> {
    save_checked(desk, body).map_err(|refusal| {
        let shown = |all: Vec<Wrong>| {
            let shown = |w: Wrong| Wrong {
                text: desk.red.line(&w.text, LINE),
                ..w
            };
            all.into_iter().map(shown).collect()
        };
        match refusal {
            Refusal::Never(all) => Refusal::Never(shown(all)),
            Refusal::Stale(all) => Refusal::Stale(shown(all)),
            Refusal::Wrong(all) => Refusal::Wrong(shown(all)),
            Refusal::Failed(all) => Refusal::Failed(shown(all)),
        }
    })
}

fn save_checked(desk: &Desk, body: &[u8]) -> Result<Saved, Refusal> {
    let one = |text: String| {
        vec![Wrong {
            key: String::new(),
            text,
        }]
    };
    let sent: Result<Sent, _> = serde_json::from_slice(body);
    for _ in 0..TRIES {
        let now = Now::read(desk.computer);
        if let Some(why) = desk.why_not(&now) {
            return Err(Refusal::Never(one(why.into())));
        }
        let Sent { change } = sent
            .as_ref()
            .map_err(|e| Refusal::Wrong(one(format!("this is no change of the notes: {e}"))))?;
        let then = Texts::committed(desk.computer, &now.texts);
        let edits = apply(desk, &now.texts, &then, change)?;
        if write(desk, &edits.edits).map_err(|e| Refusal::Failed(one(e)))? {
            return Ok(Saved {
                now: desk.answer(),
                said: edits.said.iter().map(|s| desk.red.line(s, LINE)).collect(),
            });
        }
    }
    Err(Refusal::Stale(one(
        "somebody else is writing this file all the time: try again".into(),
    )))
}

/// Writes them all or none; false when one of the files says something else by now.
fn write(desk: &Desk, edits: &[Edit]) -> Result<bool, String> {
    let c = desk.computer;
    for (i, e) in edits.iter().enumerate() {
        let Err(why) = c.write_note(&e.note, &e.old, &e.new) else {
            continue;
        };
        for done in edits[..i].iter().rev() {
            if let Err(back) = c.write_note(&done.note, &done.new, &done.old) {
                return Err(format!(
                    "{}; and what was written to {} before it stays: {}",
                    why_not(&e.note.path(), &why),
                    done.note.path(),
                    why_not(&done.note.path(), &back)
                ));
            }
        }
        return match why {
            Unwritten::Changed => Ok(false),
            Unwritten::Failed(e) => Err(e),
        };
    }
    Ok(true)
}

fn why_not(file: &str, why: &Unwritten) -> String {
    match why {
        Unwritten::Changed => format!("{file} was changed a moment ago"),
        Unwritten::Failed(e) => e.clone(),
    }
}
