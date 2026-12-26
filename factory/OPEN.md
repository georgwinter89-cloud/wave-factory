# Open

What is still to do. The desk keeps it: it takes in what waves leave open and what the owner reports, and removes what is
done. An entry is one bullet below its group, a line `## <group>`: what, since when, and who must decide, in words that the
owner understands. For example: `- The writer drops empty comments, since 2027-03-04, the owner: keep them?`
Files, names and causes stand below it in a line `For agents: <...>`, set in, which Wave Factory Viewer folds away; only a
proposed build rule has none, because all of it is for agents.

These five groups have a meaning, and the owner can switch their points in Wave Factory Viewer. Others may stand beside them.

* `For the next wave` and `Later`: what is to be built.
* `Waiting for the owner`: questions. Below a point there may be the lines `Options: <a> | <b>`, answers to choose from, and
  `Answer (<yyyy-mm-dd>): <text>`, set in.
* `To try by hand`: `- [new] <what to try and what to see>`, then `[works <yyyy-mm-dd>]` or `[fails <yyyy-mm-dd>]`. Below it
  there may be the lines `How: <what to type or click>` and `Says: <the owner's words>`, set in.
* `Proposed build rules`: `- **<core>.** <more>. *Why: ...*`. Nobody follows one before the owner's yes; then it moves into
  `BUILD-RULES.md`. A line `Was: rule <n>` below it, set in, is the number it had there before and gets again; the first
  rule of a group has `Was: rule <n>, first of <group>`.

## For the next wave

- An agent that has asked something, and later has nothing else to do, cannot wait for that answer. It hands in, and the answer comes
  too late. Seen in a trial with the real hook, 2026-12-26.
  For agents: `ask --wait` always asks a new question; a way to wait for the number of an earlier one would close this
  (crates/wave-factory/src/talk/).
- In a full wave, a last look at a finished lane can still find mistakes. Today the agent that joins the lanes repairs them. Another
  agent could do it before the joining, but nobody would check its repair, and the report would have to say so. The owner said later,
  2026-12-25.
  For agents: a last fixer after the second look, in the lane itself instead of at the integrator.
- Two agents that ask each other at the same moment, and both wait, wait their full time of up to nine minutes, 2026-12-26.
  For agents: the hook brings a question only after a tool call has ended; `ask --wait` could end early when a question to the
  asker's own lane arrives.
- When the desk writes open points while it sets up a project, records the specification or plans a wave, its instructions do not remind
  it to put file names below the plain words. Only the head of this file and the instructions for taking in a wave say so,
  2026-12-26.
  For agents: the skills setup, spec and plan in plugin/skills/ do not name the line `For agents:`.
- A project that was set up with an earlier version keeps the old explanations in its notes, and nothing says that there are new ones,
  2026-12-26.
  For agents: the head of factory/OPEN.md, and factory/waves/README.md.
- When somebody types an answer into the file by hand, right below the choices, and leaves out the date, the live view does not take
  it as an answer: it shows it as a part of the last choice, and the question stays open, 2026-12-26.
  For agents: `Answer: yes` below `Options:`; crates/wave-factory/src/notes/body.rs looks for such a line only below `For agents:`.
- The guide does not mention that words for agents are folded away, nor that somebody reads the notes before they are committed,
  2026-12-26.
  For agents: docs/guide.md
- The version of this repository is raised by hand before a release, because the release command does not know the install lines in the
  texts. If it learned them, that step would go, since 2026-12-25.
  For agents: `--tag v<version>` in named texts; `wave-factory release`.
- When the rules on keeping the code simple change during a wave, its later checkers follow the new ones and the earlier ones did not.
  The build rules stay the same for a whole wave, since 2026-12-25.
  For agents: factory/UPKEEP.md is read from the checkout, not from the base commit.
- When the memory protection of a project cannot be set up, Wave Factory takes its changes back. The code for that is more complicated
  than it has to be; the owner notices nothing of it, since 2026-12-25.
  For agents: `git::exclude` could return what it appended.
- Very many test devices do not fit into the machine hall of the live view, since 2026-12-25.
  For agents: programs share a card there, devices do not.
- When cargo runs under another file name, Wave Factory does not recognise it in a rare case, since 2026-12-25.
  For agents: the variable `CARGO` points to yet another cargo already; crates/wave-factory/src/machine/kept/given.rs.
- The viewer finds private keys in its own way, broader on purpose than the rest of the program. So there are two places to look
  after, since 2026-12-25.
  For agents: crates/wave-viewer/src/long.rs, and crates/wave-factory/src/secrets/keys.rs.
- One test of the viewer's page may turn red on a very busy computer, although nothing is wrong, since 2026-12-25.
  For agents: "no HTML ever" in crates/wave-viewer/tests/web/docs.test.mjs has a limit of 20 s.
- Nothing here looks whether a package that we use was withdrawn. Every user would then see a warning when installing, since 2026-12-25.
  For agents: `cargo update` finds such packages; `cargo install --locked` warns.
