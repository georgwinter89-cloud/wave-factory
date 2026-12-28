# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, since when, and who must decide, in words that the
owner understands. For example: `- The writer drops empty comments, since 2027-03-04, the owner: keep them?`
Files, names and causes stand below it in a line `For agents: <...>`, set in, which Wave Factory Viewer folds away; only a
proposed build rule has none, because all of it is for agents.

These five groups have a meaning, and the owner can switch their points in Wave Factory Viewer, and take out there every one
that is no build rule. Others may stand beside them.

* `For the next wave` and `Later`: what is to be built.
* `Waiting for the owner`: questions. Below a point there may be the lines `Options: <a> | <b>`, answers to choose from, and
  `Answer (<yyyy-mm-dd>): <text>`, set in. One typed by hand without a date, `Answer: <text>`, counts as well.
* `To try by hand`: `- [new] <what to try and what to see>`, then `[works <yyyy-mm-dd>]` or `[fails <yyyy-mm-dd>]`. Below it
  there may be the lines `How: <what to type or click>` and `Says: <the owner's words>`, set in.
* `Proposed build rules`: `- **<core>.** <more>. *Why: ...*`. Nobody follows one before the owner's yes; then it moves into
  `BUILD-RULES.md`. A line `Was: rule <n>` below it, set in, is the number it had there before and gets again; the first
  rule of a group has `Was: rule <n>, first of <group>`.

## For the next wave

- On the English page of messages, what German calls "Freigabe" is called "Leave". That is wrong: people read it as "go away". A word such
  as "Permission" says that a lane may change one file more. Reported by the owner, 2026-12-27.
  For agents: `talk.leave`, `talk.leaves`, `talk.leaves.one`, `talk.leaves_lost` and `talk.show.allow` in
  crates/wave-viewer/web/lang/en-messages.js; docs/viewer.md; SPEC.md; and the text that a lane gets, `Leave <n> from the desk`, in
  crates/wave-factory/src/talk/agent.rs, with the texts and tests that name it. One word everywhere.
- The card "Messages" lies in a bad place on the board, below the lanes. It moves to the free space at the top, left of the owner, and says
  more the closer you zoom in. The owner has seen a draft and wants it exactly so, 2026-12-27: DECISIONS.md says how.
  For agents: `talk` in crates/wave-viewer/web/layout.js, the frame of the desk in parts.js, `toTalk` and `WV.talkRoute` in routes.js,
  `WV.drawTalk` in messages.js; docs/viewer.md, SPEC.md, the tests of the page and the pictures. The desk has the draft as a patch and gives it
  to the lane.
- The gate says GREEN for a wave that it has not tested, when it is started in the main folder while the result of the wave still lies in its
  own folder: it has tested `main`, and the last line does not say so. Nothing broken gets into `main` by it, because the merge asks for a
  green gate of exactly the result. Reported by spdrman, seen again by the desk, 2026-12-28.
  For agents: `allowed` in crates/wave-factory/src/gate.rs. In the main checkout, refuse while the result branch of the stored plan
  (`Args::result_branch`) is there and not yet in main, and name its worktree, for `a`, `b` and `all`. After the merge and before a release
  the run there is right and stays. The record goes to results/<wave>/ and so counts for the wave in the live view too
  (crates/wave-viewer/src/gates.rs does not look at its branch). SPEC.md, and a test for each of the three cases.
- When a wave that was cut off goes on, half-finished work of an agent can in rare cases still be left without a word to anybody: when its
  lane waits for another lane and that one failed, or when no lane was finished, 2026-12-27.
  For agents: `resume` takes for granted that a builder without an answer starts again, and so does the integrator
  (`Kept::starts`, crates/wave-factory/src/resume/keep/starts.rs, decides it for the fixers alone).
- When git is killed while it makes the folder of a lane, the live view no longer shows the changes that are not committed yet, for any
  lane, and does not say so. It stays so until somebody deletes the half-made entry, 2026-12-27.
  For agents: pass the error of `worktrees_now` on in `folders()` (crates/wave-viewer/src/changes/folder.rs) in place of
  `unwrap_or_default()`.
- One test of the queue for builds was red once. Probably a program that is paused at the wrong moment holds up all others until it goes
  on, 2026-12-27.
  For agents: `one_that_is_paused_holds_nobody_up`, the row in KNOWN-REDS.md. A lead, read only: a waiting program gets the queue's lock
  after the stop signal was sent and stops before it signs; then nobody counts it as paused (`Board::look` and `Turn::wait` in
  crates/wave-factory/src/machine/queue/turn.rs). That a holder without a signature counts as not paused is on purpose, so the repair is a
  question of design.
- In a project that is under the shared memory limit, tests do not start when their helper program is named by a path that begins in the
  project. With cargo alone they do, 2026-12-27.
  For agents: `CARGO_TARGET_<host>_RUNNER` with a relative path, `runner_for` in crates/wave-factory/src/machine/kept.rs; the wrapper before
  the compiler was repaired for the same reason in wave 008.

## Later

- A specification of Wave Factory itself, by a walk through it: the owner wants it later, 2026-12-24.
- When a project's folder is renamed while its commands run, the list of used memory shows them without a folder until they end, since
  2026-12-25.
- The live view has no gestures for fingers: a tap works, moving and zooming do not. On a phone the hint in the panel speaks of the
  mouse wheel and Esc, and held sideways the head and the replay bar take half of the height, since 2026-12-25.
