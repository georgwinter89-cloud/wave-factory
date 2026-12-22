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
| the library for Wellenblick | the public modules in `crates/wave-factory/src/lib.rs` | wave-factory | wellenblick | the compiler |
| the commands' names and options (SPEC 3.3) | `crates/wave-factory/src/cli.rs` | wave-factory | plugin, docs, templates | `commands.rs` in `crates/wellenblick/tests/program/` |
