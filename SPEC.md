# Wave Factory: the specification

Wave Factory is an open-source Claude Code plugin plus two Rust programs. It lets one person (the **owner**) build
any Rust project with one long-lived Claude Code session (the **desk**) that plans work and runs **waves**: scripted
runs of parallel agents that build, check, fix and join code. **Wave Factory Viewer** (below: the viewer) shows a wave live as a circuit board.

This file is the contract between everything in this repository. Code and documents follow it; a change to a name, a
path, a flag or a format changes this file in the same commit.

## 1. Principles

1. The owner decides. Nothing reaches the main branch, a release or the public without the owner's yes in the chat.
   There is no setting that turns this off.
2. Agents are stateless. What must hold is in a file they read or in the text the workflow gives them.
3. Results are checked, not trusted: independent checkers, a verdict per finding, a file-scope table computed from
   git, a gate with zero warnings.
4. Nothing of one project leaks into another: every text an agent reads speaks of the project it works on, of Rust in
   general and of nothing else. No war stories, no names of other projects.
5. It starts small. The small size must be useful for a one-person crate on an ordinary subscription.
6. The factory never widens permissions on its own. `permissions` shows the settings it needs, and only the owner's own command,
   `permissions --add`, writes them (3.3). The one line that `machine protect` writes into Claude Code's settings after the
   owner's yes (3.5) allows nothing: it sends the project's commands through a memory limit.
7. Linux and macOS only, and it says so, also when somebody builds it elsewhere (on Linux locks are read from /proc, on macOS through
   libproc). On macOS there is no shared memory limit (3.5), but protection and the queue work. Claude Code only, and it says so.

## 2. Repository

```
.claude-plugin/marketplace.json     the marketplace "wave-factory" with the one plugin ./plugin
plugin/.claude-plugin/plugin.json   name "wave-factory", version = the workspace version
plugin/skills/<name>/SKILL.md       section 5
plugin/workflows/wave.js            section 4, meta.name "wave"; one file, because a workflow script cannot import
plugin/hooks/hooks.json             the hook that brings an agent its messages (4.7); Claude Code finds the file by itself
plugin/scripts/deliver.sh           what the hook runs: it calls `talk deliver` (3.3), without harm when that is missing or old
plugin/scripts/tools.sh             looks for the tools and installs what is missing (section 5, `setup`), in bash, because it runs
                                    before the programs are there (with tools-look.sh, tools-packages.sh)
plugin/tests/wave-mock.mjs          runs wave.js against fake agents: node plugin/tests/wave-mock.mjs (with wave-args.mjs,
                                    wave-texts.mjs, wave-resume.mjs, harness.mjs)
plugin/tests/accepts.mjs            runs the args on its standard input, a real plan's, through wave.js, or a script that
                                    `resume` wrote
plugin/tests/journal.mjs            prints the journal of a full wave, for the program's tests of `resume`
plugin/tests/desk-files.json        what is one of the desk's files (4.5) and what is not; holds program and script together
plugin/tests/files.mjs              versions, links, pictures, skills and templates fit together: node plugin/tests/files.mjs
plugin/tests/tools.mjs              runs tools.sh on computers of stand-ins, without network: node plugin/tests/tools.mjs (with
                                    tools-computer.mjs, tools-path.mjs), and deliver.sh with stand-ins for the program (hook.mjs)
crates/wave-factory/                the program `wave-factory` (section 3) and its library, which the viewer uses for
                                    finding the project, its state, locks, secret patterns, Claude Code's transcripts, the
                                    entries of the notes in factory/ and their changes, the check of a wave file, the two
                                    lines in which libtest sums up, and what all projects on the computer share (3.5)
crates/wave-factory/templates/      what `init` puts into a project (section 6), embedded by build.rs through files.txt
crates/wave-viewer/                 the program `wave-viewer` (section 7); its tests also run both programs together and hold
                                    every command that a text names against the programs' help,
                                    also for what it leaves out
wave-factory.toml AGENTS.md CLAUDE.md factory/   this repository is built with Wave Factory itself
docs/                               guide.md (the whole method), config.md, formats.md (the form of every answer, record and
                                    text), viewer.md, images
docs/pictures.mjs                   takes the pictures in docs/images/ anew from the invented wave, with an installed browser
                                    (with docs/pictures/; tests with stand-ins in docs/pictures.test.mjs, which files.mjs runs)
README.md CONTRIBUTING.md SECURITY.md CHANGELOG.md SPEC.md LICENSE-MIT LICENSE-APACHE .github/workflows/ci.yml
.github/ISSUE_TEMPLATE/ .github/PULL_REQUEST_TEMPLATE.md   the forms on GitHub
```

One Cargo workspace, edition 2024, Rust 1.94 or newer, version 0.2.0, license "MIT OR Apache-2.0", repository
https://github.com/georgwinter89-cloud/wave-factory. Both programs install with
`cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory --tag v<version> wave-factory wave-viewer`: the tag
of the plugin's version, so that a plugin never runs with programs it does not know. The README and docs/ name the workspace version
there.
Everything in the repository is English; only the viewer's page also speaks German.

## 3. The program `wave-factory`

Every command finds the project by walking up to `wave-factory.toml`, but not out of a git repository inside it: that one
needs an `init` of its own. Exit codes: 0 good, 1 red or refused by a check,
2 wrong use or a broken setup. Exceptions: a run stopped by Ctrl-C, Ctrl-\, TERM or a closed terminal ends with 128
and the signal's number, and `device hold`, `shell` and `slot` pass on the end of their command. `machine`, `shell` and `slot`
(3.5) and `check-update` need no project around them. Messages say what is wrong and what to
do next. Prefix of its messages: `factory: `, further lines of the same message are set in by two spaces. The last line of
`precheck`, `gate`, `reds check` and `release dry` starts with `GREEN: ` or `RED: ` instead, also when the check was
refused or stopped in a step. Without such a line it came to no verdict, and the exit code says why: 2, or a stop while it
waited for a lock.

### 3.1 `wave-factory.toml` (committed in the project)

```toml
[project]
name = "my-project"
main = "main"                     # the branch only the owner's yes changes
language = "en"                   # the language the desk speaks with the owner

[wave]
size = "small"                    # default size: small | lean | full
worktrees = "../my-project-wt"    # relative to the project, outside it and not above it; one folder per lane below it
jobs = 0                          # cargo jobs per agent; 0 = a quarter of the cores, at least 2
scout_model = ""                  # empty = the session's model; e.g. "haiku", "sonnet"

[areas.core]                      # who owns what; lanes work in one or more areas
paths = ["crates/core/"]
ports = [20000, 20099]            # optional, never overlapping

[[precheck]]                      # quick, without tests; run by every lane before its report
name = "format"
run = "cargo fmt --all --check"

[[gate.a]]                        # fast tests; the integrator runs part A once after the merge
name = "tests"
run = "cargo test --workspace"

[[gate.b]]                        # optional: slow or timing-sensitive tests; the desk alone, on a quiet machine
name = "end to end"
run = "cargo test --workspace -- --ignored"

[gate]
min_free_gb = 10

[[lens]]                          # optional extra checkers of a full wave
key = "protocol"
text = "Compare with RFC 9110 ..."

[[device]]                        # optional shared test devices, one user at a time
name = "pi"
note = "ssh pi, read AGENTS.md first"

[[program]]                       # optional programs that agents use and nobody has to wait for
name = "Blender"
note = "renders the models"
command = "blender"               # as it is called, by the last part of its path; missing = like `name`, in capitals or not

[release]
version_file = "Cargo.toml"       # .toml: version of [workspace.package] or [package]; .json: "version" at its top level
more_version_files = []           # others with the same version, in the same two forms
version_texts = []                # texts of any ending that name the tag of the version, such as a README
notes = "CHANGELOG.md"            # the section "## <version>" becomes the release's text
artifacts = []                    # globs, made by `build`
build = ""
forbid = []                       # extra regexes for the secret scan
allow = []                        # regexes for lines that are false alarms of the scan
```

Only `[project] name` is required. Unknown keys are errors that name the key. `gate = ...` keys share the table `[gate]`
(`min_free_gb`, `a`, `b`). `wave-factory.toml` lies at the root of the git checkout. docs/config.md explains every key. What
holds for the computer and not for one project stands in `machine.toml` (3.5).

### 3.2 State (never committed)

`${XDG_STATE_HOME:-~/.local/state}/wave-factory/<project name>-<8 hex of FNV-1a 64 of the canonical main checkout path>/`,
the same for every worktree of the project, and open to its owner alone (mode 0700). The main checkout is the folder
that `git worktree list` names first; it is asked in a way that reads no other worktree's entry. The name is the one in the
main checkout's config, and the 8 hex are the first 8 of the hash written with 16 digits.

- `locks/gate.lock`, `locks/device-<name>.lock`, `locks/release.lock` (releases and merges): taken with flock; the
  holder writes the lines `pid=<n>`, `who=<text>`, `since=<unix seconds>`. Whether a lock is held is decided by the
  kernel's lock, never by the file's presence or text. The steps and commands of a run inherit the lock, so a killed run
  leaves nothing stuck, while a process that outlives its run keeps the lock until it ends; whoever waits or asks is
  told its pid.
- `results/<wave>/gate-<a|b>[-N]/run.json` and `run.log`; `results/<wave>/wave.json` (the args the wave ran with,
  written by `wave-factory plan`). `run.json` is written at the start and rewritten after every step (write beside, then
  rename). The first steps of part A are always `known reds` and `notes`. A step that ran as main has it (3.3) is named
  `<name> (as on <main>)`.
- `results/<wave>/tests/<start in unix ms>-<pid>.json`: the **test record** of one test program, written once when it has
  ended. `slot` (3.5) makes it, so there are records only of what a protected project's session runs. It goes to the project
  whose checkout or worktree the program runs in, though the session may have been started for another; where that folder belongs
  to no project with a `wave-factory.toml`, to the one that `WAVE_FACTORY_PROJECT` names. A submodule belongs to the project
  around it. When git cannot read the checkout there is no record, and that is said once. A record has the number of tests that
  the program announced (`total`) and, when a signal or an abort ended the program, the test that ran (`running`), as far as the
  output holds that: with one thread. And it has the time at which the command of Claude Code that the program belongs to was
  started (`command`), when `shell` (3.5) started it; of the command itself it holds nothing. The newest 500 of a wave stay.
- `results/<wave>/talk.jsonl`: the **messages** of the wave's lanes and the desk, one JSON object per line, only ever appended to
  and under a flock. A line that cannot be read is skipped, and `talk show` names it. Beside it, in `talk/`:
  `agent-<agent id>.json`, what the hook has delivered to that agent and which questions held it back, and `read.jsonl`, what was
  printed to whoever waited for it.
- `precheck/<worktree's folder>.log`: the output of the last precheck there. `release/`: build logs and release notes.
- `claude-shell`: the script that Claude Code runs a protected project's commands through (3.5). Beside it `claude-env-made`,
  empty, when `machine protect` had to make the `env` of the project's settings for its entry.

docs/formats.md has the fields of these records, and says when there is a test record and what it leaves out. While `slot` hears
the output of a test program, these rules hold:

- The caller gets every byte as it was written and as soon as it was. Standard error is not touched, except when both lead to
  the same place: then they share one way, which keeps the order of the lines. A terminal is left alone.
- What a program leaves running is not waited for. It finds the output closed, and its next write there usually ends it: a test
  that starts something meant to outlive it has to give it an output of its own.
- When the caller is gone, the program meets a closed pipe, as it would alone. When its output cannot be written for another
  reason, such as a full disk, one line on standard error says so, and a program that ended with 0 counts as 1.
- A record that cannot be written changes neither the output nor the end of the program; one line on standard error says so, once.