- Some small parts of the programs were held by no test, as the second looks of wave 004 said. Most of them probably are by now: look
  first which are left, since 2026-12-25.
  For agents: `told` in crates/wave-viewer/src/live.rs is probably left. Tests seem to be there for nested quotes in quotes.rs,
  `hallChanged` in web/live.js, `is_ours_alone` in crates/wave-factory/src/machine/projects.rs and shared dashes in secrets/keys.rs.
- Three places in the code work out for themselves which background job a wait is for. One place should say it, since 2026-12-25.
  For agents: crates/wave-viewer/src/transcript.rs, testlog/bench.rs and web/state.js.
- When one agent runs several tests at the same time, the viewer counts them all for the one in the foreground, since 2026-12-25.
  For agents: a test record does not say which command started it.
- The check of a project could say when its settings name a script that is gone, and how to repair that, since 2026-12-25.
  For agents: `doctor`, leading to `machine unprotect --all`.
- When a repository holds a second, separate project that uses a package of the first, a release leaves the old version in the second
  one's list of packages. Until that is repaired, it is set by hand before the release, since 2026-12-25.
  For agents: a workspace of its own, such as `fuzz/`, and its `Cargo.lock`; docs/config.md says so.
- The plugin has no icon, which a listing in the plugin directory wants, since 2026-12-25.
  For agents: `claude plugin validate` names it.
- Two tests turn red when somebody builds the tests for another kind of Linux, since 2026-12-25.
  For agents: the tests of the queue and the slots name the GNU target; it happens with musl.

## Later

- A specification of Wave Factory itself, by a walk through it: the owner wants it later, 2026-12-24.
- When a project's folder is renamed while its commands run, the list of used memory shows them without a folder until they end, since
  2026-12-25.
- The live view has no gestures for fingers: a tap works, moving and zooming do not. On a phone the hint in the panel speaks of the
  mouse wheel and Esc, and held sideways the head and the replay bar take half of the height, since 2026-12-25.
- The pictures in the documents are taken by hand, and each change of the page makes them old, since 2026-12-25.
  For agents: docs/images/, from the demo.
- The live view shows nothing of the messages that lanes and the desk write to each other during a wave; today only a command does. The
  owner wants a page for them: questions that wait on top, each answer below its question, and on the board a card with a ball that runs
  from one lane to the other. The page also lists which files belong to which lane, which ones lanes share, and which ones the desk
  let a lane edit on the way, 2026-12-26.
  For agents: the draft is factory/waves/008-drafts/messages.html; the messages are in `results/<wave>/talk.jsonl` (docs/formats.md),
  the files in `owned` and `shared` of the wave file.
- While a wave runs, the desk cannot let a lane edit a file that the plan forgot. The lane has to leave it alone, and its tests stay red
  until the lanes are joined. The owner wants the desk to be able to do it, and to see it among the messages; between the lanes the
  rule stays as it is, 2026-12-26.
  For agents: seen in wave 007 with crates/wave-viewer/tests/web/language.test.mjs, message 3 to 5. The paragraph MESSAGES in
  plugin/workflows/wave.js and the words of the hook in crates/wave-factory/src/talk/agent.rs forbid it for every sender; SPEC.md 3.3 and
  4.7, the skill wave. The desk's leave needs a form of its own that only the desk can send, not words in an answer. Proposal: it
  is refused for the desk's files (SPEC.md 4.5) and for a file that another lane owns or has changed; the checkers and the list
  of files behind `integration.scope` learn of it, so that the file does not count as outside the lane's paths.
- In the live view a point can only be switched. The owner wants to take out open points and points of the specification that are out
  of date and shall never be built, 2026-12-26.
  For agents: the draft is factory/waves/008-drafts/remove.html, not yet confirmed by the owner. Proposal: a point that is taken out can
  be brought back until the desk commits it; a built point of SPEC.md asks whether the program shall lose it as well, which makes an
  open point; one that a running wave builds cannot be taken out. The number of a point that is gone is never given again, and today
  only git knows it (plugin/skills/spec/SKILL.md): somebody has to remember it. The skill plan, section 1, has to know the new
  kind of switch. crates/wave-factory/src/notes/change.rs, crates/wave-viewer/src/notes/, web/notes*.js.

## Waiting for the owner

## To try by hand

- [new] The setup in a small project, in a new session: does it ask once, install what is missing, and lead to the first plan?
  How: `/wave-factory:setup`
- [new] The messages in a wave: do agents and the desk reach each other? When it says that the wave has no message, nobody had to ask;
  then try it again with the next wave.
  How: tell the desk to install the new programs and the new plugin from this project; type `! wave-factory permissions --add` and start
  a new session; after the next wave of two or more lanes type `! wave-factory talk show --wave <wave>`
- [new] The documents before the first wave: can decisions and rules of a project that has had no wave yet be read in the live view?
  How: tell the desk to install the new programs from this project; then `wave-viewer` in a project that is set up and has had no wave,
  and a click on a card on the left
- [new] The words for agents: does the live view show a point in plain words, with the file names folded away below it?
  How: tell the desk to install the new programs from this project; then `wave-viewer` here, a click on `Open points` (German: `Offene
  Punkte`) on the left, then on `For agents` (`Für Agenten`) below a point

## Proposed build rules