- In rare cases the live view shows wrong test results, or leaves some out: when an agent sends a test and a script of its own in the
  background together. The replay of the wave is right in most of these cases, 2026-12-26.
  For agents: the limits stand in SPEC.md and in the comment at the rule in crates/wave-viewer/src/testlog/bench.rs. The bench would have
  to decide again when a later record arrives, and take back an event that is already shown.
- Two tests of the viewer can turn red on a very busy computer, although nothing is wrong, 2026-12-26.
  For agents: the fixed limit of 20 s for reading in crates/wave-viewer/src/tests/server.rs; wait for the event. Rows in KNOWN-REDS.md.
- The tests of the setup's script were red once in wave 007, and nobody knows why. More than sixty runs after it were green, 2026-12-26.
  For agents: plugin/tests/tools.mjs, "tools: 6 failed", at a load of about 50; the names of the checks were not kept. When it comes
  again, keep the whole output.
- The live view sometimes hides a harmless word as if it were a password: the word that follows "secret" and a colon in a normal
  sentence. Seen on the page of messages of wave 008, 2026-12-27.
  For agents: crates/wave-viewer/src/secrets.rs takes the word behind the name and its colon for a value. What is a real one has to stay
  hidden.
- Under the shared memory limit, a build that starts another build with a home folder of its own may miss a setting of the outer one. Only
  read in the code, not tried, 2026-12-27.
  For agents: `files` in crates/wave-factory/src/machine/kept.rs and `alias` in machine/kept/given.rs look with the inner cargo's CARGO_HOME,
  HOME and CARGO_ALIAS_*.
- When a file has a quotation mark or a backslash in its name, the integrator is told that a lane changed a file outside its own ones,
  although the file is the lane's, 2026-12-27.
  For agents: git prints such a path in quotes; list with `-z` in plugin/workflows/wave.js.
- A git command of an agent can fail when another lane gets its folder at the same moment. Doing it again helps, but nobody tells the agents,
  2026-12-27.
  For agents: SPEC.md says so, the agents' texts in plugin/ do not.
- When the live view is replaced by a newer one, a page that is open goes on with the old one until somebody loads it anew, and does not
  say so, 2026-12-27.
  For agents: the page connects to the new program again by itself, but keeps its old scripts; crates/wave-viewer/web/live.js.
- macOS as experimental support, after 0.2.0. Somebody has built it and waits for that version, 2026-12-27.
  For agents: https://github.com/georgwinter89-cloud/wave-factory/pull/2; what it needs before a merge stands in DECISIONS.md.
- Some small places in the code are left to tidy up; the owner notices nothing of them, 2026-12-26.
  For agents: the pattern `pem` in crates/wave-viewer/src/secrets.rs could stand beside those in crates/wave-factory/src/secrets;
  crates/wave-viewer/src/documents.rs writes paths by hand that crates/wave-factory/src/shapes.rs has; the records of the demo have no `command`; the test
  `a_long_text_of_open_brackets_is_read_once` in crates/wave-viewer never ends when the line it guards breaks, a shorter text would do.

## Waiting for the owner

## To try by hand

- [new] The setup in a small project, in a new session: does it ask once, install what is missing, and lead to the first plan?
  How: `/wave-factory:setup`
- [new] The messages in a wave: can you follow what the lanes and the desk wrote to each other in wave 007? There are five messages, one
  of them a question to the desk with its answer.
  How: `! wave-factory talk show --wave 007-smoother-waves`
- [new] The documents before the first wave: can decisions and rules of a project that has had no wave yet be read in the live view?
  How: `wave-viewer` in a project that is set up and has had no wave, and a click on a card on the left
- [new] The words for agents: does the live view show a point in plain words, with the file names folded away below it?
  How: `wave-viewer` here, a click on `Open points` (German: `Offene Punkte`) on the left, then on `For agents` (`Für Agenten`) below
  a point
- [new] The last fixer in the live view: does the board show an agent of that name at the bottom of lane HT, and a click on it its report?
  How: `wave-viewer --demo`
- [new] An answer typed by hand without a date: does the live view show it as your answer, and say that it has no date?
  How: `wave-viewer --demo`, a click on `Open points` (German: `Offene Punkte`) on the left, then look at the question about the size of a
  printed page
- [new] The page of messages: can you follow what the lanes and the desk wrote to each other in wave 008, and does the second tab show which
  file belongs to which lane?
  How: `wave-viewer` here, the card `Messages` (German: `Nachrichten`) below the lanes, then the tab `Files` (`Dateien`)
- [new] The bin: does a point go when you press it, does it come back with `Undo` (`Rückgängig`), and are you asked at a point that is built?
  How: `wave-viewer --demo`, a click on `Open points` (`Offene Punkte`) and on `Specification` (`Spezifikation`) on the left
- [new] Asking for a newer version: does Wave Factory say in one line that there is no newer one?
  How: `wave-factory check-update` in a terminal
- [new] The README about new versions: does it say clearly where Wave Factory asks for them, and how to turn that off?
  How: `README.md`, the part "What it does not do"
- [new] The list of waves at the top of the live view: does it name the wave that you see, after you come back from an earlier wave, and when
  a new wave begins while the page is open?
  How: `wave-viewer` here, choose an earlier wave in the list, then click on `Live`: the list names the newest wave again. Leave the page
  open when the next wave starts: the list changes to that one

## Proposed build rules