Beside these folders lie `projects.json`, the main checkouts where `init`, `plan`, `machine protect` or the viewer has run,
and `machine.lock`, held while that list or `machine.toml` changes. In `talk-runs/<run id>.json` it stands which wave a workflow's
run is, or that it is none, so that `talk deliver` works that out once.

### 3.3 Commands

| Command | What it does |
|---|---|
| `init [--name N]` | sets up a git project, existing or new: writes the files of section 6, makes the folder of the worktrees, names the two forms of `permissions`, offers the protection of 3.5 |
| `doctor [--plugin DIR]` | checks git (2.38 or newer) and whether it knows who makes the commits, cargo, clippy, rustfmt, with `--plugin` whether the plugin in that folder has the program's version, the config, the state folder, the worktrees' folder, the permissions, whether builds stay out of git's way, free space, the shared memory and the slots (3.5), `/tmp` when it is memory and more than 2 GB lie in it, `wave-viewer`, `gh` when a release is configured, the form of the entries in `factory/` (docs/formats.md; at most ten are named, with file and line), whether there is a specification, and whether the explanations in `factory/OPEN.md` and `factory/waves/README.md` are those of this version; one line each, ok or missing, with what to do. 1 when something is missing (only a note: a `wave-viewer` that is missing or of another version, permissions that are missing, decided otherwise or cannot be read, a missing worktrees' folder or `Cargo.toml`, a project that is not protected, a full `/tmp`, no `factory/SPEC.md`, an entry of another form, other explanations, and builds when there are several workspaces), 2 when the config or `machine.toml` is broken |
| `check-update` | asks the public repository once which versions there are, and says whether one is newer than this program, what is new there and how to update. It installs nothing. 0 also when it could not look |
| `permissions [--add] [--unattended]` | shows as JSON what of the permission proposal is missing in the project's `.claude/settings.local.json`; `--add` adds it there |
| `config` | checks `wave-factory.toml`, the expressions of `[release]` too, and says in one line that it is good |
| `config --json` | the whole config with defaults filled in and absolute paths, plus `root` (the main checkout) and `state` (3.2) |
| `plan <wave.json>` | checks a wave before it starts and prints the args for the workflow (4.1) |
| `resume <wave> [--run wf_ID] [--claude-dir DIR]` | writes the script that goes on with a wave whose run stopped (4.6) |
| `worktree add <lane-id> <wave> <from> [--integrator]` | makes a lane's folder `<worktrees>/<wave>-<id>` and its branch; says so when no plan names this lane |
| `worktree list`, `worktree remove <wave>` | shows the lanes' worktrees; removes those of a wave that are merged and hold nothing that would be lost |
| `precheck` | runs `[[precheck]]` in this worktree and counts warnings; a warning is red |
| `gate <a\|b\|all> --wave W` | runs the gate's steps, one gate at a time, and records them |
| `reds [list\|rerun\|overdue\|check]` | the known reds, section 3.4 |
| `notes` | checks the form of the files in `factory/` (docs/formats.md): each entry of another form with file and line, and red then |
| `merge <wave> --owner-said '<text>'` | merges the wave's result into main when its gate is green. Commits on main since the wave began that touch more than `factory/` ask for another gate afterwards |
| `talk ask --to <lane\|IN\|desk> [--wait M] '<text>'` | asks a lane or the desk and prints the question's number; with `--wait` (above 0, at most 9 minutes) it prints the answer, or ends with 1 when none came |
| `talk await <n> [--minutes M]` | waits for the answer to question `n`, which the caller's lane has asked before, and prints it as `ask --wait` does; 9 minutes when none are named |
| `talk answer <n> '<text>'` | answers question `n`: the lane that was asked, or the desk, which may answer each |
| `talk tell --to <lane\|IN\|desk\|all> '<text>'` | says something that wants no answer |
| `talk allow --to <lane> [--re <n>] [--why '<text>'] <file>...` | lets a lane edit files that the plan forgot, until the wave is over; with `--re` it answers question `n` of that lane |
| `talk allowed [--to <lane>]` | what was allowed, in that order: on each line a lane, a tab and a path; nothing when there is nothing |
| `talk show [--open] [--to <lane\|IN\|desk>]` | the messages in order; `--open` only questions without an answer, `--to` only what was sent to that lane, to all or by that lane, and every answer to a question of those |
| `talk wait [--after M]` | ends as soon as something is for the desk, and prints it |
| `talk deliver` | not typed by anybody: the plugin's hook calls it with its JSON on standard input |
| `device hold <name> --who W --minutes M -- <cmd...>` | runs the command while nobody else has the device; waits for it; stops the command when the minutes are over (counted from its start, exit 1) and says that what it started on the device itself may still run. No hold inside a hold; `WAVE_FACTORY_DEVICE` names the device to the command |
| `device status` | one line per device: free, or who holds it, also when only a process of a killed run still does |
| `release dry <version>` | checks and builds a release and prints what publishing would do; sets and sends nothing |
| `release publish <version> --owner-said '<text>'` | the same checks again, then the release itself |
| `machine` | what all projects on this computer share, one line each: the limit, what is used and by which project (with its folder when two have the same name), the slots, who holds one and who waits, the known projects |
| `machine set [--memory-gb N] [--slots N] [--reserve-gb N]` | writes `machine.toml` and gives the limit to a slice that already runs |
| `machine protect <folder>`, `machine unprotect <folder>` | puts a project under the limit, or takes that back |
| `machine unprotect --all` | takes every protected project out; 1 when one is left, or when the list of known projects could not be read |
| `shell <line>`, `slot <program> <args...>` | not typed by anybody: Claude Code calls the one, cargo the other (3.5) |
| `detach --minutes <m> -- <command...>` | macOS only: starts the command in a session of its own, so that it outlives the call that started it, and ends it after the minutes. The counterpart of `setsid` |
| `await <pid> --seconds <n>` | macOS only: waits until the process has ended or the seconds are over. The counterpart of `tail --pid` |

**The desk's alone:** `gate b`, `gate all`, `talk wait`, `talk allow`, `resume`, `merge`, `release`, `init`, `check-update`, `permissions --add`, `machine set`,
`machine protect` and `machine unprotect` refuse when `WAVE_FACTORY_AGENT` is set.
`resume`, `merge`, `release`, `init` and `permissions --add` run only in the main checkout, and so does the gate, with one exception: the worktree that holds the
wave's result, which is the integrator's, or in a small wave the only lane's. There its agent may run `gate a`. Every other
worktree refuses the gate. This guards against mistakes; it is no sandbox, and the documents say so.

**worktree** beside another git: while one makes a worktree, git fails for a moment at whatever reads the entries of all of them,
because a file of the new entry, `.git/worktrees/<name>/commondir`, is there before its line is. Where `wave-factory` lists, adds or
removes worktrees it knows this failure by the file that git names. It waits as long as a program has that file open, says after a
second for which process, also when that one is paused and does not go on by itself, and then asks git again. A worktree that git
has made although a hook of the project failed is not asked for again: the hook's words are the error. When nobody has the file open and it is still empty, a git was killed in
between: that is an error, which names the entry's folder to delete. Any other failure comes through at once. A plain git
command, such as a checker's own `git worktree add`, can still meet that moment; repeating it helps. The viewer never waits: its
answers lack what is not committed yet until that git is done, and after a git that was killed until the entry's folder is deleted.

**init** never changes an existing file; it says what to add there by hand. It derives the areas from the Cargo workspace
and adds `.lane`, `/target/` and `.claude/settings.local.json` to `.git/info/exclude`. `target/` at a worktree's root is
where the agents of a wave build, wherever the Cargo workspace lies (4.5); `worktree add` sets the first two again, for a
clone. With no `Cargo.toml` at the root and one workspace in a folder below it (its `Cargo.toml` known to git or new), areas
and steps are made for that one: `cd <folder> && cargo ...`. Several are named, and the owner adapts the file. To an
`AGENTS.md` that does not name `factory/BUILD-RULES.md`, `init` prints the template's sections on hard rules, commands and
files, filled in. When the explanations of `factory/OPEN.md`, all that stands before its first line `## ...`, or those of
`factory/waves/README.md`, the whole file, are not those of the template, filled in and compared without regard to how the lines
are wrapped, it prints the template's. A git repository is made only when there is none at or above the folder, and never in the home folder; a
repository git cannot read is an error. Nothing is written before the config it would write has passed the program's own
check. Without `--name` the project is called like its folder, with a dash for what a name cannot hold. For the one workspace
`init` also says when git does not ignore its `target/`, or its `Cargo.lock` is missing or not yet known to git: a build
would make a checkout dirty, and the gate refuses that. `doctor` looks at the same, also in a clone, where the lines in
`.git/info/exclude` are missing. Of several workspaces it looks at each, and what it finds is a note, because only the owner
knows which of them a step builds. The main branch is the one that `origin` has when git knows it (`refs/remotes/origin/HEAD`),
else `main`, else `master`, else the one checked out, and then `init` says so.

**doctor** starts no more than each program's `--version` and git, and never uses the network: rustup is told not to fetch a
toolchain. It never shows the name or the address that git has for the commits. A cargo that is there and fails is told apart
from one that is missing, with the first line of its own complaint; clippy and rustfmt, which are asked through it, then get no
line. The line `explanations` compares the same two files in the same way as `init`. It names those that differ, because they are
from an earlier version or because somebody changed them, and names `init`. A file that is missing is no matter of this line, and
one that cannot be read is named in it, too.

**check-update** runs `git ls-remote --tags --refs <repository> 'refs/tags/v*'` for the `repository` of Cargo.toml. No other command
looks for newer versions, and only the skill `plan` calls it.

- Nothing of the user goes along, and nothing waits for them. git runs outside of every repository and reads no settings, no
  `.netrc` and no variable `GIT_*` from outside but `GIT_EXEC_PATH`, `GIT_SSL_CAINFO` and `GIT_SSL_CAPATH`; it may use https alone, and never
  asks for a login. A proxy counts when it stands in the environment. The other side sees the internet address and git's version,
  to which newer ones add the system's name.
- It ends within ten seconds, and stops git with everything git has started. Of the answer it keeps at most 1 MB and
  then reads no further. A tag counts when it is `v` and a version without a pre-release part; no other one is printed.
- A newer version, none, or no answer, with the reason: each is said on standard output and ends with 0, so that no plan stops
  for it. Only Ctrl-C and the like end it otherwise.
- `WAVE_FACTORY_UPDATE_CHECK=off` turns it off: it asks nobody and says so. Empty counts as not set, any other value is a wrong use (2).
- It writes no file and does not remember when it last looked.

**notes**

- A program shows the entries of `factory/` one by one, so their form is held where somebody can still put it right. `plan`
  checks the main checkout as it is, committed or not, and refuses the wave: the desk writes these files.
- Part A of the gate is red for an entry of another form only in a file that the branch has changed since it left main. The
  others stood so before, and a wave's agents may not touch most of them; the gate says how many there are.
- The library reads the entries of `factory/SPEC.md`, `OPEN.md` and `BUILD-RULES.md` with the same reader, and makes the changes
  that a click in the viewer stands for. Every byte outside the entry stays; the result is read again, and when it says
  anything else than what was wanted, or lacks a comment, nothing changes. An entry of another form cannot be changed, and nothing
  can in a file with a comment or a block of code that is never closed: the entry above it would reach to the file's end. In
  `SPEC.md`, `OPEN.md`, `BUILD-RULES.md` and `UPKEEP.md` such a one is itself an entry of another form, named with the line it
  begins in by `notes`, `doctor`, `plan` and the gate.
- A point of `OPEN.md` may have a line `For agents: <files, names, causes>`, set in below it, at most once and not empty, in every
  group but the proposed build rules. The reader gives it apart from the text, a point moves with it, and no change of the owner's
  words touches it.
