# Contracts

The interfaces that lanes build against, so that several can work at once. The integrator and the desk keep the table. A
lane that needs a change here asks for it in its report and does not edit this file.

| Interface | Where | Owner (area) | Used by | The test that holds it |
|---|---|---|---|---|
| the args of a wave (SPEC 4.1) | `crates/wave-factory/src/wavefile/` | wave-factory | plugin, wellenblick | `plan.rs` in `crates/wave-factory/tests/cli/`: the workflow accepts what `plan` prints |
| the agents' labels (SPEC 4.4) | `plugin/workflows/wave.js` | plugin | wave-factory, wellenblick | `labels.rs` in `crates/wave-factory/src/transcripts/`, `wave-mock.mjs` |
| going on after a stop: `have`, `lost`, `notes`, and the line that holds the args (SPEC 4.6) | `crates/wave-factory/src/resume/`, `plugin/workflows/wave.js` | wave-factory, plugin | the workflow, wellenblick | `resume.rs` in `crates/wave-factory/tests/cli/`, `wave-resume.mjs` |
| the desk's files (SPEC 4.5) | `crates/wave-factory/src/desk.rs`, `plugin/workflows/wave.js` | wave-factory, plugin | `merge`, the workflow, the skills | `plugin/tests/desk-files.json`, `files.mjs` |
| the gate's records and the locks (SPEC 3.2) | `crates/wave-factory/src/steps/`, `locks.rs` | wave-factory | wellenblick | `together.rs` in `crates/wellenblick/tests/program/` |
| the records of tests (SPEC 3.2, docs/formats.md) | `crates/wave-factory/src/testlog/` | wave-factory | wellenblick | `record.rs` there: every field is in docs/formats.md; `together.rs` in `crates/wellenblick/tests/program/` reads a real one |
| what tells a command who runs it: `WAVE_FACTORY_AGENT`, `WAVE_FACTORY_WAVE`, `WAVE_FACTORY_GATE_PART`, and the trailer `Wave-Agent` | `plugin/workflows/wave.js`, `crates/wave-factory/src/steps/run.rs`, `git.rs` | plugin, wave-factory | the records of tests, `resume`, wellenblick | `wave-texts.mjs`, `testlog/place.rs` and `resume_rescue.rs` in `crates/wave-factory/tests/cli/`; `changes_git.rs` in `crates/wellenblick/src/tests/` for the reader of the trailer |
| the forms of the agents' answers and of the files in `factory/` (docs/formats.md) | `docs/formats.md`, `crates/wave-factory/src/shapes.rs` | docs, wave-factory | the workflow, the templates, wellenblick | `files.mjs`, `shapes.rs`; `the_documented_answers_have_their_form` in `crates/wellenblick/src/tests/report.rs` for the reader of the answers |
| `machine.toml`, the slice and the queue (SPEC 3.5) | `crates/wave-factory/src/machine/` | wave-factory | every protected project, wellenblick | `machine/` in `crates/wave-factory/tests/cli/`, `settings.rs` in `crates/wellenblick/tests/program/` |
| Wellenblick's answers to its page: `/api/live`, `replay`, `report`, `changes`, `tests`, `document`, `settings` | `crates/wellenblick/src/web.rs`, `web/` | wellenblick | `crates/wellenblick/web/` | `routes.rs` and `settings.rs` in `src/tests/` for the server; the page's tests in `tests/web/` use `answers.mjs`, made by hand in the same form |
| why nothing can be saved: `settings.agent`, `settings.file`, `settings.broken` | `crates/wellenblick/src/settings/mod.rs` | wellenblick | `crates/wellenblick/web/settings.js` | `settings.rs` in `src/tests/`, `settings.test.mjs` |
| the library for Wellenblick, also its work with files and the change of this computer's settings | the public modules in `crates/wave-factory/src/lib.rs` | wave-factory | wellenblick | the compiler |
| the commands' names and options (SPEC 3.3) | `crates/wave-factory/src/cli.rs` | wave-factory | plugin, docs, templates | `commands.rs` in `crates/wellenblick/tests/program/` |
