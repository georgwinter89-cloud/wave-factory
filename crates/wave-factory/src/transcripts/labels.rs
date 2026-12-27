//! The labels the workflow gives its agents (SPEC.md, section 4.4).

/// The phases of a wave, in order.
pub const PHASES: [&str; 6] = ["scout", "build", "check", "fix", "integrate", "post"];

/// The integrator's id; no lane may take it.
pub const INTEGRATOR: &str = "IN";

/// The checkers every full wave has.
pub const LENSES: [&str; 4] = ["correctness", "safety", "tests", "upkeep"];

/// The only checker of a lane in a lean or a small wave.
pub const ALL: &str = "all";

/// The last check of the whole in a lean wave.
pub const POST: &str = "post";

/// The last checks of the whole in a full wave.
pub const WHOLE: [&str; 2] = ["wiring", "integration"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub role: &'static str,
    /// The lens of a checker or second look.
    pub lens: String,
    /// The lane's or the integrator's id; empty for `branch`, which names a branch instead.
    pub id: String,
    pub branch: String,
    pub post: bool,
    /// The last fixer of a lane, which answers what the second looks found.
    pub last: bool,
    pub retry: bool,
}

const ROLES: [&str; 7] = [
    "scout", "build", "check", "fix", "second", "scope", "branch",
];

/// `check PA safety retry`, `fix PA last`, `fix IN post`, `branch int/001-parser`; nothing for any other text.
pub fn parse(label: &str) -> Option<Label> {
    let mut w: Vec<&str> = label.split_whitespace().collect();
    let retry = w.last() == Some(&"retry");
    if retry {
        w.pop();
    }
    let role = ROLES.into_iter().find(|r| w.first() == Some(r))?;
    let name = *w.get(1)?;
    let mut l = Label {
        role,
        lens: String::new(),
        id: String::new(),
        branch: String::new(),
        post: false,
        last: false,
        retry,
    };
    if role == "branch" {
        l.branch = name.to_string();
        return (w.len() == 2).then_some(l);
    }
    if !is_id(name) {
        return None;
    }
    l.id = name.to_string();
    let looks = matches!(role, "check" | "second");
    let mut rest = &w[2..];
    if rest.first() == Some(&"post") {
        l.post = true;
        rest = &rest[1..];
    }
    match rest {
        [] if !looks => Some(l),
        ["last"] if role == "fix" && !l.post && name != INTEGRATOR => {
            l.last = true;
            Some(l)
        }
        [lens] if looks && is_lens(lens) => {
            l.lens = lens.to_string();
            Some(l)
        }
        _ => None,
    }
}

const RETRY: &str = " retry";

/// The label without its ` retry`: a repeat belongs to the same work.
pub fn base(label: &str) -> &str {
    label.strip_suffix(RETRY).unwrap_or(label)
}

/// The label of the repeat.
pub fn retry(base: &str) -> String {
    format!("{base}{RETRY}")
}

/// The label of a lane's last fixer.
pub fn last_fixer(id: &str) -> String {
    format!("fix {id} last")
}

/// Whether the role changes files. Only an agent that does not is started a second time in the same run.
pub fn is_writer(role: &str) -> bool {
    matches!(role, "build" | "fix")
}

/// 2 to 4 capitals or digits, a capital first.
fn is_id(x: &str) -> bool {
    (2..=4).contains(&x.len())
        && x.starts_with(|c: char| c.is_ascii_uppercase())
        && x.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn is_lens(x: &str) -> bool {
    x.chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_of_the_workflow_is_understood() {
        // label, role, lens, id, branch, post, retry
        let table = [
            ("scout PA", "scout", "", "PA", "", false, false),
            ("build PA", "build", "", "PA", "", false, false),
            ("build IN", "build", "", "IN", "", false, false),
            ("check PA safety", "check", "safety", "PA", "", false, false),
            (
                "check A2B4 my-lens2",
                "check",
                "my-lens2",
                "A2B4",
                "",
                false,
                false,
            ),
            ("fix PA", "fix", "", "PA", "", false, false),
            ("second PA tests", "second", "tests", "PA", "", false, false),
            ("scope IN", "scope", "", "IN", "", false, false),
            (
                "branch int/001-parser",
                "branch",
                "",
                "",
                "int/001-parser",
                false,
                false,
            ),
            (
                "check IN post wiring",
                "check",
                "wiring",
                "IN",
                "",
                true,
                false,
            ),
            ("check IN post post", "check", "post", "IN", "", true, false),
            ("fix IN post", "fix", "", "IN", "", true, false),
            (
                "second IN post integration",
                "second",
                "integration",
                "IN",
                "",
                true,
                false,
            ),
            (
                "check PA safety retry",
                "check",
                "safety",
                "PA",
                "",
                false,
                true,
            ),
            (
                "branch int/001-parser retry",
                "branch",
                "",
                "",
                "int/001-parser",
                false,
                true,
            ),
            ("fix IN post retry", "fix", "", "IN", "", true, true),
        ];
        for (label, role, lens, id, branch, post, retry) in table {
            let l = parse(label).unwrap_or_else(|| panic!("{label} is not understood"));
            assert_eq!(
                (l.role, &*l.lens, &*l.id, &*l.branch, l.post, l.retry),
                (role, lens, id, branch, post, retry),
                "{label}"
            );
            assert!(!l.last, "{label}");
        }
    }

    /// Nobody may take it for the first fixer, nor a lens of that name for it.
    #[test]
    fn the_last_fixer_of_a_lane_is_one_of_its_own() {
        let l = parse("fix PA last").unwrap();
        assert_eq!(
            (l.role, &*l.id, &*l.lens, l.last, l.post, l.retry),
            ("fix", "PA", "", true, false, false)
        );
        assert!(is_writer(l.role));
        let again = parse("fix PA last retry").unwrap();
        assert!(again.last && again.retry);
        let lens = parse("check PA last").unwrap();
        assert_eq!((&*lens.lens, lens.last), ("last", false));
    }

    #[test]
    fn any_other_label_is_none() {
        for label in [
            "",
            "build",
            "build pa",
            "build P",
            "build ABCDE",
            "build 2A",
            "check PA",
            "check PA Safety",
            "scout PA fast",
            "look PA",
            "review the parser",
            "branch",
            "branch a b",
            "retry",
            "check IN post",
            "fix IN last",
            "fix IN post last",
            "fix PA last last",
            "fix PA first",
            "build PA last",
            "scout PA last",
        ] {
            assert_eq!(parse(label), None, "{label}");
        }
    }

    #[test]
    fn a_repeat_belongs_to_the_same_work() {
        assert_eq!(base("check PA safety retry"), "check PA safety");
        assert_eq!(base("check PA safety"), "check PA safety");
    }
}