- An answer that somebody typed into `OPEN.md` without its date, `Answer: <text>`, counts: its date is not known, and the viewer
  says so. A line that only looks like an answer stays in the point's text, below every value. In `SPEC.md` the date is required.
- A point of `SPEC.md` keeps its number for ever, too. The numbers of those that are gone stand in one line `Gone: S9, S12` in front
  of the first area; the reader gives them, and a point that has one of them, or a line of another form, is an entry of another
  form. `plan` says of a lane that builds such a point that it was taken out.
- The library takes a point out of `SPEC.md` and of the groups of `OPEN.md` that the owner switches, but for the proposed rules, with
  all its lines, and puts it back from the text of the last commit: byte for byte when nobody wrote between its neighbours meanwhile.
  A line inside of it that would be lost without belonging to it, a comment above all, refuses this. `docs/formats.md` names the
  exceptions.
- A build rule keeps its number for ever. One that goes back to the proposals leaves a gap, and its proposal remembers the number in
  a line `Was: rule <n>`, with `, first of <group>` behind it when it was the first one of its group. Taken up again it gets the
  number and its old place; when somebody has given the number away meanwhile, it gets a new one. A group that the
  rules do not have is refused, also when the line of a waiting rule before it names it: the rule would else stand in another
  one. A new rule stands last and gets the highest number of all rules and all `Was:` lines plus one. Numbers that go down or
  are there twice are entries of another form.

**The permission proposal** is for `.claude/settings.local.json` of the main checkout, because it names folders of this
computer. `init` makes the folder of the worktrees and says so, because Claude Code passes over a folder in its settings that is
not there; it leaves that when git knows worktrees in the missing folder (see `worktree`). When it cannot make the
folder, it ends there (exit 2) and names the way out: another folder as `[wave] worktrees`, then `init` again. Every command
the workflow tells an agent to type (4.5) is covered by the proposal.

- `permissions` prints what is missing in the file, as it would stand there, and nothing else on standard output; `{}` when
  nothing is. Notes go to standard error. A rule is there when it stands in its list letter by letter, the folder also when it is
  written in another way.
- `permissions --add` adds exactly that at the end of the lists, and makes the file, the folder `.claude` and a list that are not
  there. Every other byte and the file's mode stay; it is replaced as a whole. What `machine protect` refuses is refused here too
  (3.5), and a list that is none or holds something else than texts, with the line. Like `machine protect` it keeps the file out of
  git, says when git tracks it, and leaves nothing behind when it fails. It counts from the next session on.
- What the owner has decided otherwise stays and is not missing, but is named each time: a rule of the proposal in their `deny`,
  one of `allow` in their `ask`, one of `ask` in their `allow`. `doctor` has a note that says how many there are.
- `--unattended`, with both forms, also counts `setsid` (on macOS `wave-factory detach`), the `kill` of a job, `reds rerun` and,
  when the project has a device, `device hold`: for an owner whose mode asks about each of them, and whose wave runs while nobody is there. All but the
  `kill` run any command, so allowing them allows everything.
- It allows git in the worktrees and reading with git in the main checkout, where it also lets checkers make and remove a
  throwaway copy in a folder of their own; `rm -rf` of one such folder; and cargo.
- It keeps a question what the owner decides, and only that: `merge`, `release publish`, `permissions --add`, every form of `git push`, what of
  cargo reaches the public, and `gh`. Claude Code asks about these in every permission mode, also in one that allows
  everything, and a question stops a wave until somebody comes. So nothing that agents do all day may stand there.
- What no rule names is up to the permission mode the owner chose: throwing work away with git, for instance.
- A `*` in a rule fits any text. Two things that would fit an allowed rule are therefore asked about by rules of their own: a
  push with one of the allowed words behind it, and `rm -rf` of a second path or one with `..`.
- It guards against mistakes and is no sandbox: cargo runs code that the agents write.

**plan**

- Checked are the schema, unique ids, a known area for each lane, no owned path in two lanes unless listed in `shared`,
  `after` without a cycle, a free wave name, and `wave-factory.toml` in the base. All errors come at once.
- The points a lane names in `spec` must be in `factory/SPEC.md` of the main checkout and `fixed`: the owner decides an open one
  before a wave builds it. One that is `built` already may be named again.
- A lane that is `off` is left out of the args, the ports, the overlaps and the numbers. Its fields are checked, but its points may
  be open. A lane that is in cannot come after one that is off, and one lane at least is in.
- A name is used when a branch `int/<wave>` or `lane/<id>-<wave>` exists, a merge names it or a gate ran for it. A stored
  plan alone may be replaced.
- Standard output holds the args and nothing else. The table of lanes and the least and greatest number of agents (4.2) go
  to standard error. The args are stored as `results/<wave>/wave.json`.

**worktree**

- The branch is `lane/<id>-<wave>`, with `--integrator` it is `int/<wave>`; the integrator's id is always `IN`. The folder
  gets the file `.lane` with the lines `wave=<wave>` and `id=<id>`, and nothing else.
- Already there with the right branch: `add` says so, exit 0. A branch without its worktree is checked out again with all
  its commits if it comes from `<from>`.
- `remove` names what it leaves and why, and is red then. Files that git ignores keep a worktree too, such as a local
  database or `node_modules/`, but for `target/` and an ignored `Cargo.lock` beside a `Cargo.toml` and `.lane`: git itself
  would delete them without a word. Folders of the agents beside the worktrees (4.5) are no lane's and stay. A branch without
  a commit of its own stays while its wave is not merged: its lane may only just have started.
- When somebody has deleted a folder by hand, `list` says so, `add` sets the lane up again, and `remove` clears git's entry
  and leaves the branch. A folder without its `.git` is named and left alone. While the folder `worktrees` itself is missing,
  perhaps on a disk that is not mounted, nothing is cleared.

**gate**

- `--wave` takes any name of the form in 4.1, also one that was never planned: outside a wave's worktree it only names the
  record.
- In a protected project it runs within the shared limit and queue (3.5), also when it was started by hand, and so do
  `precheck`, `reds rerun`, `release dry` and `release publish`. Part B is for a quiet computer: when somebody holds a slot at
  its start it says who, and goes on.
- It waits for the gate's lock and says for whom. It refuses a dirty worktree, and too little space on the disk of the
  worktree or of the state folder.
- Its steps are told where they run, in variables: `WAVE_FACTORY_GATE` (the state folder), `WAVE_FACTORY_WAVE` and
  `WAVE_FACTORY_GATE_PART` (`a` or `b`). `reds rerun` sets the first alone: its command belongs to whoever called it.
- All steps run even after a red one. Red are also a warning and a worktree the run has changed. What a step leaves
  running is stopped.
- Steps of main's config that this worktree's config has changed, dropped or not yet got (compared by their `run` line) run
  as well, and the last line names them: a wave cannot make its gate green by changing `wave-factory.toml`. What a step
  calls (a script, a cargo alias, a test) is the branch's own; the desk reads what changed there. When a step of main has
  to go, the owner changes it on main first.
- The last line has the record's path. `all` runs every part that has steps; a part without steps is wrong use, not green.

**Gate-green** is a commit when, for every part that has steps, the newest record on that commit is green.

**merge**

