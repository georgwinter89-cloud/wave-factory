# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, where (file or symptom), since when, and who must
decide.

## For the next wave

- Cards for a project's own programs, such as Blender (the owner's wish, for the next wave), since 2026-12-24. Today only
  a `[[device]]` gets a card; such calls count as files (crates/wellenblick/src/shell.rs). Wellenblick notices an unknown
  program that runs repeatedly, small shell commands aside; the desk enters it in `wave-factory.toml` with name and note when it
  plans or accepts a wave, and tells the owner; the card with its wires appears without a restart and shows who uses the
  program, how often it ran and what failed. The agents of the next wave are told of the program too.
- The desk proposes what else would fit the project, since 2026-12-24: a checker of its own (`[[lens]]`), steps of the
  quick checks and the gate, new areas. These change how work is done and checked, so each needs the owner's yes.
- A click on the desk in Wellenblick shows "Not used in this time." although the desk works (reported by the owner), since
  2026-12-24: `showPanel` in crates/wellenblick/web/focus.js gives every part without a panel of its own to `station`, which
  counts only events that aim at the part, and the desk's events start there. It needs a panel with its last steps, as an
  agent has. The locks show the same line whether held or free: their panel should name who holds each lock.
- Whether Claude Code uses the shell prefix for the agents of a workflow too was never seen in a real session, since
  2026-12-24: `cat /proc/self/cgroup` there must name `app-wavefactory`.
- The records do not say which test ran when a program crashed (crates/wave-factory/src/testlog/), since 2026-12-24. Wellenblick
  therefore compares how many tests a run told of; after a crash in a quiet run any later quiet run turns the row green.
- Two projects of the same name share one number of used memory (crates/wave-factory/src/machine/state.rs), since 2026-12-24:
  the slices' names hold only the project's name.
- When protecting a project fails and is taken back, a `.claude/settings.local.json` that was new for it stays behind, since
  2026-12-24.
- The permission proposal of `init` was never tried in a session, since 2026-12-22; which questions remain is not known.
- No release has gone to the real GitHub yet, only to a local remote with a stand-in for `gh`, since 2026-12-22.

## Later

- `wave-factory release` raises the version in `Cargo.toml` alone; the one of the plugin is raised by hand.
- `wave-factory release` started by hand in a terminal builds outside the shared limit and the queue.
- A program that is paused in the short moment in which it has `queue.lock` holds up everybody who waits (SPEC 3.5).
- Compiler flags given with `cargo --config` are not seen when the queue asks which runner holds (SPEC 3.5).
- Projects without protection leave no test records, so Wellenblick's list of tests stays empty for them.
- Changed devices and gate steps show on the board only after a restart of Wellenblick.
- Commits of the desk made directly on the main branch during a wave are not among the changes. In a wave from before the
  trailer, commits of an earlier run's agents are shown as the desk's.
- The secret scan knows a private key only by its first line; the lines below it are not recognised alone.
- The page works out by itself how many cores `automatic` means (web/settings-project.js); the server could send the number.
- Lines of test output are read in two places: Wellenblick's transcripts and the library's test records.
- web/report.js repeats a smaller part of what the server's `form()` decides.
- Test files over the guide of about 400 lines: crates/wave-factory/src/testlog/parse/tests.rs, tests/cli/harness.rs and
  crates/wellenblick/src/tests/web.rs.

## Waiting for the owner

- Making the repository public, and the first release.
- Builds of protected projects get no swap, and their commands always run in bash: the defaults hold until the owner wants
  something else, since 2026-12-24.
- Other users who are logged in on the same computer can read Wellenblick's page while it runs, but save nothing: keep it so?
  Since 2026-12-24.
