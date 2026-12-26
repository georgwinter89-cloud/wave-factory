//! Whether the entries of the Markdown files in `factory/` have the form that docs/formats.md describes. A program can then
//! show them one by one. `plan` refuses to start a wave beside an entry of another form, and the gate is red when the wave
//! changed such a file. For `doctor` it is a hint.

use crate::clock::is_date;
use crate::fail::Res;
use crate::files;
use crate::git;
use crate::notes::lines::{Line, outline, scan, wrong as wrong_at};
use crate::notes::{self, Wrong};
use crate::out;
use crate::project::Project;
use crate::reds;
use std::path::Path;

type Check = fn(&str) -> Vec<Wrong>;

/// The files, but for the known reds: `reds check` knows their form.
const FILES: [(&str, Check); 6] = [
    (BUILD_RULES, |text| notes::rules(text).wrong),
    ("factory/CONTRACTS.md", contracts),
    ("factory/DECISIONS.md", decisions),
    (OPEN, |text| notes::open(text).wrong),
    (SPEC, |text| notes::spec(text).wrong),
    (UPKEEP, |text| notes::rules(text).wrong),
];
/// What holds for every change of code.
pub const BUILD_RULES: &str = "factory/BUILD-RULES.md";
/// How the finished program shall be. Not the project's own SPEC.md, which may lie at its root.
pub const SPEC: &str = "factory/SPEC.md";
/// What a checker looks for to keep the code simple.
pub const UPKEEP: &str = "factory/UPKEEP.md";
/// What is still to do, and what waits for the owner.
pub const OPEN: &str = "factory/OPEN.md";
const KNOWN_REDS: &str = "factory/KNOWN-REDS.md";

const CONTRACT: &str = "| Interface | Where | Owner (area) | Used by | The test that holds it |";

/// What does not have its form in that worktree, as `<file>:<line>: <what>`. A file that is not there has no wrong entry;
/// None when there is none of them.
pub fn wrong(folder: &Path) -> Option<Vec<String>> {
    let found = wrong_by_file(folder)?;
    Some(found.into_iter().map(|(_, hint)| hint).collect())
}

/// The same, each with the file it is about: an error in reading one does not begin with its name.
fn wrong_by_file(folder: &Path) -> Option<Vec<(&'static str, String)>> {
    let mut found = Vec::new();
    let mut is_any = false;
    for (name, check) in FILES {
        match files::text(&folder.join(name)) {
            Ok(None) => continue,
            Ok(Some(text)) => {
                let hints = check(&text).into_iter();
                found.extend(hints.map(|w| (name, format!("{name}:{}: {}", w.line, w.what))));
            }
            Err(e) => found.push((name, e.to_string())),
        }
        is_any = true;
    }
    if folder.join(KNOWN_REDS).exists() {
        is_any = true;
        let reds = reds::check_file(folder).into_iter();
        found.extend(reds.map(|hint| (KNOWN_REDS, hint)));
    }
    is_any.then_some(found)
}

/// Entries that are named; an old project may have hundreds.
const SHOWN: usize = 10;

/// The first of those entries, and a line about the rest.
pub fn some(wrong: Vec<String>) -> Vec<String> {
    let more = wrong.len().saturating_sub(SHOWN);
    let more = (more > 0).then(|| format!("{more} more entries in factory/ have another form"));
    wrong.into_iter().take(SHOWN).chain(more).collect()
}

/// The command `notes`: every entry in this worktree that has another form.
pub fn command(p: &Project) -> Res<u8> {
    let wrong = wrong(&p.here).unwrap_or_default();
    for line in &wrong {
        out::plain(format!("  {line}"));
    }
    let text = match wrong.len() {
        0 => "the entries in factory/ have their form".to_string(),
        n => format!("{} in factory/ of another form", out::count(n, "line")),
    };
    Ok(out::verdict(wrong.is_empty(), text))
}

