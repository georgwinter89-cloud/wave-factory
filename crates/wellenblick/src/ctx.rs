//! What the program knows of the project it shows, and which of the runs on this computer are its waves.

use crate::computer::Computer;
use crate::discover::{self, Folder, RunDir};
use crate::launch::{self, Launch, Launches};
use crate::plan::Plan;
use crate::project::Project;
use crate::rules::Rules;
use crate::source::{Files, Source};
use crate::testlog::Logs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The project and where its transcripts are.
pub struct Ctx {
    pub project: Project,
    pub rules: Arc<Rules>,
    /// Claude Code's folder, usually ~/.claude.
    pub claude: PathBuf,
    pub launches: Mutex<Launches>,
    pub tests: Mutex<Logs>,
    pub home: PathBuf,
    pub computer: Arc<dyn Computer>,
}

impl Ctx {
    pub fn new(
        project: Project,
        rules: Rules,
        claude: PathBuf,
        home: PathBuf,
        computer: Arc<dyn Computer>,
    ) -> Self {
        Ctx {
            project,
            rules: Arc::new(rules),
            claude,
            launches: Mutex::default(),
            tests: Mutex::default(),
            home,
            computer,
        }
    }

    pub fn folders(&self) -> Vec<Folder> {
        discover::folders(&self.claude, &self.project.root, &self.project.checkout)
    }

    pub fn runs(&self) -> Vec<RunDir> {
        discover::run_dirs(&self.folders())
    }

    pub fn launch(&self, rd: &RunDir) -> Option<Launch> {
        let mut l = self.launches.lock().unwrap_or_else(PoisonError::into_inner);
        l.find(&rd.session_file, &rd.id)
    }

    /// The run with this id, when it is a wave of this project.
    pub fn wave(&self, id: &str) -> Result<RunDir, String> {
        let mut runs = self.runs().into_iter();
        let found = runs.find(|r| r.id == id && self.is_ours(r));
        found.ok_or_else(|| {
            let root = self.project.root.display();
            format!("{id} is no wave of the project in {root}")
        })
    }

    /// Whether a run is a wave of this project. A run started from a parent folder must name the project.
    pub fn is_ours(&self, rd: &RunDir) -> bool {
        let src = Files { ctx: self, rd };
        let args = launch::args_of(src.record().as_ref(), self.launch(rd).as_ref());
        if !discover::is_wave(&src.journal(), args.as_ref()) {
            return false;
        }
        let named = args.and_then(|a| Plan::read(&a)?.root);
        match named {
            Some(root) => root.canonicalize().unwrap_or(root) == self.project.root,
            None => rd.own || self.mentioned(&src),
        }
    }

    /// Whether an agent's task speaks of a path in this project.
    fn mentioned(&self, src: &Files) -> bool {
        let root = self.project.root.to_string_lossy();
        let names_root = |l: &str| {
            l.match_indices(root.as_ref()).any(|(i, _)| {
                let next = l[i + root.len()..].chars().next();
                !next.is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
            })
        };
        src.metas().iter().any(|(id, _)| {
            let (mut n, mut hit) = (0, false);
            src.transcript(id, &mut |l| {
                n += 1;
                hit |= n <= 5 && l.contains("\"user\"") && names_root(l);
            });
            hit
        })
    }
}
