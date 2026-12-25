# Contributing

Bug reports and small, clear changes are welcome. For something bigger, open an issue first. A security problem goes the way
that [SECURITY.md](SECURITY.md) describes, not into an issue.

Wave Factory is built with itself: `AGENTS.md` and `factory/` are this project's own rules, decisions and plans. You need neither a
wave nor the plugin to contribute.

- [SPEC.md](SPEC.md) is the contract between all parts. A change to a name, a path, a flag or a format changes it in the
  same commit.
- Everything is English, plain and short; only the viewer's page also speaks German. Files are split by concern at about
  400 lines. Comments say why.
- What an agent reads (`plugin/workflows/wave.js`, the skills, `crates/wave-factory/templates/`) speaks of Rust and of the
  project it works on, never of another project. Examples are invented.
- The pictures in `docs/images/` show the invented wave of `wave-viewer --demo`, never a real project.
- Every new part has a test that fails without it. No test is skipped or weakened. Zero warnings.

Before a pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked          # needs Node 20 or newer: a plan is run through the workflow
node plugin/tests/wave-mock.mjs          # the workflow against fake agents
node plugin/tests/files.mjs              # versions, skills and templates fit together
claude plugin validate --strict .        # if you changed the plugin; also for ./plugin
```

Before a release, commit its section in `CHANGELOG.md` and leave the version alone: `wave-factory release` raises it in
`Cargo.toml` and in `plugin/.claude-plugin/plugin.json` by one commit. `more_version_files` in `wave-factory.toml` names the
second file, and `files.mjs` is red while the two differ.

By contributing you agree that your work is licensed like the project, under MIT or Apache 2.0.
