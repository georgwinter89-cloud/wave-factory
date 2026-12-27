# Wave Factory Viewer: watching a wave

Wave Factory Viewer draws a wave as a circuit board: the owner and the desk at the top, one rack per lane, the machines the
agents use on the right. It shows a running wave live and replays past ones. It is a small program that serves one page
to your own browser. You can always do without it; a wave runs the same whether anybody looks or not.

**On this page:** [starting it](#starting-it) · [reading the board](#reading-the-board) · [switches](#switches) ·
[settings](#settings) · [when something looks wrong](#when-something-looks-wrong) · [what it reads, and what it never
does](#what-it-reads-and-what-it-never-does)

![A running wave of three lanes](images/viewer.png)

*All pictures here show the invented wave of `wave-viewer --demo`, in which a small Markdown program called inkwell is built.*

## Starting it

`/wave-factory:setup` installs it; the [README](../README.md#look-first-without-a-wave) shows how to get it alone. See it first without
a project or a wave:

```
wave-viewer --demo
```

It prints an address, `http://127.0.0.1:8790/`. Open it in a browser. An invented wave plays in a loop. Everything can be
clicked and switched; what you change there is kept in memory only and gone when you stop it.

For your own project, start it in the project's folder, or ask the desk for `/wave-factory:look`:

```
wave-viewer
```

| Option | Meaning |
|---|---|
| `--project DIR` | the project to show; without it, the current folder |
| `--port N` | another port than 8790; `0` takes a free one, and the printed address names it |
| `--run wf_ID` | follow this run instead of the newest wave |
| `--lang en\|de` | the page's language; without it, your last choice on the page, else the browser's |
| `--claude-dir DIR` | Claude Code's folder; without it, `$CLAUDE_CONFIG_DIR` or `~/.claude` |
| `--demo` | the invented wave; goes only with `--port` and `--lang` |
| `--programs` | list as JSON which programs the newest wave, or the one of `--run`, called again and again without `wave-factory.toml` naming them, and end |

Leave it running: the next wave appears by itself, and a change of `wave-factory.toml` holds within some seconds. Ctrl+C stops it.

## Reading the board

**Every ball is something that really happened.** An agent starts a build, and a ball runs to the compiler; the answer
runs back. Its colour is the kind of work (the legend on the right lists them), its size the amount of data. A trace
lights up when it is first used. A message runs from the rack of its sender over the card "Messages" to that of its receiver: a
question in orange, a leave in yellow, everything else in white.

| Part | What it shows |
|---|---|
| Knowledge, left | the files every agent works from, `AGENTS.md` and those in `factory/`, with how often they were read and written |
| Desk, top | you, your answers, the desk's current step, and its helpers outside the wave |
| Locks | the gate and every test device: free, held, by whom and since when, or unknown when the system does not tell. In a replay this is worked out from the wave's runs, because nobody writes it down, and a lock that no run shows is unknown; a click lists from when to when each was held |
| Wave script | the phases of the wave, and which one it is in |
| Lanes, middle | one rack per lane, one slot per agent: its light, what it does now, its last commands |
| Messages, below the lanes | what the lanes and the desk write to each other: how many messages there are and, in orange, who waits for an answer, from whom and since when |
| Joining | the integrator and the checks of the joined work; a small wave has none |
| Gate, and below | the gate's parts, your yes, main, the release, and the way back to the next wave |
| This computer | the memory all protected projects share, how much of it each of them uses, and who holds a place for a compiler or a test program or waits for one |
| Machines, right | compiler, tests, quick checks, your devices, programs, web, files, git: what runs there, for whom, and the counts |

Three steps of the way back happen where no transcript tells of them: you try the result, a mistake is found, a rule is
drafted. They are on the board so that the way is whole, but they never light up.

**Programs** are those that `wave-factory.toml` names with `[[program]]`, such as Blender. Another one that is no everyday command gets
its machine once a wave has called it three times. The viewer sees the commands of the agents; what a script or a build starts
by itself it does not see.

When there are more machines than the board has room for, the programs that ran least share one card, *More programs*. Only when
that is not enough do the test devices the same, on *More devices*. A click on such a card names them with their counts; the locks
still show each device by its own name.

The lights: green is working, orange waits, blue is done, red was cut off, dark has not started. A lane that starts
after another says so in its title bar. The bar at the foot of an agent shows how full its context is, that is, how much of what it
read it still has in view; it is orange when that gets close to the limit.

**Going closer.** Click a rack, an agent or a machine; the panel on the right then tells about it, for an agent with every
step. The wheel zooms, dragging moves the board, Esc goes one step back.

**An agent's report** is what it answered at its end: a scout's map, a builder's summary and tests, a checker's findings,
a fixer's verdict on each of them. At a checker's finding stands which fixer answered it, and how. The panel's page "Context" shows
how full its context was over time, and when Claude Code summed it up.

![A lane from close by, and the report of its fixer](images/report.png)

**Changes** open with a click on the machine "Files": the wave's changed files, each with who changed it, when it last changed
and the change itself; also what an agent has not committed yet, and what the desk itself committed to the main branch while
the wave ran. The choice above the list shows the changes of one agent, of the desk, or those of nobody known. Sort them by folder,
name, changed lines, time or who changed them; the arrow turns the order around. A changed picture is there before and after, up to
20 MB, and an SVG up to 1 MB; a click shows it in full size. Of a picture that Git LFS keeps elsewhere only the size is known.

![The changes of a wave, file by file](images/changes.png)

**Messages** open with a click on the card "Messages", or with the button in the panel on the right. The tab "Messages" has the
questions that wait on top, each with how long it has waited, and below them the course, the newest first. An answer stands below
its question, with the time it took. On the left you choose what to see and from or to whom. When the desk lets a lane change a
file that is not its own, this is a leave, and it names the files. In a replay you see what had been said by that moment. You cannot
write or answer a message here: that is for the agents, and the desk asks you when it needs you.

![The messages of a wave: a question that waits for the desk, and the answered ones below it](images/messages.png)

The tab "Files" shows for each lane the files that the plan gave it, those it shares and with whom, and those the desk allowed on
the way, with a link to the message; a file that its commits changed is marked. Below stands what a lane changed although it is
neither its own nor shared nor allowed. `Cargo.lock` belongs to everybody and is never named there. This tab shows the commits
as they are now, in a replay too; only the leaves follow the slider. A wave without a stored plan says that nothing is known.
When a part of the record of the messages cannot be read, a warning stands on top: a file that is named below may have been allowed.

**Tests** open with a click on the machine "Test bench": every test by name, with its latest result and how often it was red; a click
on the head of a column sorts by it. **Only a protected project writes its tests down;** in another one the list stays empty.
Protected means that its builds share the memory limit of this computer, after `wave-factory machine protect <folder>`;
[chapter 14 of the guide](guide.md#14-several-projects-at-once) says more.

![The tests of a wave, and the file of one of them](images/tests.png)

A click on a test shows its file as it was when the test ran, at the test's first line.
"Only the test" and "The whole file" choose how much of it; for a test that a macro makes it is the whole test program.

A test program that ended before all its tests had a result is red there too, with its exit code, although none of its tests may
be. It stays red until a later run comes to its end and tells of as many tests as the program had announced, or runs the whole
program without arguments: a run of a few other tests does not show that anything was repaired. A red test in that later run
stands under its own name. With it stands how many tests the program had announced and, where that is known, which one
ran when it ended.

**Documents** open with a click on a card of the knowledge: the project's knowledge files and its specification, as they are in
your checkout now. A project can read them here before its first wave; only the plan of a wave, and who changed and who read a
document, need one. The specification is `factory/SPEC.md`, or the `SPEC.md` in the project's folder when there is no such file.

A wave from before these records existed opens as before, with less to show: the tests come from what `wave-factory slot`
wrote down, and who made a commit is then told by the time it was made. In a window of at most 1000 pixels the large view
fills all of it, and on a phone the panel lies below the board.

**The head of the page** is one line from 1280 pixels up. When it gets narrow there, long names are cut, with the whole one
as the tooltip; then the tokens go and the connection, unless it is lost.

**Replay.** Switch to "Replay" and choose a wave. The slider and the phase buttons jump, the space bar plays and stops,
and the speed goes from 1x to 1000x. "Then" adds hours after the wave's end, in which the gate, the merge and the
release happen. The page's address
names the run; add `&at=600` to it to open the replay ten minutes into the wave.

**Links.** The address also says which large view is open, so you can keep it as a bookmark: `#open=changes`, `#open=tests`,
`#open=messages`, `#open=messages&tab=files`, `#open=settings`, or `#open=doc&key=spec` for the specification.

**A wave that went on after a stop** is two runs of the same wave. In the second one, agents that finished in the first are done
from the beginning and say "in an earlier run"; their steps and times are in the replay of that run.

## Switches

Some documents are yours to decide on. The viewer shows them entry by entry, with switches:

![The specification: each point is fixed or open](images/spec.png)

| Page | What you switch | File |
|---|---|---|
| Specification | a point is fixed or open; a question gets fixed with your answer; a point goes | `factory/SPEC.md` |
| Open points | a point is for the next wave or for later; your answer to what waits for you; a point goes | `factory/OPEN.md` |
| Things to try | it works or it does not, with your words; a point goes | `factory/OPEN.md` |
| Build rules | a proposed rule comes into force, or goes back to the proposals | `factory/BUILD-RULES.md` and `factory/OPEN.md` |
| The next wave | a lane is in or out, and the size of the wave | `factory/waves/<wave>.json` |

![The next wave: lanes in or out, its size, and what keeps it from starting](images/plan.png)

- **The bin beside a point takes it out**, in the specification, the open points and the things to try. It stands there struck
  through, and "Undo" brings it back as the last commit has it, until the desk has committed the change. What you changed at it since
  that commit cannot come back, so there the page asks first. Where the bin is off, the page says why: no commit has the point yet,
  another one says the same, or a wave that has begun is building it.
- Of a point that is built already the page asks what the program shall do. "Take it out of the program as well" makes an open
  point for the next wave that says so; "Take only the point out" leaves the program as it is. The first needs the point with the
  words of the last commit: when you have changed its answer since, take that back before, or let the desk commit it. A number is
  never given again: the specification keeps those of the points that are gone in a line `Gone:`.
- A click is saved at once, in your main checkout, and changes that entry only. If the desk writes in the same file, nothing of its
  work is lost. If it changed the very same entry, your click is refused, and the page shows how the entry stands now.
- "Your changes" lists what differs from the last commit, and takes each of it back, except to a text of which a part is hidden here:
  the last commit still has it. Nothing is committed: the desk reads the files when it plans the next time, and commits them. After
  that the list is empty.
- Taking a lane out also takes out the lanes that build on it. A lane comes in only after the one it builds on.
- The build rules of a wave are those of the commit it started from. One that you switch while it runs holds from the next wave on;
  the page says so while a wave has started and is not merged.
- While a wave is being built, its goal and the tasks of its lanes stand there beside those of the next one.
- Only a wave that has not started can be switched. Which points keep it from starting stands on its page.
  Once it has started, its plan still lists a lane that you took out, as "Out" and without its task.
- An answer that you typed into `factory/OPEN.md` by hand counts without a date, too: `Answer: yes`. The page says that it has none;
  once you change it here, it gets that day's.
- What a point says to agents alone, files, names and causes, is folded away under "For agents". A click opens it. The desk writes it
  into `factory/OPEN.md` behind the words `For agents:`.
- **No switch says yes for you.** You start a wave, and allow a merge, a release or a push, in the chat.
- What you type is committed later. A text that looks like a secret, or that `forbid` matches, is refused.
- An entry of another form than [formats.md](formats.md) describes is named with its line. It cannot be switched; the others can.

## Settings

![The settings of this computer: one memory limit for all protected projects](images/settings.png)

The page "Settings" changes two files. What belongs to **this computer** is in `machine.toml` and holds for all projects:
the shared memory, how many compilers and test programs run at once, the reserve, and which projects are protected. What
belongs to **this project** is in its `wave-factory.toml`: the usual size of a wave, the scouts' model, jobs, the free space the
gate wants, the steps of the quick checks and of the gate, the test devices and the programs. Protecting a project does what
`wave-factory machine protect <folder>` does: it also puts an entry into that project's `.claude/settings.local.json`.

- In `wave-factory.toml` only the value you changed is written. Your comments and everything else stay.
- That change is not committed. Tell the desk, which commits it.
- Everything is checked first. If one value is wrong, nothing is saved, and the page says which one.
- If a file changed after the page read it, nothing is saved either: look at the new values and save again.
- A value that holds something the viewer hides, such as a token in a command, is locked. Change it in the file.
- Your yes before a merge and a release is no setting. Nothing on this page can give it.
- The board takes the change over by itself, within some seconds.

**A step's command runs later on your computer, with your rights.** So the page saves only for a browser of your own user, and
not at all when an agent started the viewer.

## When something looks wrong

| You see | It means |
|---|---|
| "No wave yet" | no wave of this project was found; it appears once one starts. Check that you started the viewer in the right project, and Claude Code too: a wave started from a session in another folder is not found |
| a note that `wave-factory.toml` is missing or cannot be read | the board works with defaults: no devices, no gate part B, no release. `/wave-factory:setup` in Claude Code sets a project up. If the file could be read before, what it said then goes on holding |
| a note that your `forbid` patterns cannot be read, or that one entry is no valid regex | what they should hide is **not** hidden. Repair `wave-factory.toml`; that holds by itself |
| a note that Git shows no commits | Git cannot read the project; its own reason stands in the note. Everything else is shown |
| a note that the address names no wave | the run in the page's address does not exist here; the live board is shown instead |
| a note that the live view hit an error | it has started again by itself. The note goes away once the view has worked for five minutes. If it comes back, please report it, with what the terminal shows |
| a lock that is "unknown" | `/proc/locks` (on macOS the open files of the processes) or the lock's file cannot be read, so nobody can say whether it is held. In a replay: no run of the wave shows this lock, or the run that held it was killed |
| a note about skipped lines | some lines of the transcripts, or of the records of tests and messages, were broken or of a shape the viewer does not know; the rest is shown. Claude Code does not promise this format, so an update of it can cause many |
| settings that cannot be saved | an agent started this viewer, or one of the two files cannot be written or read, or Wave Factory's list of known projects (`projects.json` in its state folder) is broken. Start it yourself in a terminal, or repair the file |
| switches that cannot be used | an agent started this viewer, or one of the files in `factory/` cannot be written |
| "Somebody changed this entry" at a switch | the desk changed the same entry, or two entries say exactly the same: then change one of them in the file. The program's own reason stands behind it |
| no switches for the next wave | its file is broken, which the page says, or the wave has a branch or a gate already |
| a test's file that is not the one of the test's run | its commit is gone, perhaps rebased away, or the run had changes that were not committed. The page says so |
| a project that cannot be protected or freed here | several projects look the same on the page because `forbid` hides their names. Use `wave-factory machine protect <folder>` or `wave-factory machine unprotect <folder>` |
| an agent that waits for long | nothing came from it for a while: a long build, or it hangs. The desk can tell |
| "cannot listen on 127.0.0.1:8790" | the port is taken, perhaps by a viewer you started before; use `--port 0` |

## What it reads, and what it never does

It reads the transcripts Claude Code writes on your computer (`~/.claude/projects/`), the project's `wave-factory.toml`,
the records of gates, waves, tests and messages in Wave Factory's state folder, the locks from `/proc/locks` (on macOS from the open files of the processes), the shared memory and its
queue, the project's knowledge files and wave files, and from Git the wave's commits, the files of its tests, the last commit of
the notes, and what its agents have not committed yet.

- It starts no work. It writes only what you save under "Settings" or switch in the project's notes, and it notes in Wave
  Factory's state folder that this project was shown, so that the settings can offer it.
- It listens on 127.0.0.1 only, so no other computer reaches it, and it answers only pages opened under that address or
  `localhost`. It loads nothing from the internet and sends nothing there.
- It hides passwords, tokens and keys, and whatever `forbid` under `[release]` matches, before a text leaves the program.
  That goes by known shapes and can miss one: look at a screenshot before you share it.
- Other users logged in on the same computer can open the page while it runs, and read there what you can. They cannot save or switch.

The locks are only right where the wave runs: on Linux a container has a view of its own of `/proc/locks`, so a viewer inside
one does not see what is held outside, or the other way round.

It runs on Linux and macOS, because it reads the locks from `/proc` or, on macOS, through libproc. It understands Claude Code only. On
macOS there is no shared memory limit.