- It refuses unless the checkout is clean and on main, and the head of `int/<wave>` (or of the wave's one lane branch) is
  gate-green. The parts of main and of the branch both count, and the records must hold every step that main has now.
- It asks git for the result before it touches the checkout, and refuses on a conflict, or when an untracked file stands
  where the merge puts one, also an ignored one, which git would overwrite.
- Exactly the commit that was checked is merged, with `--no-ff` and without the user's own options for merges. The owner's
  words go into the merge commit, which ends with `Wave: <wave>`: by that line the wave is known as merged. Words with
  something the secret scan or `forbid` knows are refused, here and in `release publish`.
- It names every one of the desk's files (4.5) that the branch changes.
- A merge that fails, is stopped, lacks that line or holds other files than git said before (a hook changed them) is taken
  back. `merge` and `release` wait for each other.

**talk**

- The wave is that of `--wave`, else of `WAVE_FACTORY_WAVE`; its lanes are those of the stored args. The sender is the agent that
  `WAVE_FACTORY_AGENT` names, without it the desk. Only builders, fixers and the integrator send: whoever looks at their work
  judges alone. `show` and `allowed` are open to all. Nobody sends to their own lane.
- A text is one word of the command or comes with `--file <path>`. The space around it is taken away. It is not empty, has at
  most 2000 characters and no control character but the line end. One with something the secret scan or `forbid` knows is refused,
  by the pattern's name. A wave has room for 500 messages. Wherever a message is printed, each line of its text stands behind a
  `> `, and no line of the program's own begins like that: an agent's words cannot pass for words of the factory.
- `allow` writes one line for all its files, or none when it refuses one of them; it names the file and the reason. It takes single files,
  there or not, by their path from the root of the repository. It refuses a path that leads out of the repository, goes through a link,
  names a folder, `.git` or `.lane`, or holds a backtick or a control character; one of the desk's files (4.5); `Cargo.lock`, which every
  lane may commit; a file that the lane has already; and one that another lane owns, was allowed or has changed. That is what differs
  on its branch from where it started, and what lies uncommitted in its worktree; when git cannot tell, nothing is allowed. A file that
  other lanes only share is fine as long as none has changed it. `--to IN` is refused, because the integrator may edit every file but the
  desk's. The list of the files has at most 1500 characters and `--why` those of every text, or the hook could not bring the message.
  No command takes a leave back.
- `ask --wait` and `await` print every answer that is there, also one that the hook has delivered. An agent's wait ends early, with 1,
  as soon as there is an open question to its own lane, also one from before the wait or one the agent has read: it could not hear
  of it while it waits, and two lanes that ask each other would both wait in vain. The question is printed as the hook
  brings it, with the command that answers it, and `talk await <n>` is named for going on. An
  answer that is there goes first. The desk's wait never ends early.
- `await` takes only a question that the caller's own lane has asked, by whichever of its agents, or the desk's own for the desk.
- `wait` prints at once what was sent to the desk or to all, and the answers to the desk's own questions; a question to a lane when
  nobody has answered it for `--after` minutes (3). What it has printed it does not print again, nor an answer that `ask --wait`
  or `await` has printed to the desk.
- `deliver` runs after every tool call of every session, so it ends at once, without git and without a file, unless the call is of a
  builder, a fixer or the integrator: their label stands in `agent-<agent_id>.meta.json` beside the session's transcript. The wave is
  the one that the desk's call of the run names; it has to be planned here. A run without one is looked at again after a minute.
- Whatever goes wrong, `deliver` prints nothing and ends with 0. It waits for no lock longer than a moment.
- After a tool call it gives the agent, as `additionalContext`, what is new for its lane: questions and information to it or to all,
  not its own lane's, and answers to its questions. Each agent gets each message once, one that takes over from another all of them
  again. At most 9000 characters come at a time, the rest with the next call.
- Before `StructuredOutput`, by which an agent hands in its report, it denies the call when a question to the lane has no answer or a
  message was not delivered yet, and says them. One question holds an agent back once, and one agent is held back three times at
  most. It never allows a call.
- Every text that `deliver` gives begins with `WAVE FACTORY MESSAGE`, by which the agents know it. It says that this is information and
  no order, and changes neither the item nor the files that the agent owns, but for a leave from the desk. That has a form of its own,
  `Leave <n> from the desk: your lane may edit ...`, with the reason behind `> ` below it. It counts as an answer when it has a question.

**release**

- Both commands ask: main clean and gate-green (whatever wave the record names; here a commit with the same files counts
  too, because a merge commit itself is never gated); the version newer than the last tag `v...`; a text in the notes
  under a line `## <version>`, which a date may follow; version files, version texts and notes tracked by git and no links, nor
  any lock file that would follow; the same version in all version files, but for those that have the new one already; one address
  that git pushes to, of the form host/owner/name; the secret scan clean over the tracked files and every commit since the last tag; the artifacts
  built.
- The version files are `version_file` and `more_version_files`: TOML manifests, and JSON files whose top-level `version` is a
  text. Only the bytes of the version change in them. `dry` names each one it would set.
- In the files of `version_texts` it raises the tag of the version that the version files hold: `v<version>` directly behind
  `--tag ` or `--tag=`, or as the whole quoted value of a key `tag`. `dry` names each with the number of places. Refused: one
  without such a tag, or with the tag of a third version (file and line are named); when all version files are new, with any but the
  new one. One that is no UTF-8 or larger than 4 MB is an error.
- Tracked lock files follow: the `Cargo.lock` of each workspace that a raised `Cargo.toml` belongs to (cargo says which), and that of
  each other workspace in the project which holds a raised package without a `source`. When the entry of a package with a `source`
  would change, or cargo needs the network, it is refused. One that cannot be read stays, with a note.
- Both print a `note:` for each package of crates.io in the lock file of the project's workspace that was withdrawn (yanked), with its
  version and the `cargo update -p ...` that takes another version of exactly this one. cargo is asked for it, with a stand-in package in the state folder and a time limit. When it cannot
  be found out, or a package comes from another registry, one note says so; without a `Cargo.lock` in git nothing is said. No note refuses a release.
- `publish` then sets the version in all of these files, builds, commits, tags `v<version>`, pushes main and the tag together (`--atomic`, to main's
  remote or `origin`), and runs `gh release create` for the repository it pushed to. When every version file has the version
  already, there is no commit.
- Only what was checked goes out: a commit, or a change to one of these files, that comes while it runs is refused, and so is
  a commit that does not hold the new version.
- The push is rehearsed first (`--dry-run`), so that a missing connection or right, or a hook's no, ends it with nothing sent.
- What fails before the push is through is taken back: the run's own tag, commit and versions, never somebody else's
  change, which is named and stays. A file that cannot be put back keeps none of the others from it, and is named with the
  command that restores it. After the push nothing is taken back, and the command that is left to run is shown.
- When the push itself breaks off without the remote's no, and the remote does not show the tag, nobody knows whether the
  version is out or will be: commit and tag stay, and the commands for both cases are shown.

The owner's words stand in single quotes on the command line, with every `'` in them written as `'\''`. Between double
quotes the shell would run what stands in backticks or `$(...)`.

**Secret scan:** known token shapes (GitHub, AWS, Anthropic, OpenAI, Slack, private-key blocks, `password=`-like assignments
with a real value) and `forbid`. A real value has 8 characters or more, a letter and a digit, no space, and is no
placeholder; one of letters alone is not found. In source code (`.rs`, `.js`, `.py` and the like) it counts only in quotes,
because without them it is an expression; everywhere else, commit messages included, it counts without quotes too, also as
`ENV NAME value` in a Dockerfile and `password value` in a `.netrc`. The name may have an ending like `_PROD`, `_BASE` or a
number. It prints file, line and the pattern's name, never the value. Commits count with their messages, author, committer,
the names of their files and every line they add, merges included; so do the names of the tracked files, and the name and
address git is set to here, because the release's own commit gets them. Lines that `allow` matches are skipped and counted;
`forbid` is not applied to `wave-factory.toml`, which holds it.

A private key is one finding as a whole, from its first line to the `-----END ...-----` that fits. Without an end the lines below
that look like its body belong to it: headers, base64 of 40 characters or more, a shorter last line. Without a first line it is a
finding when at least three lines on end have exactly 64 or 70 characters of base64 and only the shorter last line and PGP's
checksum stand between them and an END line of a private key; the scan then names the first of the full lines, and `allow` counts
for that line and for the last one. Certificates, public keys, lists of hashes and embedded pictures are none.

### 3.4 Known reds

`factory/KNOWN-REDS.md` holds a table: `| test | message | class | owner | first | last | due | state |`; class load, race,
bug or environment; state open or closed; `first` and `last` are dates, `due` is a wave name or a date yyyy-mm-dd; a `|`
inside a cell is written `\|`. A row labels a red; it never turns a red gate green. `reds` alone lists the open rows.
`reds rerun <command...>` runs a command three times while it holds the gate's lock, so that no gate runs beside it: green 3 of 3
means load (exit 0), else real (exit 1). A command that does not start, a cargo that gives up before the first test (the code
does not compile), or a run in which no test ran (ignored ones did not) gives no verdict (exit 2). `reds overdue` lists open
rows past their date or whose wave has a merged result, and is red when there is one. `reds check` holds the table's form
(the gate's part A runs it first, always).

### 3.5 What all projects on a computer share

Several sessions with waves can run on one computer. Without a common limit their builds take its memory, and because every
command lives in the cgroup of the app that started it, the system then ends that app with all its sessions. So the commands
of all **protected** projects share one memory limit, and their compilers and test programs one queue. The kernel holds both;
there is no daemon. Only what is on the owner's list is protected; everything else runs as if this did not exist.

**On macOS** it works as on a Linux without systemd: `machine protect`, `shell`, the slots, the queue, `reserve_gb` and the test
records work. Only the shared memory limit is missing, because it rests on systemd and cgroups: `memory_gb` has no effect, and
`protect` says so. Where the points below differ on macOS, they say so.

**`machine.toml`** in `${XDG_CONFIG_HOME:-~/.config}/wave-factory/`: `memory_gb` (0 or missing: 70 percent of the computer's
memory), `slots` (0 or missing: the number of cores), `reserve_gb` (missing: 2, or a quarter of the computer's memory when that
is less), and a `[[project]]` with `path`, the main checkout, for each protected project. Unknown keys and values that cannot
work are errors, such as a reserve that is not below the limit. `machine set`, `protect` and `unprotect` write the file anew; a
link to it stays one, and a link to something that is not there counts as a broken file. `shell` and `slot` take a broken file
for the defaults, and every project for a protected one; a slice that has a limit then keeps it.

**`shell <line>`** is what `CLAUDE_CODE_SHELL_PREFIX` leads to. It becomes `bash -c <line>` by exec, with the same process
number, streams, descriptors and folder, and so with the same end. Before that, when the project is on the list:

- It moves itself into a scope of its own in the slice `app-wavefactory-<project>.slice`, by a call to the user's systemd.
  That slice lies in `app-wavefactory.slice`, which has the limit (`MemoryMax`, no swap) and lies in `app.slice` beside the
  apps. The first command gives it the limit, and so does the next one after a change of the settings; the slice stays until the
  user logs out. The project's slice has none and is there to be counted. In a command that is in the slice already it does
  nothing. When the limit is reached, the kernel ends one program, not the whole command (`OOMPolicy=continue`; before version
  253 systemd has no such property for a scope, and it is left out). `systemd-oomd`, which acts for the whole computer,
  chooses among single commands, not the slice.
- It sets `RUSTC_WRAPPER` and `CARGO_TARGET_<host>_RUNNER` to two links to this program, `rustc-slot` and `run-slot`, and
  `WAVE_FACTORY_PROJECT` to the main checkout. The links lie in the runtime folder, for each program file in a folder of its
  own (8 hex of its path's hash, as in 3.2), so that another copy cannot turn them. What the two were set to before is kept in
  `WAVE_FACTORY_KEPT_<name>`.
- It sets `WAVE_FACTORY_COMMAND` to the time at which it was called, in unix milliseconds, new for each command and whatever was set
  before. In a project that is not protected it takes the variable away.
- It never stops the line. Without systemd, in a container, with a broken file, the line runs with what is left of the
  protection, and one note on standard error says what is missing: once for each reason, and again when it had worked in
  between. What a compiler has to say, the next `shell` or `machine` says: cargo would keep the compiler's own words and
  repeat them at every later build. systemd gets 2 seconds for an answer; when none comes, no command asks it for the next 30.

The project is the one that `WAVE_FACTORY_PROJECT` names, else the one of the current folder. The list is read at every call,
because a session keeps the prefix it began with.

**`slot <program> <args...>`** waits for a slot and runs the program as its child, with the same streams and in the same group;
signals are passed on, and it ends as the program did, also by a signal. Of a test program it hears the output and keeps a record
(3.2).

- Slots are the files `slot-<n>.lock` in `$XDG_RUNTIME_DIR/wave-factory/` (mode 0700; on macOS, where that variable is not set,
  in the user's own temporary folder, `confstr(_CS_DARWIN_USER_TEMP_DIR)`), taken with flock, with the lines of 3.2 and
  `project=`, `root=` and `what=`. A killed holder frees its slot and takes its program along (on Linux by a parent-death signal,
  on macOS by a small watcher process that ends the program when the holder is gone); what a program leaves running has no slot. Whoever waits stands in a `wait-<unix nanoseconds>.lock` and blocks on `queue.lock`; one that gets that
  lock while an older `wait-` file is held gives it back. So who came first is served first, across projects. One whose cargo is
  gone gives up, and one that is paused (Ctrl-Z) holds up nobody behind it.
- Whoever has `queue.lock` signs it like the other lock files. All who wait share the numbers in `queue.seen`, by which one of
  them, however many they are, looks twice a second whether the signer is paused. Then it removes the file, and everybody lines up
  at a new one within about a second. The paused one keeps its `wait-` file: when it goes on it is served by its number, and a slot
  it was just taking it gives back when it has lost its turn. One that did not sign, as in earlier versions, counts as not
  paused; a waiting one of an earlier version hangs on the removed file until the paused one goes on, and the others pass it.
- A slot is given when one is free and the computer and the slice each have `reserve_gb` of memory free. Without room nothing
  new starts, except when no slot is held. Files that the kernel only keeps in memory count as free. Changed settings count
  within a second, also for those that wait.
- One program always gets on. A test may hold a slot while its own cargo waits for a build folder, and the cargo that has the
  folder waits for a slot. So when none of those that hold a slot has used the processor for 10 seconds, with all they
  started (half a second does not count), the first in the queue starts beside them, whatever the number and the room.
  `standstill.json` keeps what was seen, so that the next one need not wait as long again.
- Compilers wait, also clippy's and those of build scripts that use `RUSTC_WRAPPER`; questions such as `rustc -vV` do not. Test
  programs, benchmarks and doc tests wait; what `cargo run` starts does not. A program that runs in a slot takes no second one,
  whatever it starts (`WAVE_FACTORY_SLOT`).
- A wrapper or a runner that was set, in the environment, in cargo's `config.toml` and what that includes, or with
  `cargo --config`, gets its call inside the slot. For a runner under `cfg(...)` the compiler is asked what holds, with the
  flags that cargo gives it; when it does not answer, the program does not start, because the runner may be there to lock it in.
  A wrapper that a variable names by a path begins at the folder cargo was started in; a bare name is looked for in `PATH`.
  A cargo that a build script starts has the wrapper of the cargo above that script, wherever that was set; only when nothing was
  set for that one do its own settings count.
- What `--config` said is read from the command line of the nearest cargo above, with its aliases, and counts as it does for
  cargo: before the files and the variables, but for `RUSTC_WRAPPER`. When that line cannot be read or a value is not
  understood, the program does not start either; nor does it with a config from a pipe, which only cargo could read. A cargo
  whose file has another name, such as `cargo-1.99`, is known by the variable `CARGO`, or, where that names another cargo, by
  what the file holds; one of the same user with a `--config` whose file cannot be read stops the
  program. Not covered: `cargo run`, whose program takes cargo's place, so that the line is gone (its compilers are covered);
  the `--config` of a subcommand of its own such as `cargo nextest`, which takes cargo's place too; an alias that `--config` itself sets; a cargo of another name, with
  `CARGO` set to yet another one, that runs a script file (`cargo -Zscript <file>`) without a `--config`.
- The target of a test program stands in its path, and that of a doc test on the command line of rustdoc, which starts it. With
  none there it is that of this computer. When a runner is set for any target, a `wave-factory` built for musl asks
  `rustc -vV` which one that is, and keeps the answer as `host-<hash>` in the queue's folder until the login ends.
- On Linux the program gets `oom_score_adj` 800, so that builds are ended before a session's hooks and servers. When the kernel ends it
  while the slice's counter of such ends rises, one line on standard error says that memory was the reason and not the code:
  the shared limit when the slice was at it, else the memory of the whole computer.
- Outside the queue: compilers that nobody calls through cargo's wrapper, such as a C compiler or the ones inside `rustdoc`,
  commands that set the two variables themselves, and tests when `cargo --config` names a runner for exactly this target,
  because cargo then calls that and not ours. The memory limit holds for them all the same.

**`machine protect <folder>`** wants the main checkout of a git project. It writes the script `claude-shell` into the project's
state folder (3.2), sets `env.CLAUDE_CODE_SHELL_PREFIX` in the project's `.claude/settings.local.json` to its path, and puts
the project on the list; when git neither tracks nor ignores the file, it adds a line to `.git/info/exclude`.

- Nothing else in the settings changes, not a byte, nor the file's mode; it is replaced as a whole. A file that is no valid
  JSON, a prefix that is not ours, a key that is there twice, and a link out of the project are refused. It says so when git
  tracks the file. The entry works from the session's next start.
- The project's name becomes part of the script's path. A `wave-factory.toml` without a readable, valid name is therefore
  refused here, while `shell` then calls the project like its folder.
- The script names the project, because a command may start in a worktree elsewhere. When the program is gone, or an older one
  without `shell` has taken its place, it runs `bash -c` itself. Claude Code takes the value apart at its last ` -`: a state
  folder with that in its path is refused.
- When it fails after it began to write, it puts back what was there: the settings file, a folder `.claude` it has made, and the
  line in `.git/info/exclude`. Of a file that somebody else has changed since only our own part goes. The script stays, and the
  project stays known to `machine::projects()`: alone they do nothing.
- `unprotect` takes the project off the list and our own entry out of the file; from then on also a running session's commands
  run free. An `env` that `protect` had to make goes too when nothing else has come into it; one that was there before stays, also
  empty. Which it was, the file `claude-env-made` beside the script says; without the state folder an empty one stays.
- `unprotect --all` does that for every project on the list, and for each known one whose settings still have our entry, such as
  one that `unprotect` could not change and has put on the list of known projects for that. It takes the entries out first and then writes the list once. It goes on when one
  refuses, when its folder is gone, and when the list of known projects cannot be read, and names each with its result. One that
  refuses stays on the list, so that the next call finds it also when the state folder is gone by then; one that was on no list
  is put on the list of known projects, and when that fails, its result says so.
- The entry must be the path of a script and nothing else, because Claude Code starts the servers of a project with it as one
  program. So nothing in it can catch that the script is gone: before the state folder is deleted, every project has to be
  taken out. `unprotect --all` works without that folder too, and also takes out the project it is run in when no list names it, or
  when the list of known projects can be neither read nor written.
- When the script that our entry of this project names is gone or cannot be read and run, `doctor` says so as missing, before all
  else about the shared memory: the file, the script, that no command of Claude Code works here, and the two ways out,
  `machine protect <folder>` and `machine unprotect --all`. Its usual line about the shared memory is left out then,
  and also when the settings file cannot be read: a note says why.

**In the library**, for the viewer: `machine::state()` reads limit, use, kills, the computer's memory, slots, holders and
waiters without a lock and without starting a program; what cannot be read is None and never 0. Each `Share` of the use has the
`id` that the project's part of the slice carries, the project's name, and its main checkout as `root`: None when the part belongs
to no project that is protected or known, or their list cannot be read. `machine::projects()` gives the
protected and the known projects, each with whether cargo or rustc runs for it outside the slice. `machine::protect`,
`unprotect` and `set` do what the commands do, and refuse for an agent; `check` and `may_protect` only try, and write nothing;
`remember` adds a project to the known ones.

For tests: every place follows the XDG variables, and `WAVE_FACTORY_SLICE` gives the slice another name. Not built, on purpose:
other systems than Linux and macOS, a shared memory limit on macOS, a daemon, cargo's jobserver (a killed process would lose its
token), limits for each project, and limits for network and disk.

## 4. The workflow `wave`

Started by the desk with the Workflow tool, name `wave-factory:wave`, or, when the name is not found, by `scriptPath`
`${CLAUDE_PLUGIN_ROOT}/workflows/wave.js` (the skill's text has the real path). One script does the whole wave; it calls
no other workflow. Workflow scripts have no file access, no clock and no randomness: everything comes in `args`.

### 4.1 Arguments (`wave-factory plan` makes them from a wave file with the fields marked *)

```
{ wave*: "001-parser" (lower-case letters, digits, dashes), size*: "small|lean|full", goal*: text,
  base*: full commit (in the wave file any name git knows),
  lanes*: [{ id*: "PA" (2 to 4 capitals or digits, a capital first; IN is the integrator's), title*, areas*: [..],
            owned*: [folders and files, relative to the root; at least one],
            text*: the whole task, after*: null | id of the lane whose finished branch it starts from,
            shared*: [files edited together with other lanes], branch, worktree,
            ports: [[low, high], ..] (those of its areas, may be empty),
            points: [{ id, text }] (from spec*: the points of factory/SPEC.md it builds, ["S2"] in the wave file) }],
  project: { name, main, root, factory: "<root>/factory", language },
  integrator: { id: "IN", branch, worktree } | null (size small: exactly one lane, no integrator),
  scout_model ("" = the session's model), jobs (at least 1), lenses: [{ key, text }], devices: [{ name, note }],
  programs: [{ name, note }] (from [[program]]), has_gate_b, has_build_rules (whether base has factory/BUILD-RULES.md),
  has_upkeep (whether base has factory/UPKEEP.md),
  system ("macos" there, and left out on Linux; the agents are then told `detach` and `await`) }
```

`size`, `after`, `shared` and `spec` may be missing in the wave file; `size` is then the config's. A lane there may also
have `"off": true`: the owner took it out, and it is not in the args. In the args every field is there, empty when there
is nothing to say; only args stored by an earlier version have no `points`, `programs`, `has_build_rules` or `has_upkeep`: no points, no
programs, and both files are read. A point's text has the owner's answer in its
last lines. An owned path that lies in another lane's is an error unless both lanes list it in `shared`; paths are
compared by their parts, so `crates/co` does not hold `crates/core`. `ports` has one range for each area of the lane that
has ports; lanes in the same area share its range out among them.

All paths are absolute except `owned` and `shared`. `branch` is `lane/<id>-<wave>` or `int/<wave>`; `worktree` ends in
`/<wave>-<id>` and does not lie inside the project: the script refuses anything else, because agents write there.
`plugin/tests/args-sample.json` is a full example; the program's tests and the script's both use it.

Three more are optional, and only a wave that goes on after a stop has them (4.6): `have: { "<label>": answer }`,
`lost: ["<label>", ..]`, `notes: { "<label>": text }`.

### 4.2 Sizes

| Size | Per lane | Joining |
|---|---|---|
| small | builder, one checker with all four lenses, a fixer if it found something | none: the lane's branch is the result; the builder runs gate part A after its last commit, a fixer that commits runs it again |
| lean | the same | integrator (runs gate part A; a fixer that commits runs it again), one checker for wiring and integration, fixer |
| full | scout, builder, four checkers (plus the project's lenses), fixer, a second look by each lens that found something, and a last fixer when one of these found something | scout, integrator, the same four checkers, fixer, second looks, then two post checkers (wiring, integration), fixer, second looks |

The project's own lenses run only in a full wave, and check the lanes, not the joining; small and lean waves say in the
log that they leave them out.

How many agents that is, as `plan` tells the owner (an agent that only reads may start twice, a builder, integrator or
fixer once; L is the number of the project's lenses, which check lanes and not the joining):

| Size | Per lane | Joining |
|---|---|---|
| small | 2 to 4 | none |
| lean | 2 to 4 | 4 to 8 |
| full | 6 + L to 21 + 4 L | 10 to 33 |

### 4.3 Behaviour that must hold (the mock test proves each)

- A lane starts as soon as the lane it comes `after` is done, from that lane's head; if that one is not done, it does
  not start and says why.
- A lost read-only agent is started once more, under a label of its own; a second loss is named `unchecked: <lens>` in the
  status, never hidden. A lost builder or fixer is not repeated.
- Checkers never run on a lane whose builder is not done. A finding always gets a verdict by number: fixed, rejected
  (with a reason) or later. A finding the fixer passed over, rejected without a reason, or called fixed without a new
  commit counts as later and stands in `open`.
- **The last fixer.** In a full wave one more fixer, `fix ID last`, works in a lane whose second looks have at least one finding,
  before the lane counts as done. It is a fixer in every respect, gets these findings numbered across the lenses and the first
  fixer's report, and gives verdicts that count by the same rules. There is no further round: nobody in the lane looks at its
  commits, and it is told so, because a repair that is not small and sure is then better left for later. A small or lean wave, the
  integrator's own second looks and those of the post check have none.
- When it is done, the lane's head is its head. When it is lost, not done or names no commit, the lane stays done at the first
  fixer's head, the status says why, every second-look finding stays open whatever it said to them, and `open` and the integrator's
  task name the commit it left, or that there may be some: they are not joined. What such a one asks the owner and other lanes, and
  what it leaves for later, is still handed on, and nothing else of its report. The scouts of the lane that comes after and of the
  integrator read such a lane by its commit, because its worktree may hold what does not count.
- The check of the whole looks at the last fixers' commits: the lens `integration` (and `post`) gets for each lane where there are
  some the command `git log -p <first fixer's head>..<last fixer's head>` and the findings with their verdicts, and hears that no
  checker has seen them. Without an answer of that lens, or without a check of the whole, `open` says per lane that nobody has
  checked its last repairs. Where no lane had a last fixer, no task has a word about them.
- Everybody who works on a lane, its scout too, gets the lane's `points` word for word: the owner decided them, the point
  holds against the item's text and the code, and a contradiction is a question for the owner. Only `factory/DECISIONS.md`
  holds against a point: what the owner decided on the way is the newer word, and the desk brings the point in line
  afterwards. The lens `correctness` (and `all`) checks each by its number, and one that is not met is a finding. The
  integrator, its checkers and everybody in the post check get those of all finished lanes, each once, with the lanes behind
  its number. When several lanes build one point, a lane owes only its own part, and a part whose lane is not finished is
  named as known to be missing. The lens `wiring` (and `post`) follows each from an entry point. A lane without points, or
  args without the field, says nothing about them.
- `done` counts only with a `head` that is a commit (7 to 40 hex digits; white space around it is cut).
- An agent that breaks off with an error (a limit, for example) counts as lost. The status holds the message of a builder,
  integrator or fixer, the log that of every agent. It costs neither the reports and findings of others on the same item nor the other lanes.
- One hand-off per item: the fixer's report tells the state of the branch (summary, test count, warnings, reds, head); its
  lists are added to the builder's. A test that ran again counts with its later result. After a last fixer the state is its, its
  lists are added as well, each entry of `second_look` has `n`, `verdict` and `reason`, and `last_fix: { from, head, why }` names the
  first fixer's head, its own (null when it named none) and why its work does not count (null when it does). The integrator's task
  names the second-look points that are left; the fixed ones it need not repair again.
- The integrator gets every lane's hand-off and the file-scope table, computed from
  `git -c core.quotePath=false diff --no-renames --name-only` (so that a file moved away is listed too, and one with an
  umlaut under its own name) by a read-only helper that sees neither the goal nor an item. A row is a file that two lanes
  changed, one that a lane lists neither in `owned` nor in `shared` (`outside`; never `Cargo.lock`), one of the desk's
  (4.5), or one that the desk allowed a lane that changed it (`allowed`; it is not `outside` then). The same helper runs
  `wave-factory talk allowed` for that; when this fails, the table is made without it and a note says so. Unfinished lanes are left out and named.
- Post checkers run only when the integrator is done and its branch exists, which a second read-only helper asks git; what
  git says the branch stands at counts, not the report. The same helper lists the files the branch changes: each of the
  desk's among them stands in `open`, and so does one the post fixer reports to have changed later. (A small wave has no such helper; the skill `accept` looks for them after every wave.)
  The returned head includes the post fixer's commits.
- A lane's own work can be done while a red it did not cause remains; that red is reported as a row.
- Bad arguments throw at once with the field's name.
- Result: `{ wave, size, done, head, branch, lanes: [handoff...], integration, post, open: [...], for_owner: [...],
  unchecked: [...] }`. `done`: the result branch is ready for the desk's acceptance (small: the lane is done; else: the
  integrator and the post check are done). A lane that is not done does not make the wave undone; it stands in `open`.
  `open`, `for_owner` and `unchecked` are lists of texts that begin with the lane's id, `IN` or `IN post`; `open` holds
  what is not done, findings left for later, second-look points that are not fixed, reds that still stand, changed files of the desk's, and
  change requests nobody took over.

- Builders, fixers and the integrator are told of the messages of the wave (4.7), and nobody else may send any. Messages change
  neither the args nor an agent's answer: what an agent learns there and somebody needs later stands in its report.

### 4.4 Labels (the viewer reads them; do not change one without the other)

`scout ID`, `build ID`, `check ID <lens>`, `fix ID`, `second ID <lens>`, `fix ID last` (a lane's, never `IN`), `scope IN`, `branch <name>`,
`check IN post <lens>`, `fix IN post`, `second IN post <lens>`; a repeat adds ` retry`. Lens keys: `correctness`,
`safety`, `tests`, `upkeep`, `all`, `wiring`, `integration`, `post`, or the project's own (lower-case letters, digits, dashes).
Phases: Scout, Build, Check, Fix (with the second looks and the last fixer) for the lanes; Integrate for all of `IN`; Post for `branch` and `IN post`.

### 4.5 What every agent is told

The two helpers (`scope`, `branch`) are told only their commands and their label. Every other agent: its role, the project's
name, the goal, the lanes with their areas, its item, what to read first (`AGENTS.md`, and the build rules of the wave's base with
`git -C <root> show <base>:factory/BUILD-RULES.md`; the upkeep lens also the base's `factory/UPKEEP.md`, in the same way;
`factory/SPEC.md`, if there is one, `factory/DECISIONS.md` and `factory/CONTRACTS.md` by need), the points of `factory/SPEC.md` that its item builds (4.3), which no agent ever changes, and these rules: a builder
makes its own worktree with `wave-factory worktree add`, and keeps what an interrupted run left there, uncommitted work too;
a scout, a checker and a second look change nothing (what a checker builds goes below `target/`); export
`WAVE_FACTORY_AGENT=<label>` and directly behind it `WAVE_FACTORY_WAVE=<wave>` (the helpers too; `wave-factory permissions`
proposes the permission `export WAVE_FACTORY_AGENT=*`); whoever builds also exports `CARGO_BUILD_JOBS` and
`CARGO_TARGET_DIR=<worktree>/target`; `nice -n 19` for every build and test; targeted tests only, never the gate (except
part A for whoever writes on the branch that is the wave's result: the integrator, its fixers, and the one lane of a small
wave); zero warnings; never skip or weaken a test; stay in your owned files and in what `wave-factory talk allowed --to <id>` lists (checkers are told of it, too,
because a change in any other file is a finding), ask for the rest by a change request; never
change **the desk's files**: `wave-factory.toml`, every `AGENTS.md` and `CLAUDE.md`, everything in a folder `.claude` or
`.cargo`, every `clippy.toml`, `rustfmt.toml`, `rust-toolchain.toml` and `rust-toolchain`, and `BUILD-RULES.md`,
`UPKEEP.md`, `DECISIONS.md`, `SPEC.md`, `OPEN.md` in `factory/` (they steer the gate and every later agent; a change to them is a
question for the owner); no git stash, no push, no merge into main, nothing that drops or rewrites work of others; stop only
processes you started; no network or download unless the item says so (cargo may fetch what `Cargo.lock` names, and the
crates the item names; what it writes into `Cargo.lock` may be committed by every lane and is no row of the file-scope table
by itself); in one line the project's programs and what for, if it has any; a device only under `wave-factory device hold`, a
remote command with a shorter limit of its own; never end the turn while a job of yours runs; a detached job has a time limit and a process group of its own to stop it by; every script,
log, exit file and scratch copy in a folder of the agent's own, made with `mktemp -d -p <the folder of the worktrees>` and
removed again, never in one that agents share, and never run a file there that you did not write (two agents pick the same
obvious file name, and one then runs the other's script); git with `-C <worktree>` in a command without `cd`, because Claude
Code asks a person about the two together; a throwaway copy is made with `git -C <root> worktree add --detach` in that folder
of one's own, with a target folder beside it; commit on your branch, with the message in a file (3.3) and `Wave-Agent: <label>` as its last line, a
git trailer, in merges too (builders, fixers and the integrator; the viewer's log of the changes reads it); the integrator merges
each lane by its own command, whose message `Merge lane/<id>-<wave>` the viewer reads; report reds as rows; the report
claims only what the code does; and the messages of 4.7. A scout, which builds nothing, gets no word about jobs, target folder,
ports, programs, devices, waiting and messages. A command to type stands in backticks; a test holds each of them against the permissions that
`wave-factory permissions` shows (3.3).

**The build rules of a wave are frozen.** All its agents get those of its base commit, also after a stop, because the owner can
switch a rule in the checkout at any time and the later agents would work by other rules than the earlier ones. `plan` compares them
with the file in the main checkout, committed or not, and prints a note when they differ: which rules are new, gone or changed, and
that what lies there holds for this wave only when `base` is a commit that has it. Where the base has no such file (a link counts as
none) `plan` says so, and no agent is told of build rules. `factory/UPKEEP.md` is frozen in the same way for every checker that gets
the lens `upkeep` (or `all`), with the same note about its points; where the base has none, the lens asks its question alone.

### 4.6 Going on after a stop

The Workflow tool's own resume compares the calls in their order. Lanes that run side by side come back in another order, so
agents that had finished would start again. A wave therefore goes on by label.

**The script.** An agent whose label stands in `have` is not started: its answer is taken, if it fits the agent's schema
(further fields do no harm); one that does not fit is named in the log, and the agent starts. A label in `lost` is not started
either and counts as lost. A text in `notes` stands at the end of that agent's task and in no other. An agent that starts is
told what it would have been told in the first run, so a wave cut at any point ends with the same result.

**`wave-factory resume <wave>`** makes these args from the wave's run that changed last among this project's transcripts (found
as in section 7), or from the one `--run` names:

- It reads `subagents/workflows/<run>/journal.jsonl` (lines `started`, `result`, `failed`), the label also from
  `agent-<id>.meta.json`, and the run's args from its record, from the desk's call or from the script that call names. A run
  that itself went on from an earlier one brings that one's answers along; when its script cannot be read any more, it is
  refused. The format is no promise: what is not understood is skipped and counted. A record or journal that is there and
  cannot be read is an error with its path, and no proof that the run has ended. When no run is found, a plain message says
  so and names the stored plan, or, for a name that was never planned, the waves that were (exit 1).
- It looks at every run of the wave, whichever it goes on with. A newer one than the named one that is done ends the matter; of
  any other newer one it says that its answers are not used, but one whose record or journal cannot be read may be done, and
  is an error. A run without any file yet is as old as its folder.
- An answer is taken over when everything it was built upon (the item's steps before it, the lanes the item comes after, all
  lanes for `IN`) had its newest answer before it began; else it is dropped, and its agent starts again. A scout's map is only a
  help and never counts for that. Whoever never answered starts again, except when the work went on without it: then it stays
  `lost`, as it was. The last fixer's place is behind the second looks of its lane. One that a run of an earlier version did not
  have, although a second look had found something, counts as lost when others went on from that lane: it would move what they
  built upon.
- It refuses while a run of the wave may be at work: when its folder changed in the last ten minutes and no record says it
  has ended, or when a process with `WAVE_FACTORY_AGENT` runs in one of the wave's worktrees; it lists these by process
  group, which `kill -- -<group>` stops as a whole. It also refuses a merged wave, a run whose result is done or that ended
  with nobody to start again, and a worktree on another branch.
- What a builder, fixer or integrator without an answer left uncommitted in its worktree becomes one commit, `WIP: <label> of
  wave <wave> was cut off` with the label as its `Wave-Agent`, without hooks and signature; its successor's note names it:
  read it first, an edit may be half done, do not start over. Its successor is the first writer in that worktree that starts in
  the next run. A builder starts when its answer is missing or does not count any more. A fixer, whichever it is, starts for
  sure when a checker whose findings it answers has one, not at all when all of them are over without one or when the work before
  them failed, and perhaps while one is to come; `fix IN` and `fix <ID> last` exist only in a full wave. One that perhaps starts
  gets the note, and the desk is told as well, with folder and commit. When nobody starts, or the work went on without that
  agent, nobody takes over, and the desk is told that with folder and commit.
  A merge or rebase that is half done stays as it is, and the note says so. Uncommitted work of nobody known is named
  and left alone. What would be committed goes through the secret scan (3.3) first: a hit refuses the
  whole command before anything is changed.
- The script is `factory/waves/<wave>.<run>.resume.js`, named after the run it goes on from and readable by its owner alone.
  So a script is only ever written again with the answers of the same run, and it stays the source for the run that began
  with it. It is the plugin's `wave.js`, which the program holds, with the args inside in place of the tool's.
  `.git/info/exclude` keeps it out of git. It has at most 512 KB, the tool's limit: above that the maps of scouts are left
  out, the oldest first and before all others those whose builder has answered (they do not start again, nobody reads their
  map any more); it says which. When that is not enough, it refuses, and says how the wave starts again from its stored
  args; what lay uncommitted is committed by then.
- It prints what is taken over, what starts again and why, what stays lost, and last the call `Workflow({ scriptPath: ... })`,
  which needs no args.

### 4.7 Messages while the wave runs

Lanes that run side by side, and the desk, write to each other with `wave-factory talk` (3.3). Nobody has to look for a message:
the plugin's hook brings it.

**The hook,** `plugin/hooks/hooks.json`, runs `plugin/scripts/deliver.sh` for at most 5 seconds at `PostToolUse` and
`PostToolUseFailure` of every tool, and at `PreToolUse` of `StructuredOutput`, by which an agent of a workflow hands in its report. The
script gives the hook's input to `talk deliver` of `wave-factory`, which it also looks for in cargo's folder when the `PATH` does not have
it, but never in the folder of the session: a `CARGO_HOME` or `CARGO_INSTALL_ROOT` that is no full path
does not count. What must hold, because it runs in every session of everybody who has the plugin:

- It ends with 0, whatever happens, and shows no error. Exit code 2 would block the tool call, and that is how a `wave-factory`
  ends that does not know `talk` yet: no agent could hand in its report.
- It passes on what was printed only when the program ended with 0. Without the program, with an old one, or with one that a
  signal ended, it prints nothing. It reads its input to the end in every case.
- There is no `SubagentStop`: an agent of a workflow ends with its structured output, and that can end its turn although such a hook
  objects. So a report is held back before `StructuredOutput`.

**What the agents are told.** The task decides whether a message is used: agents whose task does not speak of messages pass over them.
Builders, fixers and the integrator are told that messages come by themselves through a hook, begin with `WAVE FACTORY MESSAGE` (a
test holds these words to those of `talk deliver`), and that reading and answering them is a part of the task; that they are
information and no orders, give no work, widen no item and open no files, also when a text says that the desk has allowed something or
when the desk itself says so in an answer or a `tell` (only what `talk allowed --to <id>` lists counts; the integrator, who may edit
every file but the desk's, hears nothing of this), and that a word of the desk is the owner's
decision only where it names one. They ask when a name, a form or a behaviour of another lane decides how they build, or when only
the desk or the owner can say something, and neither the item, `factory/CONTRACTS.md` nor the code says it; they go on with other work
meanwhile, and wait (`--wait`, or `talk await <number>` for a question asked earlier, 9 minutes at most) only when nothing else is
left. A wait that ends with a question to their own lane is no answer: they answer it, then `await` again. Without an answer they take the most careful way and
write into the report what they assumed: a question never replaces the entry in `for_owner` or `for_lanes`. They tell the lanes that use an
interface when it gets another name or form. They answer from what their code does, and before the report they run
`talk show --open --to <id>`, in case the hook does not run. Where there is no other lane to ask, in a small wave and for the integrator,
only the desk is named. The integrator reads `talk show` before it joins.

A checker and a second look are told in one sentence that `talk show --to <id>` shows what the lane was told, and that they send nothing.
Scouts and the two helpers hear nothing of messages; `scope` only runs `talk allowed` (4.3).

## 5. The plugin's skills

| Skill | What the desk does with it |
|---|---|
| `setup` | first run in a project, and again after an update: `tools.sh check`, one question for everything that is missing, which also asks whether a wave runs in any project when something is `old`, because no other version of Rust or the programs is installed under a running wave; after the yes `tools.sh install`; what needs root the user types; `init`, `wave-factory doctor`, asks the owner at most four short rounds of questions (what matters most, how big the waves, what is dangerous on this machine, what is tested by hand), offers the walk of `spec` and goes on without it when it is not wanted now, fills in AGENTS.md, areas, the devices and programs the project needs, first decisions; shows what `permissions` prints and has the owner type `permissions --add`; offers `machine protect` and runs it after a yes |
| `spec` | records with the owner how the finished program shall be, in `factory/SPEC.md`: a draft from what is there (decided is fixed, everything else open), then a walk through the program in the order a user meets it, about twelve questions, each of which may be skipped. Makes no point fixed that the owner did not decide |
| `plan` | turns wishes and open items into a wave: begins with `wave-factory doctor --plugin <folder>`, and with `setup` when a tool other than `gh` is missing or the versions differ; runs `wave-factory check-update` once and tells the owner in one sentence of a newer version, else nothing; reads `factory/SPEC.md` and the code first, takes in what the owner switched in the viewer, asks the owner what only they can decide and every open point the wave would build, cuts lanes that do not touch and names their points, writes the wave file, runs `wave-factory plan`, shows lanes, size and number of agents, asks for the go; enters the programs that the last wave used and proposes at most two settings, like `accept`; reads the file and runs `plan` again after the go, says what differs, and asks again when the wave got bigger; runs `plan` a last time after the commit, and only those args start the wave. Never starts it |
| `wave` | after the owner's go: looks with `wave-factory machine` whether other projects are building and says so, starts the workflow and right after it `wave-factory talk wait` as a background job, whose end wakes the desk: it reads, answers and starts it again until the wave ends; offers the viewer, stays reachable. It answers agents only from what is decided or can be read, and names the source; what nobody decided it asks the owner, and tells the agent at once to take the most careful way; it answers in the place of a lane that is finished, and gives no lane new work or another's files. With `talk allow` it lets a lane edit a file that the plan forgot, when the lane cannot finish without it and nobody else has it, and tells the owner of each. Reads the result in full, with `wave-factory talk show`; after a stop looks for jobs that still run, then goes on with `wave-factory resume`, stops the old waiting job if it still runs, and starts a new one |
| `accept` | begins with `doctor` like `plan`; what the branch changes in the desk's files (4.5), shown and asked about by itself; the gate (part B when there is one), the reds as a table, what is left open, what the owner should try by hand; asks for the merge; `wave-factory merge` with the owner's words; sets `built` in SPEC, updates OPEN (with what to try by hand and proposed rules; what the owner reads first, files, names and causes behind `For agents:`), DECISIONS, KNOWN-REDS; after `wave-factory notes` is green and before the commit, starts one agent that only reads and looks at each new or changed entry and at all of OPEN: right place, one matter, words the owner understands, still open, no contradiction to a decision; puts right what is wording or place, asks the owner about whatever changes or removes an entry, never touches an `Answer` or `Says`, and runs `notes` again (when no agent can be started, the desk goes through the same questions and says so); enters in `wave-factory.toml` the programs of the project that `wave-viewer --programs` names, without a yes of its own, and tells the owner which; proposes in OPEN, at most two at a time, a lens, a step or an area that something seen in this project asks for, and makes the change only after a yes |
| `release` | commits the owner's switches first; dry, shows it, asks, publish |
| `look` | starts `wave-viewer` for this project in the background and gives the address |

Each skill's description says when to use it. The desk speaks the owner's language in plain words, asks before every wave
which size, never derives a standing rule without the owner's yes, never treats a question as an order.

What the owner switches in the viewer (section 7) lies uncommitted in `factory/` of the main checkout. A click is their yes to
exactly this change: `plan`, `wave`, `accept` and `release` look for these lines before they need a clean checkout and commit them by themselves
without another question, on the main branch only, and name each to the owner. Anything else that is uncommitted there is asked
about. Which lines a click can change, the skill `plan` lists in its section 1, and the other skills send the desk there; docs/formats.md, "What a click changes", is the
source of that list, and whoever changes the one changes the other.

## 6. What `init` puts into a project

`wave-factory.toml`, `AGENTS.md` (hard rules, commands, how to report), `CLAUDE.md` (one line, `@AGENTS.md`: the import that
makes Claude Code load that file into every session), `factory/SPEC.md` (how the finished program shall be, without a point at
first), `factory/DECISIONS.md` (dated, the owner's words), `factory/OPEN.md`,
`factory/CONTRACTS.md` (interfaces between areas), `factory/BUILD-RULES.md` (the numbered rules every builder follows, each
with its reason in one general sentence), `factory/UPKEEP.md` (the maintainability lens), `factory/KNOWN-REDS.md`,
`factory/waves/` (wave files). `factory/waves/README.md` says what a wave file is and keeps the folder in git. Templates use
`{{name}}`, `{{main}}`, `{{areas}}`, `{{worktrees}}`, `{{cargo}}` only. `crates/wave-factory/templates/files.txt` lists
`<template file> -> <path in the project>`, one per line; empty lines and lines with `#` at the start do not count.
`{{areas}}` becomes the `[areas.<name>]` tables, one for each package of the Cargo workspace, `{{cargo}}` is `cargo`, or
`cd <folder> && cargo` for a workspace below the root (3.3), written in `wave-factory.toml` as a TOML string needs it; any
other `{{word}}` is an error. Files that exist keep their content, and an existing `wave-factory.toml` gives name, main
branch and worktrees.

## 7. The program `wave-viewer`

`wave-viewer [--project DIR] [--port 8790] [--run wf_ID] [--lang en|de] [--claude-dir DIR]`, or
`wave-viewer --demo [--port N] [--lang en|de]`, or `wave-viewer --programs [--project DIR] [--run wf_ID] [--claude-dir DIR]`, or
`--help`, `--version`; on 127.0.0.1 only, no CDN, no npm, page built into the program. It writes in two places, the settings page and the switches of the project's notes, and the library remembers the project for
the first of them. Everything else only reads. `--port 0` takes a free port; the address is the one line it prints. Exit
2: wrong use, a port in use, a `--project` or `--claude-dir` that is no folder, a `--run` that is no wave of the project,
or a relative `XDG_STATE_HOME`.

- Finds the project, its state folder and its locks, and asks git, with the library of `wave-factory`, so that both always
  mean the same. Only the config is read by code of its own, because it is forgiving: the viewer also works without
  `wave-factory.toml` or with a broken one (defaults, a note on the page; when `forbid` cannot be read, one that says so).
  A change of it holds without a new start: for the next answer, for the live board and for every open page. When it can no
  longer be read, what it said before goes on holding, and a note gives the reason. A new `forbid` hides at once; one that is
  gone goes on hiding for some seconds, because the file may be half written.
  Git is asked about that folder, whatever `GIT_DIR` says. Transcripts: `${CLAUDE_CONFIG_DIR:-~/.claude}/projects/<path with
  every character except ASCII letters and digits as ->/` of the project root and of every parent up to the git root's parent
  that has a folder there; a name over 200 characters is cut there and found by its beginning.
- A run is a wave when its arguments are a wave's (4.1) and one of its agents carries a label of section 4.4. Without such
  arguments all its agents must carry one, and one is a `build` or only scouts have started. A label the journal does not
  name comes from the agent's `agent-<id>.meta.json`. A run in a parent's folder counts only when its arguments or an
  agent's task name this project.
- Wave name, size, goal and lanes come from the stored `wave.json`, else from the arguments the desk started the
  workflow with, else from the labels alone. The task's line `ITEM <ID>: <title>` names what an agent works on.
- A run that goes on after a stop is shown as the same wave. The agents in its `have` that it did not start again stand on
  the board as done from the beginning, those in `lost` as lost, both marked as of an earlier run: they have no times, steps
  or phases here, because these are in the replay of that run.
- Shows: owner, desk, the project's knowledge files as banks (section 6's files, `factory/SPEC.md` among them), the
  wave script, one rack per lane with the agents that size has (a small wave has no empty slots for missing ones), the
  integrator, the gate (from `run.json`), merge and release, locks; machines: compiler, tests, precheck, each `[[device]]`,
  each program, web, files, git. Commands are sorted by the shapes of cargo, git, `wave-factory` and the config's own `run`
  lines. How many tests passed and failed comes from the test records (3.2): each counts for the call whose command started it, or,
  when it does not say that, for the call during which it was written. A record of no such call, as of a run in the background,
  counts by itself, and one of the gate, of a person or of an agent's own script does not count. One in the background that does
  not say its command is taken to be of the newest test run there, and a wait to be for the run whose process it names, when the
  call that began it printed that number alone, else for the newest run not known to be over.
  A script in the background whose command begins only after its call was answered can be taken for the call sent together with
  it: live when that one is in the background, too, and in a replay as well when it may start tests and has no record of its own.
  When that call by its main part only reads, writes, fetches or waits, as an unknown program behind `tail` does, its tests, red
  ones too, are left out unless a record that is there when it is answered shows that the script's command is another one.
  A call without records has what it printed: the summary of cargo-nextest, and a line `test result` whose numbers add up
  to what its own program announced before it (`running N tests`). A line that does not fit is no result, because a test can
  print one itself. A `FAILED` that does not fit still makes the call red, without numbers, as behind `tail` or in an output that
  was cut, unless a program that was announced before it ends with a result of its own afterwards: then a test of it printed it.
- A program is each `[[program]]`, and any other that a wave called at least three times and that is neither an everyday
  command of Linux or the shell, nor a script, nor something of the project itself. It is found behind `nice`, `timeout`,
  `xvfb-run`, `flatpak run` and their like. What a build script or another script starts is not seen. `--programs` lists the
  programs of the second kind in the newest wave, or in that of `--run`, as JSON with their calls, failures, agents and one
  command as an example, and ends.
- No machine is drawn smaller than half its height. When that is still too much for the board, the programs that ran least share
  one card, as few of them as it takes, and when all programs on one card are not enough, the devices do the same.
- The locks of the gate and of every device are shown, the one of releases and merges is not. A lock is free, held or
  unknown; it is unknown when `/proc/locks` (on macOS: the open files of the processes, read through libproc) or its file cannot be read,
  never free. A held one says since when, if its file
  does. In a replay the locks are worked out from the wave's runs, and card, device and panel say the same: the gate's from its
  records and from `reds rerun`, a device's from `device hold`. The panel lists from when to when each was held and says that this
  comes from the runs. A lock that no run of the wave shows is unknown, and so is one after a run whose end nobody wrote down,
  until the next run takes it. Tokens: the run's record once there is
  one, before it the sum of the agents' answers, each answer counted once.
- The head of the page is one line in every window from 1280 pixels up. What does not fit is given up in one order: names are
  cut, with the whole one as the title, then the tokens go, the connection unless it is lost, and the program's own name last.
  Up to 700 pixels the panel lies below the board. The panel of the demo says that its wave is invented.
- Live over Server-Sent Events: the newest wave, which stays on the board for 12 hours after its last change. Replay of any
  past run with a time slider, 1x to 1000x; `#replay=wf_ID&at=<seconds into the wave>` in the address opens one, and the page
  says when it names no wave. No film export. A look that breaks off begins again, and the page says so until the view has
  worked for five minutes. When the server starts again, an open page connects to it by itself and gets everything anew. The list
  of runs in the head names the live wave as long as the page is live, and in a replay the one that is replayed.
- An agent's report is its answer as the workflow's schema has it. One of an earlier run stands in the arguments (`have`); a
  fixer's findings are the answers of its lane's checkers, those of a lane's last fixer the answers of its second looks. When a
  last fixer is not done or names no commit, its verdicts do not count, and what a second look found is shown as left for later.
  An answer in whose shape a field is missing that has always been there, or is of another type, is shown as it is; a field that
  came later is null where an answer lacks it.
- An agent's context is what the model saw and wrote in its latest answer, cache reads included; how full a context can be
  is the median of what Claude Code wrote down when it summed one up (`compactMetadata.preTokens`).
- Changes come from git alone: the commits of the wave's branches since the base, of a merge only what the merge itself
  changed, and what a writer at work has not committed yet. A commit's trailer `Wave-Agent: <label>` names who made it;
  without one it is the lane's writer whose time covers it, else nobody. The desk's own commits belong to them, too: those
  on the main branch from the wave's start until its merge, or without one until its end. The list can be asked for one agent,
  for the desk, or for whom nobody can name. A patch is cut at 200 KB, an answer at 2 MB, and
  what git could not tell counts as cut too. A binary file and one that is taken for a file of secrets have no patch. Each
  file has the time of its latest change.
- A changed picture (PNG, JPEG, GIF, WebP, AVIF, BMP, SVG) is shown before and after, at most 20 MB of each. Its first bytes
  say what it is, not its name. An SVG is searched for what is to stay hidden, so it has at most 1 MB, and all of one answer
  2 MB; one that holds something to hide is not sent, and every other with a policy under which it can run and load nothing.
  Of a file that Git LFS keeps elsewhere only the size is told; nothing is fetched. The server remembers which picture belongs
  to an address of the list, for up to 4,000 of them, and answers one of these without reading the wave again. When more come,
  the earlier ones are forgotten and looked up again.
- Messages come from `results/<wave>/talk.jsonl` (3.2), the first 16 MiB and 500 messages of it. A line that is broken or of an
  unknown kind, or that `wave-factory` would not count as a message, is skipped and counted, also in the note above the board,
  where a record that cannot be read at all counts as one line; one that is still being written is read at the next look. Each
  is an event of the board (`who` is `talk`), live and in a replay, so a replay shows what had been said by then. A card below
  the lanes says how many there are and, while the wave runs, who waits for an answer, from whom and since when; of several,
  how many and the one that waits longest. It is there in every wave and takes no place from the lanes. A ball runs from the
  sender's rack over the card to the receiver's, for `all` to each other lane; the desk is the part `desk`.
- The page of messages has two tabs. The first has the waiting questions on top, then the course, the newest first, each answer
  below its question; one whose question is missing stands alone and says so. The second has for each lane the files that the
  stored plan gives it (`owned`, `shared`), those a leave (`allow`) names, and which of them the lane's commits changed; below
  them what a lane changed that is none of these, without `Cargo.lock`. Without a plan, or when the record cannot be read, it
  says that this is not known; when only a part of the record is missing, that a leave may be among it. `GET /api/messages`
  answers with the second and with what the record lacks (`missing`, `unreadable`, `skipped`, `more`), at most 500 entries in a
  list. A message's text goes into the page as text, words in backticks as code; no link in it becomes one. The page only reads.
- Tests come from the records in `results/<wave>/tests/` (3.2), each test once with its latest outcome. A test program
  has a row of its own when its tests are only counted, or when it ended early once: it is red then, whatever its exit code,
  because an announced test has no result. The first later run that got through makes up for it, also one with red tests, which
  stand under their own names: it ran the whole program, or tells of as many tests as the others had announced. Where the
  announced number is unknown it has to tell of more than they did, or of as many without having been given arguments. Each run
  says how many tests its program had announced, which ones ran when it was ended, and whether it got through: the outcomes add
  up to the announced number, or it was started with `--bench` and ended with exit code 0 or 101, because no sum counts the
  benchmarks. Without the announced number that is unknown. The answer also says whether the project is protected (3.5),
  because only then there are records of every test program. A
  record of another format or a broken one is skipped and counted.
- A test's file is shown as the commit of its newest run has it, with git alone; nothing is built or run. The crate comes from the
  manifests of that commit, the program from the manifest or from cargo's own places, the function from the modules that the
  test's name goes through; rustdoc writes file and line into the name of a doc test. A test that a macro makes, or that is not
  found, gives the program's own file without a line; where several places fit, each is shown, five at most. When the run had
  uncommitted changes the page says so, and when its commit is gone the main branch answers. A name from the page only
  chooses among the records.
- Documents are the banks' files and the specification from the project's own checkout, at most 1 MB of each:
  `factory/SPEC.md`, or the `SPEC.md` at the project's root when there is no such file; the page says when the rest is left
  out. The page names one by a key. Without a run `/api/document` answers from the same checkout, by the same list and with the same
  care, so that a project can read them before its first wave; only the plan needs a wave, and a run that does not exist is a 404.
  What a point of `OPEN.md` says behind `For agents:` is folded away in every group, and stays open once the owner opened it. No path
  from the page is opened: one that names a change is compared with those git gave.
- This computer (3.5): the shared limit, what the projects use of it, who holds a slot and who waits, looked at every two
  seconds and sent when something changed. Other projects are named by their name, on the settings page also by their folder.
- The settings page changes the values of machine.toml, which projects are protected (3.5, with all that `machine protect`
  writes), and in `wave-factory.toml` the size, the scouts' model, jobs, the gate's free space, the steps of precheck and
  gate, the devices and the programs. It says how many jobs `jobs = 0` means here. A program's `command` is not on the page:
  one of the same name that is sent without it keeps it, and an empty one removes it. When somebody else has changed a list
  meanwhile, only what the owner changed in it is put on top, field by field; a list that is hidden for a while is put on top of
  the next state that shows it. Nothing there names the owner's yes to a merge or a release. Everything sent is checked before
  anything is written; a step that fails takes back the ones before it. In `wave-factory.toml` every other byte stays, and
  `wave-factory`'s own reader must accept the result; the change is not committed, and the answer says so. What the library
  says about a change is passed on. A value that redaction would touch is locked: neither shown nor written.
- Settings are saved only for a request that names this page as its one Origin, comes from a program of the same user, is
  JSON and has at most 64 KB; 409 when a file has changed since the page read it, 422 with every wrong value, 500 when
  writing failed and the steps before it were taken back. Started by an agent (`WAVE_FACTORY_AGENT`), with a file that cannot
  be written, or one of the two or the list of known projects that cannot be read, it saves nothing and answers 403 with the
  reason. A project whose shown folder is also another's, because `forbid` hides both names, is protected and unprotected
  only by the command.
- The switches change `factory/SPEC.md`, `factory/OPEN.md`, `factory/BUILD-RULES.md` and the file of the newest wave that has not
  started (no branch, no gate, not merged), always those of the main checkout: a point fixed or open, with the owner's answer to
  a question; a point for the next wave or for later; an answer to a point that waits for the owner; what the owner saw when
  trying something; a rule in force or proposed; a lane in or out, with those that build on it; the wave's size; a point of
  `SPEC.md` or `OPEN.md` taken out, or brought back as the last commit has it. What needs
  the owner's yes has no switch: the start of a wave, a merge, a release, a push. The rules of a wave are those of its base, so
  the page of the rules says while a wave is being built that a click holds from the next one on. The page of plans has the
  goal, the lanes and their texts of the wave that is being built and of the next one.
- The answer about the notes is kept until one of its files, the checked out commit or a branch changes; a question without a
  change starts no git. Where git keeps its branches in a way of which this program does not know the files, git is asked each time.
- A click is applied to the file as it is at that moment. The entry is found by a hash of its own text, so that a change elsewhere
  in the file stays and does not refuse the click; an entry that was changed, or that is there twice, does (409). Right before
  the file is replaced it must still say what was read, else the click is applied anew, five times at most. A rule that moves
  changes two files, both or none. A link stays a link, the mode stays, and a link that leads out of the project is not followed.
- A point is taken out only when the last commit can give it back: one that the commit does not have is refused, one whose text is
  there twice too, and at one that was changed since then the click has to say that the owner knows what is lost. Of a built point
  it has to say whether the program shall lose it as well: then `OPEN.md` first gets an open point that says so, in the language
  of the project, and `SPEC.md` loses the point after that. Bringing it back takes that open point out again, unless somebody
  changed or committed it, or it can no longer be read as one: then the answer says that it stays. So a built point whose
  words or answer differ from the commit does not leave the program this way, and while `OPEN.md` cannot be read no point of
  `SPEC.md` comes back. A point that a wave builds which has begun and is not merged is refused, whichever of several that is,
  and every point of `SPEC.md` is while nobody can tell what such a wave builds. The page shows the same with bins that are
  off.
- A text of the owner that the secret scan or `forbid` knows is refused, because these files are committed. An entry with
  something hidden can still be switched, but the page offers no way back to a text that it cannot show whole: the last
  commit has it. The same refusals as for settings: another page or user, an agent, a file that cannot be written.
- "Your changes" is what differs from the last commit in the values that a switch can change, each with its way back; nothing
  is kept in the viewer, and the desk's commit empties it. Without a commit it is empty.
- `--demo` plays an invented full wave of three lanes in a loop, through the same events as a replay, with reports, changes,
  tests, documents, notes with the wave of the replay and one that has not started, and a computer of its own. It has a program of
  the config and one that the wave calls again and again, a device that one of its agents holds for a while, and a test program that
  crashed. It reads no project and no transcripts; what is saved or switched there changes the demo only, in memory.
- Language: `--lang`, else the page's switch (kept in localStorage), else the browser's, else English. The server sends
  events with a key and values; every visible word is in `web/lang/`, for each language in three files (`en.js`,
  `en-notes.js`, the switches' words, and `en-messages.js`, and the same for `de`); a test holds both languages to the same keys.
- Redaction of secrets and of what `forbid` matches before anything leaves the program: everything the secret scan (3.3)
  finds and more shapes, because a command line writes a secret in more ways than a file (values never shown); above an END
  line and below a BEGIN line, of whatever block, every line that may be one of a key goes, however short; of a file or
  command that touches secrets, no output at all. A name like `x.key` is taken for such a file unless the text shows a field
  of source code: a search for it, a numbered line of another file, an assignment, a comparison or a call.
- Answers only requests whose Host is `127.0.0.1` or `localhost` with its port, and its data only to its own page, not to
  other sites; reads transcripts for one request at a time; a Content-Security-Policy allows only its own files;
  whatever comes from a transcript is shown as text, never as HTML.
- Transcripts are not a promised format: a line that is broken, or a message of unknown shape, is skipped and counted,
  and the page says so; kinds of records that are no messages are passed over. It never crashes.
