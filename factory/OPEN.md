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
  of date, also ones that are built already, 2026-12-26.
  For agents: the draft is factory/waves/008-drafts/remove.html, and factory/DECISIONS.md says how it behaves ("Points that are out of
  date can be taken out"). Today only git knows the number of a point that is gone (plugin/skills/spec/SKILL.md): somebody has to
  remember it. The skill plan, section 1, has to know the new
  kind of switch. crates/wave-factory/src/notes/change.rs, crates/wave-viewer/src/notes/, web/notes*.js.
- The pictures in the documents are taken by hand, and each change of the page makes them old, since 2026-12-25.
  For agents: docs/images/, from the demo.
- When a wave that was cut off goes on, half-finished work of an agent can be left lying without a word to anybody. Seen in wave 007;
  it was so before, 2026-12-26.
  For agents: `wave-factory resume` gives the note about cut-off work to a lane's first fixer and to `fix IN post` also when no checker
  found anything; that fixer then never starts. `Kept::last_fixer` in crates/wave-factory/src/resume/keep.rs shows how to decide it.
- When several lanes start at the same moment, making the folder of one can fail. Seen once in a test, on a very busy computer,
  2026-12-26.
  For agents: probably `git worktree list` reads a worktree that another call has only half made. `wave-factory worktree` could list
  under the lock that adds, or try again; the row in KNOWN-REDS.md.
- When the desk reads the messages of a wave, the text of an agent looks the same as the program's own lines. So the desk could take an
  agent's words for an instruction of the program. The text shall be marked, as it is for the agents already, 2026-12-26.
  For agents: `talk wait` and `talk show` set the text in by four spaces, as their own line `answer it: ...` is; the hook puts `> `
  before each line already (`block` in crates/wave-factory/src/talk/agent.rs).
- A mistake that shows only with coloured output is found on GitHub and not by the full tests here. Wave 007 nearly brought one along,
  2026-12-26.
  For agents: the gate sets CARGO_TERM_COLOR to never (crates/wave-factory/src/steps/run.rs), .github/workflows/ci.yml to always.
- A project that starts its compiler through a helper program, named by a path that begins in the project, may not build in the shared
  memory limit. Only read in the code, not tried, 2026-12-26.
  For agents: RUSTC_WRAPPER and CARGO_BUILD_RUSTC_WRAPPER with a relative path in crates/wave-factory/src/machine/kept.rs; RUSTC was
  repaired in wave 007.
- Two small parts of the programs are held by no good test; the owner notices nothing of it, 2026-12-26.
  For agents: `is_open` in crates/wave-viewer/src/quotes.rs is held only by a test that runs without an end when it breaks; the condition
  on `fix <ID>` in `Kept::last_fixer` (crates/wave-factory/src/resume/keep.rs) is probably held by none.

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
- Some small places in the code are left to tidy up; the owner notices nothing of them, 2026-12-26.
  For agents: the pattern `pem` in crates/wave-viewer/src/secrets.rs could stand beside those in crates/wave-factory/src/secrets;
  documents.rs there writes paths by hand that shapes.rs has; the records of the demo have no `command`.

## Waiting for the owner

- Shall a release of this project raise the version in the README and in the plugin's own file by itself? Until now you decided that it is
  raised by hand (2026-12-25); a yes replaces that, and only the version in SPEC.md stays by hand. The desk recommends yes, but only
  after the installed programs are renewed: the older ones refuse the settings with the new line, 2026-12-26.
  For agents: into the table `[release]` of wave-factory.toml, tried in a throwaway copy in wave 007:

      more_version_files = ["plugin/.claude-plugin/plugin.json"]
      version_texts = ["README.md"]

  Options: yes | later | no
  Answer (2026-12-26): yes
- A release can raise the version in the install lines of a README by itself. When that README also has an install line for somebody
  else's project with another version, the release stops and asks to leave this README out, so that it is raised by hand. Shall it stay
  so? Passing over foreign versions would also hide an old one of your own that was forgotten. The desk recommends that it stays,
  2026-12-26.
  For agents: `version_texts`, a tag of a third version; crates/wave-factory/src/release/version_text.rs.
  Options: it stays so | pass over foreign versions
  Answer (2026-12-26): it stays so
- Shall the explanations at the head of this file also say that an answer without a date counts? Projects that are set up already
  are told that their explanations are old until somebody renews them. With the next release that happens anyway, because the
  explanations have changed since 0.1.0. So the desk recommends yes, before the next release, 2026-12-26.
  For agents: crates/wave-factory/templates/OPEN.md; `doctor`, line `explanations`.
  Options: yes | no
  Answer (2026-12-26): yes
- Shall the quick check that each agent runs also build the documentation of the code? In wave 007 a broken link in it was found only by
  the full tests after the joining. The check takes a little longer then. The desk recommends yes, 2026-12-26.
  For agents: into wave-factory.toml, as the gate has it:

      [[precheck]]
      name = "documentation"
      run = "RUSTDOCFLAGS='-D warnings' cargo doc --workspace --no-deps --locked"

  Options: yes | later | no
  Answer (2026-12-26): yes

## To try by hand

- [new] The setup in a small project, in a new session: does it ask once, install what is missing, and lead to the first plan?
  How: `/wave-factory:setup`
- [new] The messages in a wave: can you follow what the lanes and the desk wrote to each other in wave 007? There are five messages, one
  of them a question to the desk with its answer.
  How: `! wave-factory talk show --wave 007-smoother-waves`
- [new] The documents before the first wave: can decisions and rules of a project that has had no wave yet be read in the live view?
  How: tell the desk to install the new programs from this project; then `wave-viewer` in a project that is set up and has had no wave,
  and a click on a card on the left
- [new] The words for agents: does the live view show a point in plain words, with the file names folded away below it?
  How: tell the desk to install the new programs from this project; then `wave-viewer` here, a click on `Open points` (German: `Offene
  Punkte`) on the left, then on `For agents` (`Für Agenten`) below a point
- [new] The last fixer in the live view: does the board show an agent of that name at the bottom of lane HT, and a click on it its report?
  How: tell the desk to install the new programs from this project; then `wave-viewer --demo`
- [new] An answer typed by hand without a date: does the live view show it as your answer, and say that it has no date?
  How: tell the desk to install the new programs from this project; then type your real answer to one of the questions above, for example
  `Answer: later`, set in by two spaces, below that question in `factory/OPEN.md`, and open `Open points` (German: `Offene Punkte`) in
  `wave-viewer`. It counts as your answer; to only try it, take the line out again

## Proposed build rules
