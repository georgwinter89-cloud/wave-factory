//! The plugin's hook with the real program: the commands of plugin/hooks/hooks.json, run as Claude Code runs them. The plugin's
//! own tests have only stand-ins for the program, and `deliver` has no script in front of it.

use super::deliver::Session;
use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// What the hook prints for this call of a tool.
#[track_caller]
fn hook(s: &Session, call: &Value) -> Value {
    let plugin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugin");
    let text = std::fs::read_to_string(plugin.join("hooks/hooks.json")).unwrap();
    let all: Value = serde_json::from_str(&text).unwrap();
    let event = call["hook_event_name"].as_str().unwrap();
    let command = &all["hooks"][event][0]["hooks"][0]["command"];
    let mut sh = Command::new("sh");
    sh.args(["-c", command.as_str().unwrap()]);
    s.w.prepare(&mut sh);
    sh.current_dir(&s.w.root)
        .env("CLAUDE_PLUGIN_ROOT", &plugin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = sh.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(call.to_string().as_bytes()).unwrap();
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "{event}: {}", out.status);
    serde_json::from_slice(&out.stdout)
        .unwrap_or_else(|e| panic!("{event}: {e}: {}", String::from_utf8_lossy(&out.stdout)))
}

#[test]
fn a_message_reaches_an_agent_through_the_hook_of_the_plugin() {
    let s = Session::new();
    let bin = s.w.dir.path().join("bin/wave-factory");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_wave-factory"), bin).unwrap();
    s.agent("a1", "build PA");
    for (event, text) in [
        ("PostToolUse", "first \"%s\" \\n"),
        ("PostToolUseFailure", "second"),
    ] {
        s.say("build PB", &["tell", "--to", "PA", text]);
        let said = hook(&s, &s.call("a1", event, "Bash"));
        let said = &said["hookSpecificOutput"];
        assert_eq!(said["hookEventName"], event);
        let news = said["additionalContext"].as_str().unwrap();
        assert!(news.contains(&format!("> {text}")), "{news}");
    }
    s.say("build PB", &["ask", "--to", "PA", "third"]);
    let said = hook(&s, &s.call("a1", "PreToolUse", "StructuredOutput"));
    let said = &said["hookSpecificOutput"];
    assert_eq!(said["permissionDecision"], "deny");
    let why = said["permissionDecisionReason"].as_str().unwrap();
    assert!(why.contains("> third"), "{why}");
}
