//! The lanes of the invented wave: each agent's steps.

use super::actor::Actor;
use super::answers::{Finding, map, verdicts, work};
use super::in_state;
use super::story::{CHECK_PAGE, HT};
use crate::labels::LENSES;
use serde_json::{Value, json};

/// Every agent of the wave, in the order they started.
#[derive(Default)]
pub struct Crew(pub Vec<Actor>);

impl Crew {
    /// Lets one agent work from `start` on; returns when it ended.
    pub fn agent(
        &mut self,
        label: &str,
        phase: &str,
        start: f64,
        task: &str,
        work: impl FnOnce(&mut Actor) -> Value,
    ) -> f64 {
        let mut a = Actor::new(self.0.len() + 1, label, phase, start);
        a.told(None, &format!("ITEM {task}")).think(0.1);
        a.read("AGENTS.md");
        let answer = work(&mut a);
        let end = a.done(answer);
        self.0.push(a);
        end
    }
}

/// What a lane works on.
pub struct Lane<'a> {
    pub id: &'a str,
    pub title: &'a str,
    /// The crate, its folder and its main file.
    pub krate: &'a str,
    pub dir: &'a str,
    pub file: &'a str,
    /// The branch it starts from.
    pub from: &'a str,
    pub worktree: &'a str,
    /// What it changes together with others.
    pub shared: &'static [&'static str],
    /// How many tests its crate has once the lane is built.
    pub tests: u32,
    /// What its checkers find.
    pub found: &'static [Finding],
    /// What the second look at the fixer's commit finds, for the last fixer.
    pub found_again: &'static [Finding],
}

