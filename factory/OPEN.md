# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, where (file or symptom), since when, and who must
decide. For example: `- The writer drops empty comments (src/writer.rs), since 2027-03-04, the owner: keep them?`

These five groups have a meaning, and the owner can switch their points in the viewer. Others may stand beside them.

* `For the next wave` and `Later`: what is to be built.
* `Waiting for the owner`: questions. Below a point there may be the lines `Options: <a> | <b>`, answers to choose from, and
  `Answer (<yyyy-mm-dd>): <text>`, set in.
* `To try by hand`: `- [new] <what to try and what to see>`, then `[works <yyyy-mm-dd>]` or `[fails <yyyy-mm-dd>]`. Below it
  there may be the lines `How: <what to type or click>` and `Says: <the owner's words>`, set in.
* `Proposed build rules`: `- **<core>.** <more>. *Why: ...*`. Nobody follows one before the owner's yes; then it moves into
  `BUILD-RULES.md`. A line `Was: rule <n>` below it, set in, is the number it had there before and gets again; the first
  rule of a group has `Was: rule <n>, first of <group>`.

## For the next wave

- At the end of a wave an agent that only reads looks at the entries in `factory/`: does each stand in the right file and the right
  group, does it hold one matter, can the owner understand it, is it still open? `wave-factory notes` checks the form alone. What it
  finds goes to the desk, which writes the notes; the skill `accept` asks for it before the wave is finished, 2026-12-25.
- An entry may have a line for the agents, `For agents: <files, names, causes>`: the viewer shows it folded away, so that the owner
  reads the rest alone. Today such words stand in the middle of the text, 2026-12-25.
- The viewer shows decisions, contracts, known reds and rules only after the first wave: `web/documents.js` asks for a document
  through a run, and without one it says "There is no wave here yet". A new project cannot read its own files there, 2026-12-25.

## Later

- `wave-factory release` could raise the version in `--tag v<version>` of named texts as well; until then this repository's version is
  raised by hand.
- A specification of Wave Factory itself, by a walk through it: the owner wants it later, 2026-12-24.
- factory/UPKEEP.md is not fixed for a wave as the build rules are: a change reaches the later checkers only, since 2026-12-25.
- `merge --owner-said` reads the owner's words line by line: a private key without its first line would pass there.
- `git::exclude` could return what it appended, so that undoing a failed protection need not work it out again.
- Very many test devices can overflow the machine hall of the board; programs share a card there, devices do not.
- A project that is renamed while its commands run shows its memory without a folder until they end.
- A cargo of another name is not recognised when the variable CARGO points to yet another one already.
- crates/wave-viewer/src/long.rs has a reader of its own for private keys, broader on purpose than the library's.
- The page test "no HTML ever" has a limit of 20 s, which is close on a very busy computer.
- Parts that no test holds, named by the second looks of wave 004: nested quotes in crates/wave-viewer/src/quotes.rs, `told` in
  live.rs, `hallChanged` in web/live.js, `is_ours_alone` in crates/wave-factory/src/machine/projects.rs, a first line with shared
  dashes in secrets/keys.rs.
- `cargo update` finds withdrawn packages, but nothing here looks for them; `cargo install --locked` then warns every user.
- The board has no gestures for fingers: a tap works, moving and zooming do not. On a phone the hint in the panel speaks of the mouse
  wheel and Esc, and held sideways the head and the replay bar take half of the height, since 2026-12-25.
- One place should say which background run a wait is for. Three readers work it out: crates/wave-viewer/src/transcript.rs,
  testlog/bench.rs and web/state.js.
- A test record does not say which command started it, so runs of one agent at the same time count for the one in the foreground.
- `doctor` could say when a project's settings name a script that is gone, and lead to `machine unprotect --all`.
- After a release, a lock file of a workspace that only depends on a raised package keeps the old version; docs/config.md says so.
- Nothing in the repository takes the pictures of docs/images/ from the demo; each change of the page makes them old.
- The plugin has no icon; `claude plugin validate` names it for a listing in the plugin directory.
- The tests of the queue and the slots name the GNU target, so two of them are red when the tests themselves are built for musl.

## Waiting for the owner

- In a full wave the second look at a lane can still find something. Today that goes to the integrator. Shall a last fixer repair it in
  the lane itself? Nobody would read its commits before the lanes are joined, and the report would have to say so, since 2026-12-25.
  Options: yes | later | no
  Answer (2026-12-25): later

## To try by hand

- [new] The setup in a small project, in a new session: does it ask once, install what is missing, and lead to the first plan?
  How: `/wave-factory:setup`
- [new] The permissions with one line: does a wave run through afterwards without a question, but for merging and pushing?
  How: `! wave-factory permissions --add` in the chat, then a new session and a small wave

## Proposed build rules
