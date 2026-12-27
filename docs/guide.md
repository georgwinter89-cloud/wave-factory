# The guide: building a Rust project in waves

This is the whole method: who does what, what happens in a wave and why, and what to do when something goes wrong.
[config.md](config.md) explains the settings, [viewer.md](viewer.md) the live view, [formats.md](formats.md) the form of every file,
and [SPEC.md](../SPEC.md) holds every name exactly.

In a hurry? Read chapters 1 to 3 before your first wave, chapter 11 before your second, and chapter 13 when something is wrong.

1. [The idea](#1-the-idea)
2. [The desk](#2-the-desk)
3. [Waves and their sizes](#3-waves-and-their-sizes)
4. [Lanes](#4-lanes)
5. [Lenses, findings, verdicts](#5-lenses-findings-verdicts)
6. [The integration](#6-the-integration)
7. [The gate](#7-the-gate)
8. [Known reds](#8-known-reds)
9. [Shared devices](#9-shared-devices)
10. [Merge and release](#10-merge-and-release)
11. [Planning well](#11-planning-well)
12. [Lessons](#12-lessons)
13. [When something goes wrong](#13-when-something-goes-wrong)
14. [Several projects at once](#14-several-projects-at-once)

## 1. The idea

One AI agent with a long task forgets, repeats itself, and checks its own work with the same blind spots it wrote it with.
Several agents at once are faster and see more, but they step on each other, and each tells you that all is well.

Wave Factory answers with four habits:

- **Everything that must hold is in a file.** An agent knows nothing of yesterday. Decisions, rules and open work are in
  the folder `factory/` of your project, and every agent reads the same ones.
- **Parallel work has fences.** Each builder has its own git worktree, branch, build folder, files and ports. What it needs
  from somebody else's files it asks for in writing.
- **Results are checked, not believed.** Other agents read the work with one question each. Every finding gets an answer.
  Which files changed comes from git, not from a report. Tests decide.
- **You decide.** What gets built, when a wave starts, what is merged, what becomes public.

The people and things in it:

| | |
|---|---|
| **owner** | you |
| **desk** | the Claude Code session you talk to; it plans, starts waves and takes in their work |
| **wave** | one run of agents that builds one or more pieces of work and joins them |
| **lane** | one of these pieces, with its own worktree, branch and files |
| **worktree** | a second folder of the same git repository with another branch in it, so that lanes do not get in each other's way |
| **area** | a part of the code base that a lane may own, listed in `wave-factory.toml` |
| **lens** | the one question a checker asks |
| **finding** | something a checker found wrong; it always gets an answer, the **verdict** |
| **gate** | the full test run: part A fast, part B slow |
| **red** | a test or a step that fails |

## 2. The desk

The desk is an ordinary Claude Code session in your project's folder. Its skills tell it what to do:

| Skill | When |
|---|---|
| `/wave-factory:setup` | once per project, and after an update |
| `/wave-factory:spec` | you want to say how the finished program shall be |
| `/wave-factory:plan` | you want something built |
| `/wave-factory:wave` | you said go |
| `/wave-factory:look` | you want to watch |
| `/wave-factory:accept` | a wave is finished |
| `/wave-factory:release` | you want a new version |

You do not have to type them: saying what you want is enough.

What you can expect of it: it asks before each wave and which size; it asks before it merges or publishes; it answers a
question without taking it as an order; it proposes rules and writes them down only after your yes; it tells you about reds
and open points instead of smoothing them over.

It also notices when the project has outgrown its settings: a checker of its own when mistakes of one kind came up in several
lanes, a step of the gate for what broke unnoticed, an area for a new folder. That changes how work is done and checked, so it stands
in `factory/OPEN.md` under `Waiting for the owner`, with what the desk saw, and waits for your yes. There are never more than two at a
time, and what you said no to does not come again.

When you plan a wave it also looks whether there is a newer version of Wave Factory, with `wave-factory check-update`, and tells you in
one sentence. It never updates by itself. The variable `WAVE_FACTORY_UPDATE_CHECK=off` turns the look off; what it asks and where, the
[README](../README.md#what-it-does-not-do) says.

**Its memory is the folder `factory/`,** not the conversation. A new session that reads it knows what the old one knew.

| File | What it holds |
|---|---|
| `SPEC.md` | the overview: how the finished program shall be, point by point, decided or not, built or not |
| `DECISIONS.md` | what you decided, with the date. What is not there gets asked, not assumed |
| `OPEN.md` | what is still to do; fed by waves and by you, and done things leave it |
| `CONTRACTS.md` | the interfaces between areas, so that lanes can build against them at the same time |
| `BUILD-RULES.md` | rules every builder follows, each with its reason |
| `UPKEEP.md` | what the upkeep lens looks for |
| `KNOWN-REDS.md` | tests that are red for a known reason |
| `waves/` | one file per wave |

In `OPEN.md` you read first: each point says in plain words what it is about and what you have to decide or try. What only
agents need, files, names and causes, stands below that behind `For agents:`. In Wave Factory Viewer these words are folded away,
and a click opens them. At the end of a wave, before the desk commits its notes, an agent that only reads goes through them: is
each in the right place, is it one matter, do you understand it, is it still open?

Keep them short. They hold what is true today; what no longer holds is deleted, because git remembers it. Every line in
`AGENTS.md` and `BUILD-RULES.md` is read by every agent of every wave, so each has to earn its place.

### How the finished program shall be

An agent that does not know what you want guesses, and a guess looks like a decision once it is built. So a project says in
`factory/SPEC.md` how the finished program shall be, as somebody who uses it would say it:

```markdown
## The pages
- S1 [fixed, built] The program writes one page for each file.
- S2 [open] Without a setting the pages go into the folder `site`.
- S3 [fixed] What happens when the target folder has files already?
  Answer (2027-03-04): it asks, and with --force it does not.
```

- **fixed:** you decided it. Agents build exactly that, and their checkers go through the points by number.
- **open:** nobody has decided it. It is a proposal, or a question when it ends with `?`. You are asked before a wave builds it,
  and `wave-factory plan` starts no wave that would build an open point.
- **built:** the main branch has it. The desk sets this after a merge. It says nothing about the other two: what is built can be
  open again when you change your mind.

The specification is the overview, not a contract with yourself. Much is decided only on the way, and that goes into
`factory/DECISIONS.md`. **What you decide on the way holds against the specification:** agents follow the decision, and the desk
brings the point in line and tells you which one says what now.

**The walk.** `/wave-factory:spec` goes through the finished program with you, in the order in which a user meets it: starting
it, the first thing they see, the main thing they do, when something goes wrong, settings, ending it, coming back the next day.
At each station the desk says what it knows and asks a few questions, about twelve in all. For a program that exists already it
first writes a draft from what is there, and asks only about the gaps. You may skip every question; it stays open until a wave
needs the answer. The details of a part come when the wave for it is planned. The setup offers the walk, and you can take it
later or again.

A `SPEC.md` at the root of your project is a file of your own, and nothing here touches it.

### Deciding with a click

What you would else have to type to the desk, you can switch in Wave Factory Viewer (`/wave-factory:look`), in the project's documents
([a picture](viewer.md#switches)):

- a point of the specification, fixed or open, and the answer to a question;
- what is still to do: for the next wave, or later;
- a point of either, or one to try by hand, that is out of date: it goes, and comes back until the desk has committed that;
- what you tried by hand: it works, or it does not, and what happens instead;
- a build rule: only proposed, or in force;
- the lanes of a wave that has not started, in or out, and its size.

A click changes the file in your main checkout at once. It is your yes to exactly this change, so the desk commits it without
asking again, and names each one to you. Starting a wave, a merge, a push and a release have no switch: for these you say yes in
the chat, and when a click made a wave bigger than the one you said yes to, the desk asks again. A wave that runs builds the
points as they were at its start, and works by the build rules of the commit it started from; a change holds from the next one
on. The same goes for what the upkeep lens looks for. `wave-factory plan` says when the rules or `UPKEEP.md` in your checkout are not
those of that commit.

A build rule keeps its number for ever. When you take one back, the others stay as they are and a gap stays; its proposal remembers the
number in a line `Was: rule 7`, and when you put it in force again it stands where it stood. The number in the file counts: some
Markdown viewers count a list with a gap on by themselves.

## 3. Waves and their sizes

```
        you: yes
           |
   +-------v--------+     +--------------+
   | lane PA        |     | lane FE      |      each in its own worktree
   | scout          |     | scout        |      (full)
   | builder        |     | builder      |
   | checker(s)     |     | checker(s)   |
   | fixer          |     | fixer        |
   | second look    |     | second look  |      (full)
   | last fixer     |     | last fixer   |      (full)
   +-------+--------+     +------+-------+
           +----------+----------+
              +-------v--------+
              | integrator     |                 joins the branches, part A of the gate
              | check, fix     |                 (lean and full)
              | the whole:     |
              | wiring and     |
              | integration    |
              +-------+--------+
                      |
        the desk: gate, report, question
                      |
                  you: yes  -->  main branch
```

| Size | Each lane | Joining | Agents for n lanes |
|---|---|---|---|
| **small** | builder, one checker with all four lenses, a fixer if something was found | none; exactly one lane | 2 to 4 |
| **lean** | the same | an integrator, one checker of the whole, a fixer | 2n+4 to 4n+8 |
| **full** | scout, builder, four checkers, fixer, a second look, a last fixer if that found something | the same crew for the joined work without a last fixer, then two checkers of the whole, a fixer, second looks | 6n+10 to 21n+33 |

The first number is a wave in which no check finds anything. The second needs every check to find something and every agent
that only reads to be lost once and started again. A lens of your own adds one to four agents per lane. `wave-factory plan`
prints the numbers for your wave.

**Which one?** Small for one piece of work, and until you know the method. Lean when two or more pieces do not touch. Full
when a mistake would be expensive: data, money, security, a public interface. The price is real. Every agent reads the
rules and the code anew, and a full wave can use a large part of a week's limits. With API access you pay for its tokens.

Claude Code has a say of its own. Depending on its permission mode it asks once more before it starts the workflow, and it warns
of a large workflow, as a rule when more than 25 agents are planned. It only warns: nothing is stopped. It runs at most 16 agents at the same time,
and fewer on a computer with few cores, so in a large wave some wait for others.

The workflow itself, `plugin/workflows/wave.js`, is an ordinary script. It has no judgement: it decides who runs when, with
which text, and what counts as done.

## 4. Lanes

A lane is one piece of work that one builder can finish and test. Its id is two to four capitals or digits (`PA`, `FE`);
its branch is `lane/<id>-<wave>`, its folder `<wave>-<id>` below `worktrees`.

**Its files.** `owned` lists the folders and files that only this lane edits. `shared` lists files several lanes touch with
small edits, such as the root `Cargo.toml`. `Cargo.lock` need not be listed: every lane commits what cargo writes there. For
everything else the builder writes a **change request** into its report: which lane, which file, what it needs. The
integrator carries it out.

**A file that the plan forgot.** Now and then a lane cannot finish without a file that no lane has. Then the desk can let it edit
that file while the wave runs: `wave-factory talk allow --to <lane> <file>`. It takes single files only, never one that another lane
owns, was allowed or has changed, and never one of the desk's files below. What it has allowed holds until the wave is over, stands
among the messages of the wave, and the desk tells you of it.

**The desk's files.** `wave-factory.toml`, `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.cargo/`, `clippy.toml`, `rustfmt.toml`,
`rust-toolchain`, `rust-toolchain.toml` and in `factory/` the rules and decisions (`BUILD-RULES.md`, `UPKEEP.md`,
`DECISIONS.md`, `SPEC.md`, `OPEN.md`) are off limits for every agent of a wave. The gate runs with the settings of the branch it tests,
so a wave that could change them could also loosen its own test. The build rules it works by are those of the commit it started
from, whatever happens to the file meanwhile. If one is changed all the same, the desk finds it before
the gate runs and shows you the lines, and `wave-factory merge` names it once more.

**The scout** (full) reads the code and draws a map for the builder: what to build on, what exists already, which tests
there are, what the task leaves open. If it is lost, the lane goes on without the map and says so.

**The builder** makes the worktree, builds the item with its tests, runs the tests it touches and `wave-factory precheck`
(format, lints, no warnings), commits, and reports. It does not run the gate, unless its branch is the result of the wave.
Every commit of an agent ends with a line that names it, such as `Wave-Agent: build PA`, so that you can see later who made it.

**Done** means: the item is built and committed, and its tests ran. A red that the lane did not cause does not keep it
from done; it is proven by running it alone, and reported. (If a builder had to answer for every red in the project, it
would never finish, and the lanes that wait for it would never start.) Something of the item that is missing does. If a
builder is not done, no checker looks at its work, and the lane stays out.

**One lane after another.** With `after`, a lane starts from the finished branch of another one, as soon as that is done. If
that one does not get done, the later lane does not start, and says why.

**They can ask each other.** A lane that needs to know what another one calls a function, or what you decided, sends a question
while the wave runs, to that lane or to the desk, and goes on with other work. The answer reaches it by itself. You notice little of
it: now and then the desk is woken by a question. It answers from what is decided and written down. What nobody has decided it asks
you, and the lane takes the most careful way until you have answered. A message is information and never an order: it gives no lane
more work or the files of another. Only what the desk allows with the command above opens a file, whatever a text says. After the wave the desk tells you what was settled this way and concerns you;
`wave-factory talk show --wave <wave>` shows every message.

The messages are brought by a hook of the plugin, a small script that Claude Code runs after each tool call. It runs in every
session on your computer in which the plugin is on, and does nothing outside of a wave. After an installation or an
update of the plugin it is there from the next session on.

## 5. Lenses, findings, verdicts

A checker reads the change with one question and changes nothing. If it wants to try something, it uses a throwaway copy.

| Lens | Its question |
|---|---|
| **correctness** | Does it do what the task and its reference say, in every edge case and on every error path? |
| **safety** | What could do harm: `unsafe`, panics on input, lost data, untrusted input, races, secrets, anything that acts by itself? |
| **tests** | Does each new part have a test that fails without it? Was a test weakened? Do the numbers in the report hold? |
| **upkeep** | Did the code get simpler to keep alive, or messier? (`factory/UPKEEP.md`) |

In a small or lean wave one checker holds all four; in a full wave each has its own agent. A full wave also runs the lenses
of your project, `[[lens]]` in `wave-factory.toml`. Write one when a question matters in nearly every change: a standard to
follow, a format old files depend on, a speed that must not get worse.

A **finding** has a severity, a file, a problem and a fix. An empty list is a fine answer; a checker that feels it has to
find something invents it.

**The fixer** checks each finding first and gives a **verdict** by its number: *fixed*, *rejected* with the reason, or
*later* when it is bigger than the item. A finding it passes over counts as later and stays visible.

**The second look** (full): each lens that found something reads the fixer's commits. Above all it asks whether a test was
weakened to make a finding go away.

**The last fixer** (full, in the lanes): when a second look found something, one more fixer works before the lane is done, and
gives a verdict to each of these findings too. That is the last round. Nobody in the lane looks at its commits, so the check of the
whole does. When it is lost or does not finish, the lane counts as done without its commits, and the result says so and names them. In
the joined work there is no last fixer: what a second look finds there goes into the result.

**Lost agents.** An agent can be lost: a limit, an error, a permission nobody gave. One that only reads is started once
more. If it is lost again, the result says `unchecked: <lens>`, and somebody has to look with that lens. A builder or a
fixer is never started twice, because the second would work on the half-done work of the first.

## 6. The integration

The integrator gets every lane's hand-off: status, tests, reds, findings with verdicts, what the second looks found and what became
of it, change requests. It also gets a table that the script makes from `git diff`: files that two lanes changed, files a lane did
not declare, and files only the desk may change. It is there to be read; an overlap is not forbidden, but should not be a surprise.

It merges the finished lanes one by one on the branch `int/<wave>`, resolves conflicts so that what both sides meant
survives, carries out the change requests, joins what two lanes built twice, updates `CONTRACTS.md` and the rows of
`KNOWN-REDS.md`, runs the lanes' tests on the joined code, and then part A of the gate. It leaves out a lane that is not
done and names it; it never finishes one.

Then somebody looks at **the whole**, because each checker so far saw one lane:

- **wiring**: does the real program reach what was built? Follow the calls from a real entry point. It is easy to build a
  part, test it well, and never connect it.
- **integration**: is what the integrator changed by itself right, and did a conflict lose something?

This step runs only when the integrator is done and git confirms that its branch exists.

## 7. The gate

The gate is the full test run, in two parts, both in `wave-factory.toml`:

- **Part A**, `[[gate.a]]`: everything fast. It runs on the joined branch (in a small wave on the lane's), by the agent that
  writes there last.
- **Part B**, `[[gate.b]]`, if you have one: everything slow or sensitive to timing, such as end-to-end tests. The desk runs
  it alone, when nothing else keeps the computer busy.

Every step runs, also after a red one. A warning is red. Steps that your main branch has and the wave's branch changed or
dropped run too. What a step calls, a script for example, comes from the branch: read a change there like one in the settings.

The steps are commands, and they run with your rights. So use Wave Factory only in projects you trust, and read their
`wave-factory.toml` first when somebody else wrote it.

The gate takes a lock, so that two never run side by side; it refuses a worktree with uncommitted changes, and a disk that is
too full, because both give reds that say nothing about your code. Each run is recorded with the commit it tested.

`wave-factory merge` asks for a green record of **exactly** the commit it merges. After any repair the gate runs again.

Between lanes and gate stands the **precheck**: `[[precheck]]`, quick and without tests. Every lane runs it before it
reports, so that the gate is not red because of a formatting mistake.

What belongs where? If it takes seconds and needs no tests: precheck. If it can run beside other work and gives the same
answer: part A. If it measures time, needs a device or takes very long: part B.

## 8. Known reds

A test fails, and nobody changed anything near it. The worst answer is to get used to it.

1. **Run it alone**, three times: `wave-factory reds rerun cargo test -p linkcheck-fetch slow_host`. Green three times out of
   three means the computer was busy. Anything else is real, even two out of three.
2. **A real one is repaired** before the merge.
3. **One that is only load, or that comes from outside, gets a row** in `factory/KNOWN-REDS.md`: test, message, class, who
   fixes it, by when.

A row gives a red a name. It never makes the gate green. So a known red is either gone in the next run on a quiet computer,
or it must be fixed; `wave-factory reds overdue` lists the rows whose time is up, and planning the next wave begins with
them.

They are fixed at the cause. A longer time limit moves the red to a slower day. Most tests of this kind wait for the clock
where they could wait for an event, share a port or a file with another test, or depend on the order they run in.

## 9. Shared devices

A board on your desk, a phone, a test server: something of which there is one, while several agents want it. List it as
`[[device]]`. Agents then use it only like this:

```sh
wave-factory device hold pi --who "$WAVE_FACTORY_AGENT" --minutes 10 -- ssh pi timeout -k 5 9m ./run-tests.sh
```

The variable holds the agent's label. One user at a time; the others wait and are told for whom. When the minutes are over,
the command is stopped, so a hanging one does not block the rest of the wave. Over ssh only the connection ends then: the
program on the device goes on, beside that of the next user, unless it has a limit of its own, as here with `timeout`.
`wave-factory device status` shows who holds what. The lock belongs to the running command, not to a file that somebody
might forget to delete.

Write into the device's `note` and into `AGENTS.md` what is allowed there and what is not. If something on it can be broken
for good, say so, or do not list it.

**A program is no device.** What agents call and nobody has to wait for, such as Blender or a converter, is listed as `[[program]]`
with a note of what it is for. The agents that build and check are told of it, and the viewer shows it as a card. You need not enter
one yourself: when agents used a program that is not listed, the desk enters it with the notes after a merge or with the next plan,
and tells you. Say so if you do not want it there.

## 10. Merge and release

After a wave the desk runs the gate, explains the reds, says what is open and what you should try by hand, and asks one
question. After your yes:

```sh
wave-factory merge 001-parser --owner-said 'yes, merge it'
```

Your words go into the merge commit. The command refuses when a gate record is missing or red, when it is for another
commit, when the main checkout is not clean, when a file there that git does not track would be overwritten, or when the two
branches conflict. There is no switch to get past that, and none that merges by itself.

**Try things yourself** before you say yes. Agents see whether a test is green. Whether a message is understandable, or
whether it feels right, only you see. After the merge the list stands in `factory/OPEN.md` under `To try by hand`: say there or in
the viewer what works and what does not. What does not is proposed for the next wave, in your words.

Merging publishes nothing. A **release** has two steps. `wave-factory release dry 0.2.0` checks everything, scans for
secrets, builds the files, and shows what would happen. After another yes, `release publish` repeats the checks, commits the
version, tags, pushes, and makes the GitHub release. When the version stands in more files than `Cargo.toml`, name them as
`more_version_files` in [`[release]`](config.md#release), and texts that install by its tag, such as the README, as `version_texts`:
one commit then raises all of them. A `note:` names packages you use that were withdrawn from crates.io. If the line breaks in the middle of
the push, it says that nobody knows whether the version is out, keeps commit and tag, and shows the commands to look and to go on.

`gate b`, `gate all`, `resume`, `merge`, `release` and `init` refuse to run for an agent of a wave. That guards against
mistakes. It is no sandbox: an agent that wanted to get around it could. What agents may run at all is decided by Claude
Code's permissions, and those you set yourself.

## 11. Planning well

A wave is as good as its lane texts. A builder can ask the desk while it works, but it often
does not see that something is missing, and then it guesses what you left out.

**A weak text:** "Improve the error handling in the parser."

**A good one:** "The parser stops at the first broken link definition. It shall go on and collect all errors: `parse` returns
the document and a list of `ParseError` with line, column and kind. The kinds are the ones in `error.rs`; add `UnclosedTitle`.
The command line prints one line per error and exits with 1. Limit: 100 errors, then one line that says there are more. Not in
this item: suggestions how to fix an error. Tests: two errors in one file, an error on the last line without a line break,
101 errors."

It names the behaviour, the forms others rely on, the edge cases, the limit, what is left out, and the tests. It does not
say how to write the code.

- **Name the points.** A lane's `spec` lists the points of `factory/SPEC.md` it builds. Its agents get them word for word, with the
  order that a point holds where the text says something else. Only a decision of yours holds against a point.
- **Cut by files, not by layers of a feature.** If two lanes have to edit the same file, they are one lane, or the shared
  part comes first and the other lane starts `after` it.
- **Name shared parts beforehand.** If two lanes need the same helper, say which one builds it, where, and what it looks
  like. Otherwise you get it twice.
- **Two to four lanes.** Beyond that, joining costs more than building in parallel saves, and your computer becomes the
  narrow place: every lane compiles.
- **Decide before the wave.** A question that comes up inside a wave may reach you while it runs. If you are not there, the agent
  takes the most careful way, and you decide afterwards.
- **Name new crates.** Agents download nothing on their own. A crate that a lane may add stands in its text, with the version.
- **Say what is out.** Agents like to complete things.
- **Name a reference** where one exists: a standard, a file format, the behaviour of another program. "Correct" then has a
  meaning that a checker can look up.

## 12. Lessons

The reasons behind the method stand in the chapters before. Three more shaped the texts that agents get, and one is for you.

- **A helper with a small job must not see the big one.** An agent that is to list files, and reads the whole plan, starts to
  carry it out.
- **An agent that ends its turn loses its running jobs.** So the texts insist on waiting in the foreground.
- **A job that was started detached outlives its agent.** So each has a time limit, and after a stopped wave the desk looks for
  leftovers before it starts again.
- **Rules cost attention.** Ten that everybody follows beat fifty that everybody skims. Add one when something went wrong
  that it would have prevented, with its reason, and take back those that no longer matter. The desk writes a new one under
  `Proposed build rules` in `factory/OPEN.md`; it holds only after your yes.

## 13. When something goes wrong

`wave-factory doctor`, run in your project, names most of what can be wrong, and what to do about it.

**`wave-factory` is not found.** Type `/wave-factory:setup`: it installs what is missing. If it was installed a moment ago, start
Claude Code again, because a session keeps the `PATH` it was started with. cargo puts programs into `~/.cargo/bin`, and that folder must
be in it.

**A command or an option is unknown, or the desk speaks of one that is not there.** The programs and the plugin have different
versions. Type `/wave-factory:setup`: it installs the programs that fit the plugin. How to update the plugin itself, the
[README](../README.md#update-and-remove) says.

**There is no Workflow tool, or the wave does not start.** Dynamic workflows need a paid Claude plan or access through the API.
On Pro, turn on the row *Dynamic workflows* in `/config`. They can also be switched off by `disableWorkflows` in a settings file,
by the variable `CLAUDE_CODE_DISABLE_WORKFLOWS`, or by your organization. An old Claude Code does not have them: run
`claude update`. Wave Factory was built and used with version 2.1.337 and later.

**The name `wave-factory:wave` is not found.** Run `/reload-plugins` after installing the plugin, or restart Claude Code.
The skill also knows the script's path and uses that instead.

**It stops at once with `wave: args.…`.** The message names the field. Correct the wave file and run `wave-factory plan` again;
start with exactly the args it prints.

**Agents are lost, or wait for ever.** Mostly a permission: nobody is there to press the button. `wave-factory permissions` shows
which ones a wave needs and your project does not have yet, and changes nothing. To add them, type this in the chat; with the
exclamation mark it is you who runs it, and not Claude, which never widens its own permissions:

```
! wave-factory permissions --add
```

It only adds, to `.claude/settings.local.json` in your project, and everything that stands there stays. Know what you allow: cargo and
the gate run code of the project, which the agents write. Then start a new session, and begin with a small wave.

A few things stay a question on purpose, in every permission mode: pushing, publishing, and merging into the main branch. An `ask`
list of your own with more than these can stop a wave at every long job. What no rule names is up to the permission mode of your
session. If that one asks about every command and a wave shall run while nobody is there, `wave-factory permissions --add --unattended`
also allows long jobs, red tests run alone and test devices. These run any command, so whoever allows them allows everything.

**The limit of your subscription is used up.** A recent Claude Code pauses the wave and goes on by itself when the limit is
reset, as long as that is within 24 hours and the session stays open. It does so only a few times in one wave. In every other case
the wave stops: wait for the reset, and let it go on as the next paragraph says.

**The wave was interrupted.** Tell the desk to go on, in the same session or in a new one. It runs
`wave-factory resume <wave>`, which reads from Claude Code's transcripts who had finished, commits what an agent left half
done as a commit that begins with `WIP:`, and writes a script that goes on from there
(`factory/waves/<wave>.<run>.resume.js`, kept out of git). Nobody who had finished starts again, and whoever takes over is
told to read the WIP commit first. If the transcripts are gone, the desk starts the wave again with its stored args; then
everybody starts again, but the builders find their branches and go on from what is there.

**A lane is not done.** Its work is on its branch. Plan a small wave whose `base` is that branch's commit, and whose text names
only what is missing.

**The gate is red, but the code is fine.** Run the red test alone (chapter 8). If everything is red, look at the first red
step, the free disk space, and whether the project's own tests are green on the main branch.

**`merge` refuses.** It says why. Usually there is a commit after the last green gate, or a file in the main checkout that is
not committed.

**The disk fills up.** Every lane has its own `target` folder. After the merge, `wave-factory worktree remove <wave>` takes the
worktrees away, except those with work that is not merged or with files of their own that git ignores, which it names. Folders
`tmp.*` beside the worktrees are left over from agents that were cut off: delete them when no wave runs.

**Two lanes changed the same thing.** The integrator joins it, and the file table shows it. If it happens often, the areas in
`wave-factory.toml` do not fit the code: cut them anew.

**The viewer shows nothing, or something odd.** [viewer.md](viewer.md#when-something-looks-wrong) has a list.

**It takes too much of your limits.** Take a smaller size, fewer lanes, and a cheaper `scout_model` for the read-only helpers.
Do not save on checkers: finding a mistake later costs more.

## 14. Several projects at once

Several Claude Code sessions with waves can run on one computer. Each agent keeps to its number of cargo jobs, but nothing
limits all of them together. When the memory runs out, the system looks for somebody to end, and because all commands of a
session belong to the app, that can be Claude Code with every session in it.

`wave-factory machine protect <folder>` changes that for a project, after your yes. From the next start of its sessions on,
every command they run shares **one memory limit** with those of all other protected projects, so that the system ends a build
and not the app. And their compilers and test programs share **one queue**: when all slots are taken or the memory gets short,
the next one waits for its turn. When all that have a slot do nothing for ten seconds, perhaps because they wait for that very
one, it starts beside them. Nobody has to do anything for it, a build only takes longer. The command adds one line to the
project's `.claude/settings.local.json`, nothing else in it changes. `wave-factory machine unprotect <folder>` takes it back, and
`wave-factory machine unprotect --all` does so for every project. Do that before you remove Wave Factory, and go on only when none is
left: the line names a script in its state folder.

- **Who builds?** `wave-factory machine` shows the limit, what is used, who holds a slot and who waits. The desk looks there
  before it starts a wave.
- **Another limit.** `wave-factory machine set --memory-gb 24 --slots 12 --reserve-gb 2`. The defaults are 70 percent of the
  memory, one slot for each core, and 2 GB that stay free. [config.md](config.md) has every key.
- **A build was ended.** It says that memory was the reason and not the code. Run it again. If it happens often, allow fewer
  slots, or change the limit: a higher one when the shared limit was the reason, a lower one when the whole computer had no
  memory left. When a linker or another program inside the build was ended, only that one's own error
  is there, often with the words "signal: 9".
- **`wave-factory doctor`** says whether the shell it runs in is under the limit, and what to do when it is not. It also names
  what fills `/tmp`, which on many systems is memory too.

Good to know:

- Commands of a protected project run in bash, also when your own shell is another one. Functions and aliases of that shell
  may be missing there.
- Hooks, the status line and local MCP servers of a session run under the limit too, but builds are ended first.
- What `cargo run` starts takes no slot, because it may be a server. Doc tests are compiled outside the queue, and so is C code.
- A test that starts cargo has one slot for everything it does, however many compilers that are.
- `cargo nextest` starts each test on its own, so each waits for a slot, and it counts the wait as the test's time: give its
  time limits some room.
- A wrapper such as sccache, or a runner of your own, keeps working inside the slot, also one that a command sets with
  `cargo --config`. Not seen are the `--config` of `cargo nextest`, an alias that `--config` itself sets, and what it sets for a
  program that `cargo run` starts. C code that a build script compiles no longer finds sccache by itself: set
  `CC="sccache cc"` for that.
- What you start in a terminal of your own is not under the limit, with the exception of `wave-factory gate`,
  `wave-factory precheck`, `wave-factory reds rerun`, `wave-factory release dry` and `wave-factory release publish`.
- It needs a Linux with systemd. Without it there is no memory limit, but the queue works.
- On macOS it is as on a Linux without systemd: the queue works, the shared memory limit does not, and `wave-factory machine protect`
  says so. Start fewer waves at once, and watch the memory.
