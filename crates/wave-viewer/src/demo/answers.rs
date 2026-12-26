//! What the invented agents answer, in the forms the workflow asks them for.

use serde_json::{Value, json};

/// A builder's or a fixer's answer; `more` adds to it or replaces a part.
pub fn work(
    summary: &str,
    files: &[&str],
    test: &str,
    count: &str,
    head: &str,
    more: Value,
) -> Value {
    let mut v = json!({
        "summary": summary, "files": files,
        "tests": [
            { "run": test, "result": "ok" },
            { "run": "wave-factory precheck", "result": "GREEN" },
        ],
        "test_count": count, "warnings": 0, "reds": [], "for_owner": [], "for_lanes": [], "shared_files": [],
        "later": [], "head": head, "done": true,
    });
    if let (Some(v), Value::Object(more)) = (v.as_object_mut(), more) {
        v.extend(more);
    }
    v
}

/// What the scout of a lane says to its builder.
pub fn map(id: &str) -> &'static str {
    match id {
        "PA" => {
            "# Where nested lists begin\n\n- `crates/inkwell-core/src/lists.rs:42` `parse_items` drops the indent: every item \
             gets level 0.\n- `crates/inkwell-core/src/tree.rs:18` `ListItem` has no children yet; `inkwell-html` reads it.\n\n\
             ## Take care\n\nA blank line ends a list only at the outermost level. `tests/lists.rs` has no such case."
        }
        "HT" => {
            "# Where the page is written\n\n- `crates/inkwell-html/src/render.rs:77` `list` writes one `<ul>` and never opens a \
             second one.\n- The indent is written in three places.\n\n## What lane PA brings\n\n`ListItem::children`, empty for \
             an item without a list of its own."
        }
        "CL" => {
            "# Where a watch mode fits\n\n- `crates/inkwell/src/main.rs:31` builds once and ends.\n- Nothing watches files yet. \
             The standard library is enough: ask for the times every 200 ms.\n\n## Take care\n\nAn editor writes a file twice \
             when it saves: wait until 50 ms pass without a change."
        }
        _ => {
            "# Where the lanes meet\n\n- `ListItem::children`: PA makes it, HT reads it.\n- `crates/inkwell/Cargo.toml` is changed \
             by CL, and HT asks for a line in it."
        }
    }
}

pub struct Finding {
    pub lens: &'static str,
    pub severity: &'static str,
    pub file: &'static str,
    pub problem: &'static str,
    pub fix: &'static str,
    /// The fixer's verdict and its reason.
    pub verdict: (&'static str, &'static str),
}

impl Finding {
    pub fn json(&self) -> Value {
        json!({ "severity": self.severity, "file": self.file, "problem": self.problem, "fix": self.fix })
    }
}

pub fn verdicts(all: &[Finding]) -> Value {
    let one = |(i, f): (usize, &Finding)| json!({ "n": i + 1, "verdict": f.verdict.0, "reason": f.verdict.1 });
    all.iter().enumerate().map(one).collect()
}

pub const PA_FINDINGS: &[Finding] = &[
    Finding {
        lens: "correctness",
        severity: "high",
        file: "crates/inkwell-core/src/lists.rs:58",
        problem: "An empty item loses its marker when a nested list follows it: `-` and then `  - a` becomes one item.",
        fix: "Keep the item open until a line with less indent comes.",
        verdict: ("fixed", ""),
    },
    Finding {
        lens: "tests",
        severity: "low",
        file: "crates/inkwell-core/tests/nested.rs",
        problem: "No test has a numbered list inside one with dashes.",
        fix: "Add one.",
        verdict: (
            "later",
            "Numbered lists have no levels at all yet; that is an item of its own.",
        ),
    },
];

pub const HT_FINDINGS: &[Finding] = &[
    Finding {
        lens: "safety",
        severity: "medium",
        file: "crates/inkwell-html/src/render.rs:91",
        problem: "`list` calls itself for each level: a text with 100 000 levels ends the program.",
        fix: "Stop at a fixed depth.",
        verdict: (
            "rejected",
            "The parser of lane PA already stops at 32 levels, and `tests/nested.rs` proves it.",
        ),
    },
    Finding {
        lens: "upkeep",
        severity: "low",
        file: "crates/inkwell-html/src/render.rs:80",
        problem: "The indent of two spaces is written in three places.",
        fix: "Give it one name.",
        verdict: ("fixed", ""),
    },
];

pub const HT_FOUND_AGAIN: &[Finding] = &[Finding {
    lens: "upkeep",
    severity: "low",
    file: "crates/inkwell-html/src/render.rs:80",
    problem: "`list` still writes the two spaces itself, before `<li>` and before `</li>`.",
    fix: "Write both one level further in, then `line` adds them.",
    verdict: ("fixed", ""),
}];
