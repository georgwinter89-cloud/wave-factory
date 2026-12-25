# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, where (file or symptom), since when, and who must
decide. For example: `- The writer drops empty comments (src/writer.rs), since 2027-03-04, the owner: keep them?`

These five groups have a meaning, and the owner can switch their points in Wellenblick. Others may stand beside them.

* `For the next wave` and `Later`: what is to be built.
* `Waiting for the owner`: questions. Below a point there may be the lines `Options: <a> | <b>`, answers to choose from, and
  `Answer (<yyyy-mm-dd>): <text>`, set in.
* `To try by hand`: `- [new] <what to try and what to see>`, then `[works <yyyy-mm-dd>]` or `[fails <yyyy-mm-dd>]`. Below it
  there may be the lines `How: <what to type or click>` and `Says: <the owner's words>`, set in.
* `Proposed build rules`: `- **<core>.** <more>. *Why: ...*`. Nobody follows one before the owner's yes; then it moves into
  `BUILD-RULES.md`. A line `Was: rule <n>` below it, set in, is the number it had there before and gets again; the first
  rule of a group has `Was: rule <n>, first of <group>`.

## For the next wave

- Wellenblick gets the name Wave Factory Viewer, and its command `wave-viewer` (the owner's wish), since 2026-12-24: after wave 004
  is merged and before anything is public, by the desk on a branch, without a wave. Program, crate, area, documents, skills, pictures
  and what the page keeps in the browser; the old command goes without a stand-in. Past waves and decisions keep the old name.
- The permission proposal of `init` was never tried in a session, since 2026-12-22; which questions remain is not known.
- In a replay the card of the locks says free or held, worked out from the gate's and the devices' runs, while their panel says
  that nobody wrote the locks down: they seem to contradict each other, since 2026-12-25.
- `running` in a test record can still name a test that has passed, when the hidden line of the next one holds `test ` once more
  (crates/wave-factory/src/testlog/), since 2026-12-25; look whether the joining of wave 004 covers it.
- `function name () { ... }` with a space before the brackets hides the program inside from the board
  (crates/wellenblick/src/bash.rs), since 2026-12-25; look whether the joining of wave 004 covers it.

## Later


- `wave-factory release` raises the version in `Cargo.toml` alone; the one of the plugin is raised by hand.
- Making the repository public, and the first release: the owner said not yet, 2026-12-24.
- A specification of Wave Factory itself, by a walk through it: the owner wants it later, 2026-12-24.
- No release has gone to the real GitHub yet, only to a local remote with a stand-in for `gh`, since 2026-12-22.
- factory/UPKEEP.md is not fixed for a wave as the build rules are: a change reaches the later checkers only, since 2026-12-25.
- `merge --owner-said` reads the owner's words line by line: a private key without its first line would pass there.
- `git::exclude` could return what it appended, so that undoing a failed protection need not work it out again.
- Very many test devices can overflow the machine hall of the board; programs share a card there, devices do not.
- A project that is renamed while its commands run shows its memory without a folder until they end.
- A cargo of another name is not recognised when the variable CARGO points to yet another one already.
- crates/wellenblick/src/long.rs has a reader of its own for private keys, broader on purpose than the library's.
- The page test "no HTML ever" has a limit of 20 s, which is close on a very busy computer.
- Parts that no test holds, named by the second looks of wave 004: nested quotes in crates/wellenblick/src/quotes.rs, `told` in
  live.rs, `hallChanged` in web/live.js, `is_ours_alone` in crates/wave-factory/src/machine/projects.rs, a first line with shared
  dashes in secrets/keys.rs.

## Waiting for the owner

## To try by hand

- [new] The walk through a finished program, in a project that has no specification yet: does it ask the right things, and not
  too much?
  How: `/wave-factory:spec` in a session of that project
- [new] A program that the project uses has a card on the board, with its wires and the mark "new". Is it the right one, and is
  nothing there that is no program of the project?
  How: start Wellenblick anew for a project whose wave uses such a program, then click the card
- [new] The desk and the locks: does a click tell what the desk did last, and who holds which lock?
  How: the parts "Desk" and "Locks" at the top of the board
- [new] Take a build rule back and put it in force again: does it keep its number and its place?
  How: a bank under "Knowledge", then "Build rules"

## Proposed build rules
