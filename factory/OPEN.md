# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, where (file or symptom), since when, and who must
decide.

These five groups have a meaning, and the owner can switch their points in Wellenblick. Others may stand beside them.

* `For the next wave` and `Later`: what is to be built.
* `Waiting for the owner`: questions. Below a point there may be the lines `Options: <a> | <b>`, answers to choose from, and
  `Answer (<yyyy-mm-dd>): <text>`, set in.
* `To try by hand`: `- [new] <what to try and what to see>`, then `[works <yyyy-mm-dd>]` or `[fails <yyyy-mm-dd>]`. Below it
  there may be the lines `How: <what to type or click>` and `Says: <the owner's words>`, set in.
* `Proposed build rules`: `- **<core>.** <more>. *Why: ...*`. Nobody follows one before the owner's yes; then it moves to the end
  of `BUILD-RULES.md`.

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
- The records do not say which test ran when a program crashed (crates/wave-factory/src/testlog/), since 2026-12-24. Wellenblick
  therefore compares how many tests a run told of; after a crash in a quiet run any later quiet run turns the row green.
- Two projects of the same name share one number of used memory (crates/wave-factory/src/machine/state.rs), since 2026-12-24:
  the slices' names hold only the project's name.
- When protecting a project fails and is taken back, a `.claude/settings.local.json` that was new for it stays behind, since
  2026-12-24.
- The permission proposal of `init` was never tried in a session, since 2026-12-22; which questions remain is not known.
- No release has gone to the real GitHub yet, only to a local remote with a stand-in for `gh`, since 2026-12-22.
- The records of a wave's tests go to the state folder of the project the session was started in, not of the wave's own project,
  when the two differ: Wellenblick's list of tests then misses them. Seen in wave 003, since 2026-12-24.
- While one wave runs and another waits, the page "Wave plans" shows only the waiting one, without its goal and the texts of its
  lanes (crates/wellenblick/web/notes-plans.js), since 2026-12-24.
- A picture in the changes of a large wave (846 files) takes about three seconds to appear, since 2026-12-24.
- With a document open the page asks for `/api/notes` every 4 seconds, and each answer starts several git processes: keep the
  answer until a file or HEAD changes, since 2026-12-24.
- The board has no bank for the specification; it is reached through the list of documents only, since 2026-12-24.
- The skill `release` needs a clean checkout and says nothing about switches that lie there uncommitted, since 2026-12-24.
- `doctor` could name a comment or block of code in OPEN.md or BUILD-RULES.md that is never closed: no switch works in such a file.
- The build rules could be frozen for a wave, as the points of the specification are; now a click reaches agents that start later.
- When a rule is taken back, the ones behind it get new numbers, and texts elsewhere that name a rule by its number do not. In
  this repository plugin/tests/files.mjs is red then, because it compares the rules with the template's by number.
- `wave-factory release` started by hand in a terminal builds outside the shared limit and the queue.
- A program that is paused in the short moment in which it has `queue.lock` holds up everybody who waits (SPEC 3.5).
- Compiler flags given with `cargo --config` are not seen when the queue asks which runner holds (SPEC 3.5).
- Projects without protection leave no test records, so Wellenblick's list of tests stays empty for them.
- Changed devices and gate steps show on the board only after a restart of Wellenblick.
- web/report.js repeats a smaller part of what the server's `form()` decides.
- Lines of test output are read in two places: Wellenblick's transcripts and the library's test records.
- The page works out by itself how many cores `automatic` means (web/settings-project.js); the server could send the number.
- The secret scan knows a private key only by its first line; the lines below it are not recognised alone.
- Commits of the desk made directly on the main branch during a wave are not among the changes. In a wave from before the
  trailer, commits of an earlier run's agents are shown as the desk's.

## Later

- crates/wellenblick/tests/web/settings.test.mjs has 406 lines, a little over the guide.
- Test files over the guide of about 400 lines: crates/wave-factory/src/testlog/parse/tests.rs, tests/cli/harness.rs and
  crates/wellenblick/src/tests/web.rs.
- `wave-factory release` raises the version in `Cargo.toml` alone; the one of the plugin is raised by hand.

## Waiting for the owner

- Making the repository public, and the first release.
  Answer (2026-12-24): not yet
- Builds of protected projects get no swap, and their commands always run in bash: the defaults hold until the owner wants
  something else, since 2026-12-24.
  Answer (2026-12-24): okay
- Other users who are logged in on the same computer can read Wellenblick's page while it runs, but save nothing: keep it so?
  Since 2026-12-24.
  Answer (2026-12-24): yes
- Shall Wave Factory itself get a specification, by a walk through it? Decisions and open points stay either way. Since 2026-12-24.
  Options: yes, now | yes, later | no
  Answer (2026-12-24): yes, later

## To try by hand

- [new] Switch a point of the specification, take it back, answer a question. Does the page do what you expect?
  How: `wellenblick --demo --port 8801`, then a bank under "Knowledge", then "Specification"
- [new] The walk through a finished program, in a project that has no specification yet: does it ask the right things, and not
  too much?
  How: `/wave-factory:spec` in a session of that project
- [new] Click a test in the list: is it the right file, with the test in it?
  How: the machine "Tests" on the board, then a test

## Proposed build rules
