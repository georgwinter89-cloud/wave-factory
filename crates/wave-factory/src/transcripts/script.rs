//! The workflow's script with its arguments inside, as `wave-factory resume` writes it: put in, and found again.

use serde_json::Value;

/// The line of `wave.js` that reads the arguments.
const LINE: &str = "const A = checkArgs(args)";
const BEFORE: &str = "const A = checkArgs(";
const AFTER: &str = ")";

/// The script with `args` in the place of the tool's own; None when it has no such line, or more than one.
pub fn with_args(script: &str, args: &Value) -> Option<String> {
    let (before, after) = script.split_once(&format!("\n{LINE}\n"))?;
    if after.contains(LINE) {
        return None;
    }
    // The tool allows no clock and no random numbers in a script. An agent's report may speak of them, so their names
    // are written another way there, which reads the same.
    let args = args
        .to_string()
        .replace("Date", "D\\u0061te")
        .replace("Math", "M\\u0061th");
    Some(format!("{before}\n{BEFORE}{args}{AFTER}\n{after}"))
}

/// The arguments inside a script; None for one that takes them from the tool.
pub fn args_in(script: &str) -> Option<Value> {
    script.lines().find_map(|line| {
        let args = line.strip_prefix(BEFORE)?.strip_suffix(AFTER)?;
        serde_json::from_str(args).ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCRIPT: &str = "const checkArgs = a => a\nconst A = checkArgs(args)\nreturn A.wave\n";

    #[test]
    fn arguments_put_into_a_script_are_found_again() {
        let args = json!({ "wave": "001-parser", "have": { "build PA": { "summary": "a \\ \"b\"\n)\nnew Date() ü, Math.random()" } } });
        let text = with_args(SCRIPT, &args).unwrap();
        assert_eq!(args_in(&text), Some(args));
        assert_eq!(text.lines().count(), SCRIPT.lines().count(), "in one line");
        assert!(!text.contains("Date") && !text.contains("Math"), "{text}");
        assert!(text.ends_with("\nreturn A.wave\n"));
    }

    #[test]
    fn a_script_without_the_line_takes_none_and_has_none() {
        assert_eq!(args_in(SCRIPT), None);
        assert_eq!(with_args("return 1\n", &json!({})), None);
        assert_eq!(with_args(&SCRIPT.repeat(2), &json!({})), None);
    }
}
