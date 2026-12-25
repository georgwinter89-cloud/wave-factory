//! What the program knows of the project it shows, and which of the runs on this computer are its waves.

use crate::computer::Computer;
use crate::discover::{self, Folder, RunDir};
use crate::kept::Kept;
use crate::launch::{self, Launch, Launches};
use crate::plan::Plan;
use crate::project::Project;
use crate::rules::Rules;
use crate::say::Say;
use crate::source::{Files, Source};
use crate::standing::setup;
use crate::testlog::Logs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The project and where its transcripts are.
pub struct Ctx {
    pub project: Project,
    pub rules: Arc<Rules>,
    /// Claude Code's folder, usually ~/.claude.
    pub claude: PathBuf,
    pub launches: Arc<Mutex<Launches>>,
    pub tests: Mutex<Logs>,
    pub kept: Kept,
    /// Another number whenever a text that was hidden by the rules of before must not be shown any more.
    pub hides: u64,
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
            launches: Arc::default(),
            tests: Mutex::default(),
            kept: Kept::default(),
            hides: 0,
            home,
            computer,
        }
    }

    /// The same computer and transcripts with a project that has another config, and the notes about its setup. Nothing that
    /// was worked out before goes on, but for where the runs were started.
    pub fn again(&self, project: Project) -> (Ctx, Vec<Say>) {
        let (rules, notes) = setup(&project, &self.home);
        let old = &self.project;
        let is_hidden_alike = project.forbid == old.forbid
            && project.state == old.state
            && project.worktrees == old.worktrees;
        let computer = self.computer.of(&project);
        let computer = computer.unwrap_or_else(|| self.computer.clone());
        let (claude, home) = (self.claude.clone(), self.home.clone());
        let ctx = Ctx {
            launches: self.launches.clone(),
            hides: self.hides + u64::from(!is_hidden_alike),
            ..Ctx::new(project, rules, claude, home, computer)
        };
        (ctx, notes)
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
