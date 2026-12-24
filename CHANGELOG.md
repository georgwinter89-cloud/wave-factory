# Changelog

## Unreleased

- One memory limit and one queue for all sessions on a computer: the commands of protected projects share a systemd slice, so
  that a build is ended for lack of memory and not Claude Code with its sessions, and their compilers and tests wait for a
  free slot. `wave-factory machine` shows and sets it, `wave-factory machine protect` puts a project under it.
- `doctor` says whether the project is protected, and names what fills `/tmp` where that is memory.
- Every test program of a wave in a protected project leaves a record in the state folder: each test by name, the first lines of
  a failure, the agent and the commit. The output stays as it was.
- Every commit of a wave's agent says in its last line who made it: `Wave-Agent: <label>`.
- docs/formats.md describes the form of the agents' answers, of the records and of the files in `factory/`. The templates say
  how an entry looks, and `doctor` names entries that look different.
- Wellenblick shows more of a wave: each agent's report, how full its context is, who changed which file with the diff, every
  test by name, the project's documents, and who builds or waits on this computer.
- The permissions that `init` proposes keep a question only what the owner decides: a merge into the main branch, a push, a
  publication, `gh`. The longer list before stopped waves many times a day, above all at every long job. In a project that has
  it, take the other rules out of `ask` in `.claude/settings.local.json`.
- The notes in `factory/` keep their form: `wave-factory notes` checks it, `plan` starts no wave beside an entry of another form,
  and the gate is red when the wave wrote one. In a project from before, run `wave-factory notes` and put right what it names.
  Wellenblick shows such an entry as plain text and no longer the whole file.
- A project says in `factory/SPEC.md` how the finished program shall be: points that are fixed or open, and built or not. A lane
  names in `spec` the points it builds, `plan` starts no wave that would build an open one, and `"off": true` takes a lane out of a
  wave without deleting it. A decision in `factory/DECISIONS.md` holds against a point, and the desk brings the point in line. In a
  project from before, `wave-factory init` writes the file.
- Five groups of `factory/OPEN.md` have a meaning, two of them with a form of their own: `To try by hand` and `Proposed build
  rules`. A project that has a group of one of these two names already puts its points into that form or renames the group;
  `wave-factory notes` names them.
- The new skill `spec` records with the owner how the finished program shall be, in a walk through it; `setup` offers it. `plan` asks
  about every open point before a wave builds it. The agents of a lane get its points word for word, and their checkers hold the
  work to each by its number.
- The desk commits what the owner switched in Wellenblick without asking again, sets `built` after a merge, and keeps in
  `factory/OPEN.md` what to try by hand and which build rules are proposed.
- Wellenblick has a settings page for the shared memory, the protected projects and the project's `wave-factory.toml`. It is
  the first thing that Wellenblick writes.
- Wellenblick has switches for what the owner decides: points of `factory/SPEC.md` fixed or open, open points for the next wave or
  later, questions with their answers, what works when they try it, build rules in force or proposed, and the lanes and size of a
  wave that has not started. Each click changes one entry in the file at once, is listed until the desk commits it, and can be
  taken back. The start of a wave, a merge, a release and a push still need the owner's word in the chat.
- Wellenblick sorts the tests by every column and the changed files by folder, name, lines, time and who changed them. It shows
  the file of a test as it was when the test ran, a changed picture before and after, and at a finding who answered it. The large
  view fits a narrow window.
- Wellenblick no longer counts whoever only reads a knowledge file as a writer of it when the reading is done by a Python script or
  when the file is copied.
- `[[program]]` in `wave-factory.toml` names a program that agents use and that is no shared device, such as Blender.
- The record of a test program goes to the project it runs in, also when the session was started for another one.
- The record of a test program says how many tests the program had announced (`total`) and, with one thread, which test ran when a
  signal or an abort ended it (`running`).
- `wave-factory reds rerun` no longer takes a script's own line like `running all tests` for a test program that ran nothing.
- A build rule keeps its number for ever. One that goes back to the proposals leaves a gap and remembers its number there in a line
  `Was: rule 7`; taken up again it gets the number and its place back. Before, the ones behind it were numbered anew.
- All agents of a wave work by the build rules of the wave's base commit, also when the owner switches a rule meanwhile.
  `wave-factory plan` says when the rules in the checkout are others.
- Agents that build or check are told of the project's programs (`[[program]]`). The desk enters those that a wave used, and
  proposes a lens, a step or an area when something seen in the project asks for it.
- The skill `release` commits what the owner switched in Wellenblick before it needs a clean checkout.
- A comment or a block of code that is never closed is named with its line in `factory/OPEN.md`, `BUILD-RULES.md` and `UPKEEP.md`
  as well. `wave-factory plan` starts no wave beside one, so a project from before may have to close it first.
- Two projects of the same name have a number each for the memory they use: `wave-factory machine` puts the folder behind the name,
  and Wellenblick's settings page shows each number at its project.
- `wave-factory release dry` and `release publish` build within the shared memory limit and the queue, as the gate does.
- `wave-factory machine protect` that fails leaves the project as it was: no empty settings file, no folder `.claude`, no line for
  git.
- In a protected project a runner, a wrapper or compiler flags given with `cargo --config` count as they do for cargo alone, and
  a doc test gets the runner of its target.
- A build that is paused (Ctrl-Z) while it is the first in the queue no longer holds up everybody behind it.
- The secret scan knows a private key as a whole and no longer only its first line, and finds one whose first line is missing.
- Wellenblick has a card for every program that the project names, and one for a program that a wave calls often without being
  named. The settings change the list. The desk and the locks open a panel of their own, and `factory/SPEC.md` is on the board.
- Wellenblick shows the running wave beside the one that waits, each with its goal and the full task of its lanes. A rule of
  `BUILD-RULES.md` keeps its number, a proposal says which rule it replaces, and the rules say when they reach the agents.
- Wellenblick says why a project without protection has no tests. A test program that crashed, or that a test ended before the
  others had run, stays red until a complete run got through, and names the test that ran, where that is known.
- Wellenblick's settings keep what somebody else changed in the same list meanwhile, and put only the owner's own change on top.
- Wellenblick lists the changes of one agent, of the desk, or of nobody known, and says so while a picture loads.
- Wellenblick has a machine for each program of the project and for one that a wave calls again and again, and `wellenblick --programs`
  lists the latter. It takes a changed `wave-factory.toml` over without a new start. It shows the goal and the tasks of the wave that is
  being built beside the next one, the desk's own commits among the changes, since when a lock is held, and how far a test
  program got that crashed. Its settings have the programs and say how many jobs `0` means. Notes and pictures open faster.

## 0.1.0

The first version.

- The plugin for Claude Code: the skills setup, plan, wave, accept, release and look, and the workflow `wave` in the sizes
  small, lean and full.
- The program `wave-factory`: project setup, checks of a wave's plan, worktrees, precheck, gate, known red tests, a lock
  for shared test devices, merge, and releases on GitHub.
- A wave that was interrupted goes on with `wave-factory resume`: no agent that had finished starts again.
- The program `wellenblick`: a wave live in the browser, and the replay of earlier ones, in English and German.
