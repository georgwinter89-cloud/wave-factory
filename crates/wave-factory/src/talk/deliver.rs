//! `talk deliver`: the plugin's hook calls it after every tool call of every session on this computer, and before an agent
//! hands in its report. Nearly always there is nothing to do, and that has to be known at once.
//!
//! **No error is said here**, against the rule that none is dropped: a hook that fails or says something would hold up or
//! confuse an agent that has nothing to do with it. What could not be delivered now comes with the next tool call.

use super::agent::Agent;
use super::run;
use crate::fail::{OrBroken, Res};
use crate::out;
use crate::transcripts::{discover, labels};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufReader, Read, copy, sink, stdin};
use std::path::PathBuf;

/// Of the hook's input so much is looked at. What a tool answered stands in it, and can be a picture.
const MOST_BYTES: u64 = 256 << 20;

/// The tool with which an agent of a workflow hands in its report.
const HAND_IN: &str = "StructuredOutput";

/// What is wanted of the hook's input.
#[derive(Deserialize)]
struct Call {
    hook_event_name: String,
    /// Missing for a session's own calls.
    agent_id: Option<String>,
    transcript_path: PathBuf,
    #[serde(default)]
    tool_name: String,
}

pub fn deliver() -> u8 {
    if let Ok(Some(answer)) = answer() {
        out::plain(answer.to_string());
    }
    0
}

fn answer() -> Res<Option<Value>> {
    let mut input = stdin().lock().take(MOST_BYTES);
    // Read as it comes, so that what nobody wants is never held.
    let call = serde_json::from_reader::<_, Call>(BufReader::new(&mut input));
    // Whoever writes it shall not meet a closed pipe.
    copy(&mut input, &mut sink()).or_broken(|| "cannot read the input".into())?;
    let call = call.or_broken(|| "the input is no hook's".into())?;
    let is_hand_in = match call.hook_event_name.as_str() {
        "PostToolUse" | "PostToolUseFailure" => false,
        "PreToolUse" if call.tool_name == HAND_IN => true,
        _ => return Ok(None),
    };
    let Some(id) = call.agent_id else {
        return Ok(None);
    };
    let Some(started) = discover::started(&call.transcript_path, &id) else {
        return Ok(None);
    };
    let label = labels::parse(&started.label).filter(|label| labels::is_writer(label.role));
    let Some(label) = label else {
        return Ok(None);
    };
    let Some(exchange) = run::exchange(&call.transcript_path, &started.run)? else {
        return Ok(None);
    };
    let agent = Agent {
        id: &id,
        label: labels::base(&started.label),
        lane: &label.id,
        since: u64::try_from(started.at).unwrap_or(0),
    };
    let event = call.hook_event_name;
    Ok(if is_hand_in {
        agent.held_back(&exchange)?.map(|why| {
            json!({ "hookSpecificOutput": {
                "hookEventName": event,
                "permissionDecision": "deny",
                "permissionDecisionReason": why,
            }})
        })
    } else {
        agent.news(&exchange)?.map(|news| {
            json!({ "hookSpecificOutput": { "hookEventName": event, "additionalContext": news } })
        })
    })
}
