//! The open point that a built point of the specification leaves behind when the program shall lose what it says.

use super::body::{Word, value_in};
use super::change::{closed, proven, unfit};
use super::lines::{ending, scan};
use super::moving::{group_of, put_into};
use super::taking::is_same_entry;
use super::{GroupKind, OpenPoint, Place, Point, Refusal, open};

/// How it begins where the project's language is `de`, and where it is any other.
const IN_GERMAN: &str = "Das soll das Programm nicht mehr tun";
const IN_ENGLISH: &str = "The program shall no longer do this";

fn first_line(sentence: &str, point: &Point) -> String {
    format!("{sentence}, {}:", point.id())
}

/// What its line `For agents:` says.
fn origin(point: &Point) -> String {
    format!("it was point {} of factory/SPEC.md", point.id())
}

/// The entry: the sentence, below it the whole point as it is, and where it stood.
fn entry(sentence: &str, point: &Point, ending: &str) -> String {
    let mut all = format!("- {}", first_line(sentence, point));
    for line in point.whole().lines() {
        all += ending;
        if !line.is_empty() {
            all += "  ";
            all += line;
        }
    }
    let agents = Word::ForAgents.text();
    all + ending + &format!("  {agents}: {}", origin(point))
}

/// OPEN.md with a point for the next wave: the program shall no longer do what this point of SPEC.md says.
pub fn drop_from_program(text: &str, point: &Point, language: &str) -> Result<String, Refusal> {
    closed(text)?;
    let sentence = match language {
        "de" => IN_GERMAN,
        _ => IN_ENGLISH,
    };
    let lines = scan(text);
    let piece = entry(sentence, point, ending(&lines));
    let own = scan(&piece);
    let for_agents = own
        .iter()
        .filter_map(|line| value_in(line, Word::ForAgents));
    if for_agents.count() > 1 {
        return Err(unfit(format!(
            "{} has a line `For agents:` of its own, which would be read as another one in OPEN.md: take only the point \
             out, and tell the desk what the program shall lose",
            point.id()
        )));
    }
    let new = put_into(text, GroupKind::Next, &piece);
    let mut wanted = open(text);
    group_of(&mut wanted, GroupKind::Next)
        .points
        .push(OpenPoint {
            place: Place::default(),
            text: format!("{}\n{}", first_line(sentence, point), point.whole()),
            options: Vec::new(),
            answer: None,
            tried: None,
            how: None,
            says: None,
            for_agents: Some(origin(point)),
            core: None,
            was: None,
        });
    proven(new, open, wanted)
}

/// What became of the open point that `drop_from_program` made for a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dropped {
    /// There is none.
    Never,
    /// It begins on this line and says what it said, for the next wave or for later.
    Same(usize),
    /// There is one that begins like it and says something else.
    Changed,
    /// Its first line is there, but in no point that can be read as one for the next wave or for later.
    Unread,
}

/// Looks for it in OPEN.md, in whichever language it was made.
pub fn dropped(text: &str, point: &Point) -> Dropped {
    let read = open(text);
    let is_open = |kind| matches!(kind, GroupKind::Next | GroupKind::Later);
    let groups = read.groups.iter().filter(|g| is_open(g.kind));
    let points: Vec<&OpenPoint> = groups.flat_map(|g| &g.points).collect();
    let mut found = Dropped::Never;
    for sentence in [IN_GERMAN, IN_ENGLISH] {
        let (wanted, first) = (entry(sentence, point, "\n"), first_line(sentence, point));
        for p in &points {
            if is_same_entry(&text[p.place.bytes.clone()], &wanted) {
                return Dropped::Same(p.place.line);
            }
            if p.text.lines().next() == Some(&first) {
                found = Dropped::Changed;
            }
        }
        // Whoever reads the file still sees it there, whatever its form.
        if found == Dropped::Never && text.contains(&first) {
            found = Dropped::Unread;
        }
    }
    found
}
