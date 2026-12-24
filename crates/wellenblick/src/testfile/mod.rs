//! The file a test stands in, as it was when the test ran. A record names a crate, a test program and a test; the file is
//! found from there with git alone, and nothing is built or run. What the page sends only chooses among the records: every
//! path that is read is one that git has listed.

mod crates;
mod doc;
pub mod modules;
pub mod rust;
mod state;

pub use state::{State, of_git};

use crate::changes;
use crate::long;
use crate::project::Project;
use crate::redact::Redactor;
use crate::secrets;
use crate::source::Source;
use crate::testlog::Ran;
use serde::Serialize;
use wave_factory::secrets::writing;

/// The most bytes of a file that are read and shown: those of a document.
const MOST: usize = 1 << 20;
/// The most places that are shown where several fit.
const PLACES: usize = 5;
/// The target that `wave-factory` writes down for doc tests.
const DOCUMENTATION: &str = "documentation";

/// Where a test may stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// From the checkout on.
    pub path: String,
    /// The test's first and last line, counted from 1.
    pub lines: Option<(usize, Option<usize>)>,
}

impl Place {
    fn whole(path: String) -> Place {
        Place { path, lines: None }
    }
}

#[derive(Serialize, Debug)]
pub struct Answer {
    files: Vec<FileText>,
    commit: Option<String>,
    exact: bool,
}

#[derive(Serialize, Debug)]
struct FileText {
    path: String,
    line: Option<usize>,
    end: Option<usize>,
    text: String,
    cut: bool,
}

/// The files of a test, None when there is none to show.
pub fn answer(project: &Project, red: &Redactor, src: &dyn Source, ran: &Ran) -> Option<Answer> {
    let state = src.state(&ran.commit)?;
    let inside = changes::inside(project);
    let mut files = Vec::new();
    for place in places(&state, ran) {
        // The name of such a file is enough to hide what stands in it, as everywhere.
        if secrets::is_secret_file(&place.path) {
            continue;
        }
        let Some((text, cut)) = state.text(&place.path) else {
            continue;
        };
        let (line, end) = place
            .lines
            .map_or((None, None), |(line, end)| (Some(line), end));
        files.push(FileText {
            text: red.source(&text, writing(&place.path)),
            path: changes::shown(red, &inside, &place.path),
            line,
            end,
            cut,
        });
    }
    let exact = state.exact && !ran.dirty;
    (!files.is_empty()).then_some(Answer {
        files,
        commit: state.commit,
        exact,
    })
}

/// Where the test stands: the functions that have its name, else the program's own files.
fn places(state: &State, ran: &Ran) -> Vec<Place> {
    let crates = crates::named(state, &ran.krate);
    if *ran.target == *DOCUMENTATION {
        return doc::place(state, &crates, &ran.name).into_iter().collect();
    }
    let roots: Vec<String> = crates
        .iter()
        .flat_map(|krate| krate.roots(state, &ran.target))
        .collect();
    let mut found: Vec<Place> = roots
        .iter()
        .flat_map(|root| modules::find(state, root, &ran.name))
        .collect();
    if found.is_empty() {
        // A macro made it, or it is written in a way that is not understood here.
        found = roots.into_iter().map(Place::whole).collect();
    }
    found.truncate(PLACES);
    found
}

/// The text up to the end of the last line that fits, and whether there is more.
fn cut(bytes: &[u8]) -> (String, bool) {
    let text = String::from_utf8_lossy(bytes);
    let (head, is_cut) = long::cut(&text, MOST);
    (head.to_string(), is_cut)
}