impl Lane<'_> {
    fn cargo(&self, what: &str) -> String {
        format!(
            "cd {} && nice -n 19 cargo {what} -p {}",
            self.worktree, self.krate
        )
    }

    fn task(&self) -> String {
        format!("{}: {}", self.id, self.title)
    }

    pub fn scout(&self, crew: &mut Crew, start: f64) -> f64 {
        let (id, dir) = (self.id, self.dir);
        crew.agent(&format!("scout {id}"), "Scout", start, &self.task(), |a| {
            a.read("factory/CONTRACTS.md")
                .think(0.2)
                .search("pub fn", dir)
                .read(self.file);
            a.think(0.3)
                .search("nested", dir)
                .read(&format!("{dir}/src/tree.rs"))
                .think(0.4);
            a.read("factory/DECISIONS.md")
                .search("ListItem", "crates")
                .think(0.8);
            json!({ "map": map(id) })
        })
    }

    /// The builder. `steps` is the part that differs between the lanes, `answer` what it reports.
    pub fn build(
        &self,
        crew: &mut Crew,
        start: f64,
        answer: Value,
        steps: impl FnOnce(&mut Actor),
    ) -> f64 {
        let id = self.id;
        crew.agent(&format!("build {id}"), "Build", start, &self.task(), |a| {
            a.read("factory/BUILD-RULES.md");
            a.sh(
                0.1,
                &format!("wave-factory worktree add {id} 001-lists {}", self.from),
                "worktree ready",
            );
            a.read(self.file).think(0.5).edit(self.file).think(0.3);
            a.sh(0.7, &self.cargo("check"), "Finished in 41.20s");
            steps(a);
            a.sh(
                0.6,
                &self.cargo("clippy --all-targets"),
                "Finished in 33.02s",
            );
            a.sh(
                0.7,
                "wave-factory precheck",
                &format!(
                    "GREEN: precheck: 1 step, {}",
                    in_state(&format!("precheck/001-lists-{id}.log"))
                ),
            );
            a.sh(
                0.05,
                &format!("git commit -am '{}'", self.title),
                "2 files changed",
            );
            answer
        })
    }

    /// The four checkers, side by side. Returns when the last one ended.
    pub fn check(&self, crew: &mut Crew, start: f64) -> f64 {
        let mut end = start;
        for (i, lens) in LENSES.into_iter().enumerate() {
            let start = start + 0.1 * i as f64;
            let label = format!("check {} {lens}", self.id);
            let t = crew.agent(&label, "Check", start, &self.task(), |a| {
                a.sh(
                    0.06,
                    &format!("git -C {} diff {} --stat", self.worktree, self.from),
                    "3 files changed",
                );
                self.look(a, lens);
                let own = self.found.iter().filter(|f| f.lens == lens);
                json!({ "findings": own.map(Finding::json).collect::<Vec<_>>() })
            });
            end = end.max(t);
        }
        end
    }

    /// What a lens looks at.
    fn look(&self, a: &mut Actor, lens: &str) {
        let (file, dir) = (self.file, self.dir);
        match lens {
            "correctness" => {
                a.read(file)
                    .think(0.6)
                    .read("factory/CONTRACTS.md")
                    .think(0.5);
                a.test(0.8, &self.cargo("test"), self.tests, 0)
                    .think(0.9)
                    .search("fn close", dir);
                if self.id == HT.id {
                    a.sh(0.1, CHECK_PAGE, "");
                }
            }
            "safety" => {
                a.search("unwrap()", dir)
                    .read(file)
                    .think(0.8)
                    .search("as usize", dir)
                    .think(1.0);
            }
            "tests" => {
                a.read(&format!("{dir}/tests/lists.rs")).think(0.5);
                a.test(0.9, &self.cargo("test"), self.tests, 0).think(0.7);
            }
            _ => {
                a.read("factory/UPKEEP.md").read(file).think(0.9);
                a.sh(0.05, &format!("wc -l {dir}/src/*.rs"), "312 lib.rs")
                    .think(0.6);
            }
        }
    }

    /// The fixer answers the findings with the commit `head`, then the lens it mended something for looks again.
    pub fn fix(&self, crew: &mut Crew, start: f64, lens: &str, head: &str, subject: &str) -> f64 {
        let tests = self.tests + 1;
        let end = crew.agent(
            &format!("fix {}", self.id),
            "Fix",
            start,
            &self.task(),
            |a| {
                a.read(self.file).think(0.4).edit(self.file).think(0.2);
                a.edit(&format!("{}/tests/lists.rs", self.dir));
                a.test(0.8, &self.cargo("test"), tests, 0).think(0.2);
                a.sh(
                    0.05,
                    &format!("git commit -am '{subject}'"),
                    "2 files changed",
                );
                let test_file = format!("{}/tests/lists.rs", self.dir);
                work(
                    &format!("{subject}. The other finding has its reason."),
                    &[self.file, &test_file],
                    &format!("cargo test -p {}", self.krate),
                    &format!("{} before, {tests} after", self.tests),
                    head,
                    json!({ "verdicts": verdicts(self.found) }),
                )
            },
        );
        crew.agent(
            &format!("second {} {lens}", self.id),
            "Fix",
            end + 0.1,
            &self.task(),
            |a| {
                a.sh(
                    0.06,
                    &format!("git -C {} show HEAD", self.worktree),
                    "commit",
                )
                .think(0.5);
                a.test(0.6, &self.cargo("test"), tests, 0).think(0.3);
                json!({ "findings": self.found_again.iter().map(Finding::json).collect::<Vec<_>>() })
            },
        )
    }

    /// The last fixer answers what the second look found, with the commit `head`.
    pub fn last_fix(&self, crew: &mut Crew, start: f64, head: &str, subject: &str) -> f64 {
        let tests = self.tests + 1;
        let label = format!("fix {} last", self.id);
        crew.agent(&label, "Fix", start + 0.1, &self.task(), |a| {
            a.read(self.file).think(0.3).edit(self.file).think(0.2);
            a.test(0.7, &self.cargo("test"), tests, 0);
            a.sh(
                0.05,
                &format!("git commit -am '{subject}'"),
                "1 file changed",
            );
            work(
                &format!("{subject}. The pages stay the same, byte for byte."),
                &[self.file],
                &format!("cargo test -p {}", self.krate),
                "unchanged",
                head,
                json!({ "verdicts": verdicts(self.found_again) }),
            )
        })
    }
}