/// What is wrong in the files that this branch changed since it left main, and how much in the others. Those stood so
/// before the wave, whose agents may not touch most of them: they do not make its gate red.
pub fn of_branch(p: &Project) -> Res<(Vec<String>, usize)> {
    let main = &p.config.project.main;
    let start = match git::commit(&p.here, main)? {
        Some(main) => git::answer(&p.here, &["merge-base", &main, "HEAD"])?,
        None => None,
    };
    let changed = match start {
        Some(start) => Some(git::paths(
            &p.here,
            &["diff", "--name-only", "-z", &start, "HEAD", "--", "factory"],
        )?),
        None => None,
    };
    // Without a common commit everything is this branch's.
    let is_own = |file: &str| {
        let mut all = changed.iter().flatten();
        changed.is_none() || all.any(|path| path == Path::new(file))
    };
    let found = wrong_by_file(&p.here).unwrap_or_default().into_iter();
    // The step before looks at the known reds, in every worktree.
    let found = found.filter(|(file, _)| *file != KNOWN_REDS);
    let (own, others): (Vec<_>, Vec<_>) = found.partition(|(file, _)| is_own(file));
    Ok((
        own.into_iter().map(|(_, hint)| hint).collect(),
        others.len(),
    ))
}

fn decisions(text: &str) -> Vec<Wrong> {
    let lines = scan(text);
    let outline = outline(&lines);
    let mut wrong = outline.wrong;
    for section in &outline.sections {
        let line = lines[section.heading].n;
        let title = section.name.strip_suffix(')');
        let title = title.and_then(|name| name.rsplit_once(" ("));
        if !title.is_some_and(|(title, date)| !title.trim().is_empty() && is_date(date)) {
            wrong.push(wrong_at(line, "want `## <title> (<yyyy-mm-dd>)`"));
        }
        if section.entries.is_empty() && section.torn.is_empty() {
            let what = "want bullets (`- ...`) below this heading";
            wrong.push(wrong_at(line, what));
        }
    }
    wrong.sort();
    wrong
}

