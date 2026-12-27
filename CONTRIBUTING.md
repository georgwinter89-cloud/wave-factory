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
- The pictures in `docs/images/` show the invented wave of `wave-viewer --demo`, never a real project. After a change of the page
  `node docs/pictures.mjs` takes them all anew, or only those that you name; look at each before you commit it. It needs a browser of
  the Chromium family that is installed (`--browser <path>` when it does not find yours) and uses none of your profile. Two runs on
  one computer give the same files; other fonts or another version of the browser give others. A new picture gets its entry in
  the list at the head of that script.
- `docs/images/icon.svg` is the source of the plugin's icon:
  `rsvg-convert -w 1024 -h 1024 docs/images/icon.svg -o plugin/.claude-plugin/icon.png` makes it.
- Every new part has a test that fails without it. No test is skipped or weakened. Zero warnings.

Before a pull request:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked
cargo test --workspace --locked          # needs Node 20 or newer: a plan is run through the workflow
node plugin/tests/wave-mock.mjs          # the workflow against fake agents
node plugin/tests/files.mjs              # versions, links, pictures, skills and templates fit together
node plugin/tests/tools.mjs              # the setup's script against stand-ins for the tools
claude plugin validate --strict .        # if you changed the plugin; also for ./plugin
```

`wave-factory release` raises the version everywhere by one commit: in `Cargo.toml` and `Cargo.lock`, and in every file that
`[release]` in `wave-factory.toml` names. Those are `plugin/.claude-plugin/plugin.json` in `more_version_files`, and in
`version_texts` the files with a `--tag v<version>`, today `README.md`. Write the section of `CHANGELOG.md` before, and look with
`wave-factory release dry <version>`: it names each file. `files.mjs` runs in the release's build and is red when one was
forgotten; then nothing goes out.

Does `[release]` not name them yet? Then raise all of them by hand in one commit, with the section of `CHANGELOG.md`, and run the gate:
when the version is there already, the release makes no commit of its own. The version in SPEC.md, section 2, always goes by hand.

By contributing you agree that your work is licensed like the project, under MIT or Apache 2.0.