fn contracts(text: &str) -> Vec<Wrong> {
    let lower = |cells: Vec<String>| cells.iter().map(|c| c.to_lowercase()).collect::<Vec<_>>();
    let head = reds::cells(CONTRACT).map(lower);
    // However wide its cells are.
    let is_head = |line: &Line| reds::cells(line.text()).map(lower) == head;
    let lines = scan(text);
    let shown = lines.iter().filter(|line| line.is_shown());
    let mut table = shown.skip_while(|line| !is_head(line));
    let Some(_) = table.next() else {
        return vec![wrong_at(1, format!("no table with the head {CONTRACT}"))];
    };
    let wanted = head.as_ref().map_or(0, Vec::len);
    let rows = table.skip(1).filter(|line| line.raw.starts_with('|'));
    let odd = rows.filter(|line| reds::cells(line.text()).is_none_or(|c| c.len() != wanted));
    let what = format!("want {wanted} cells (a | inside a cell is written \\|)");
    odd.map(|line| wrong_at(line.n, what.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `init` writes must get no hint from `doctor`.
    #[test]
    fn the_templates_have_their_own_form() {
        let own = Path::new(env!("CARGO_MANIFEST_DIR"));
        for name in FILES.map(|(name, _)| name).into_iter().chain([KNOWN_REDS]) {
            let file = own
                .join("templates")
                .join(name.trim_start_matches("factory/"));
            assert!(file.exists(), "{name}");
        }
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(own.join("templates"), dir.path().join("factory")).unwrap();
        assert_eq!(wrong(dir.path()), Some(Vec::new()));
        assert_eq!(wrong(&own.join("src")), None);
    }

    /// The examples of the document and those that a template shows in a comment are entries as well.
    #[test]
    fn the_examples_have_the_form() {
        let document = include_str!("../../../docs/formats.md");
        let (_, example) = document.split_once("```markdown\n").unwrap();
        let (example, _) = example.split_once("```").unwrap();
        assert!(decisions(example).is_empty() && example.contains("## "));
        let template = include_str!("../templates/DECISIONS.md");
        let (_, shown) = template.split_once("<!--\n").unwrap();
        assert_eq!(shown.split_once("-->").unwrap().0, example);
        let (_, document) = document.split_once("### The specification").unwrap();
        let (_, example) = document.split_once("```markdown\n").unwrap();
        let (example, rest) = example.split_once("```").unwrap();
        let read = notes::spec(example);
        assert_eq!((read.points.len(), read.wrong.len()), (3, 0));
        let template = include_str!("../templates/SPEC.md");
        assert_eq!(notes::spec(template).points, []);
        let (_, shown) = template.split_once("<!--\n").unwrap();
        assert_eq!(shown.split_once("-->").unwrap().0, example);
        let (_, example) = rest.split_once("```markdown\n").unwrap();
        let read = notes::open(example.split_once("```").unwrap().0);
        assert!(read.wrong.is_empty() && read.groups.iter().all(|g| g.points.len() == 1));
        // The template has the five groups, and says nothing in them.
        let read = notes::open(include_str!("../templates/OPEN.md"));
        let is_one = |kind| read.groups.iter().filter(|g| g.kind == kind).count() == 1;
        use notes::GroupKind::*;
        assert!([Next, Later, Waiting, Try, Rules].into_iter().all(is_one));
        assert!(read.groups.iter().all(|g| g.points.is_empty()));
        let template = include_str!("../templates/CONTRACTS.md");
        let row = template
            .lines()
            .find_map(|l| l.strip_prefix('`')?.strip_suffix('`'));
        let table = format!("{CONTRACT}\n|---|---|---|---|---|\n{}", row.unwrap());
        assert_eq!(contracts(&table), []);
    }

    fn at(found: Vec<Wrong>) -> Vec<usize> {
        found.into_iter().map(|wrong| wrong.line).collect()
    }

    /// Each file is looked at, and with the check that is its own.
    #[test]
    fn an_entry_of_another_form_is_named_in_every_file() {
        let head = include_str!("../templates/KNOWN-REDS.md");
        let head = head.lines().find(|l| l.starts_with("| test |")).unwrap();
        let bad = [
            ("BUILD-RULES.md", "# R\n1. No bold.\n".to_string(), 2),
            (
                "CONTRACTS.md",
                format!("{CONTRACT}\n|---|---|---|---|---|\n| a | b |\n"),
                3,
            ),
            ("DECISIONS.md", "# D\n\n## No date\n- x\n".into(), 3),
            ("OPEN.md", "# O\n\n\n- Nowhere\n".into(), 4),
            ("SPEC.md", "# S\n## A\n- S1 [maybe] x\n".into(), 3),
            ("UPKEEP.md", "2. **Two.**\n1. **Too late.**\n".into(), 2),
            (
                "KNOWN-REDS.md",
                format!("{head}\n|---|---|---|---|---|---|---|---|\n| a |\n"),
                3,
            ),
        ];
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("factory")).unwrap();
        for (name, text, _) in &bad {
            std::fs::write(dir.path().join("factory").join(name), text).unwrap();
        }
        let hints = wrong(dir.path()).unwrap();
        assert_eq!(hints.len(), bad.len(), "{hints:?}");
        for (hint, (name, _, line)) in hints.iter().zip(&bad) {
            let start = format!("factory/{name}:{line}: ");
            assert!(hint.starts_with(&start), "{hint}");
        }
    }

    #[test]
    fn a_decision_has_a_title_a_date_and_bullets() {
        let text = "# Decisions\n\nWords.\n\n## Storage (2027-03-04)\n- One file,\n  no database.\n\n## Search\n- Later.\n\n\
                    ## Names (2027-02-30)\n- Short.\n\n## Colours (2027-03-04)\n\n## Size (2027-03-04)\nSmall.\n\
                    <!--\n## No entry\n-->\n```\n## No entry\n```\n";
        assert_eq!(at(decisions(text)), [9, 12, 15, 17, 18]);
    }

    #[test]
    fn a_point_stands_below_a_group() {
        let text = "# Open\n\n- Nowhere\n\n## Next\n\n- One\n  and more\n\n## Later\n\n## Done\nAll of it\n";
        assert_eq!(at(notes::open(text).wrong), [3, 13]);
    }

    #[test]
    fn a_contract_has_five_cells() {
        let text = format!(
            "# Contracts\n| not | the table |\n{CONTRACT}\n|---|---|---|---|---|\n| a | b \\| c | d | e | f |\n\
             | a | b | c | d |\n| a | b | c | d | e\n"
        );
        assert_eq!(at(contracts(&text)), [6, 7]);
        assert_eq!(at(contracts("# Contracts\n")), [1]);
        // As a formatter writes it.
        let wide = CONTRACT.replace(" |", "    |").to_uppercase();
        let text = format!("{wide}\n|---|---|---|---|---|\n| a | b | c | d |\n");
        assert_eq!(at(contracts(&text)), [3]);
    }

    #[test]
    fn a_rule_has_its_number_and_its_core_in_bold() {
        let text = "# Rules\n\n**Code**\n\n1. **Search.** Look first.\n2. **Share, do\n   not copy.** Why.\n3. No bold.\n\
                    5. **After a gap.**\n- **No number.**\n6. **Never closed\n   at all.\n5. **Twice.**\n2. **Down.**\n";
        assert_eq!(at(notes::rules(text).wrong), [8, 10, 11, 13, 14]);
    }
}
