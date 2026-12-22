# Wellenblick: watching a wave

Wellenblick draws a wave as a circuit board: the owner and the desk at the top, one rack per lane, the machines the
agents use on the right. It shows a running wave live and replays past ones. It is a small program that serves one page
to your own browser. You can always do without it; a wave runs the same whether anybody looks or not.

![A running wave of three lanes](images/wellenblick.png)

## Starting it

See it first without a project or a wave:

```
wellenblick --demo
```

It prints an address, `http://127.0.0.1:8790/`. Open it in a browser. An invented wave plays in a loop.

For your own project, start it in the project's folder, or ask the desk for `/wave-factory:look`:

```
wellenblick
```

| Option | Meaning |
|---|---|
| `--project DIR` | the project to show; without it, the current folder |
| `--port N` | another port than 8790; `0` takes a free one, and the printed address names it |
| `--run wf_ID` | follow this run instead of the newest wave |
| `--lang en\|de` | the page's language; without it, your last choice on the page, else the browser's |
| `--claude-dir DIR` | Claude Code's folder; without it, `$CLAUDE_CONFIG_DIR` or `~/.claude` |
| `--demo` | the invented wave; goes only with `--port` and `--lang` |

Leave it running: the next wave appears by itself. Ctrl+C stops it.

## Reading the board

**Every ball is something that really happened.** An agent starts a build, and a ball runs to the compiler; the answer
runs back. Its colour is the kind of work (the legend on the right lists them), its size the amount of data. A trace
lights up when it is first used.

| Part | What it shows |
|---|---|
| Knowledge, left | the files every agent works from, `AGENTS.md` and those in `factory/`, with how often they were read and written |
| Desk, top | you, your answers, the desk's current step, and its helpers outside the wave |
| Locks | the gate and every test device: free, held and by whom, or unknown when the system does not tell |
| Wave script | the phases of the wave, and which one it is in |
| Lanes, middle | one rack per lane, one slot per agent: its light, what it does now, its last commands |
| Joining | the integrator and the checks of the joined work; a small wave has none |
| Gate, and below | the gate's parts, your yes, main, the release, and the way back to the next wave |
| Machines, right | compiler, tests, quick checks, your devices, web, files, git: what runs there, for whom, and the counts |

Three steps of the way back happen where no transcript tells of them: you try the result, a mistake is found, a rule is
drafted. They are on the board so that the way is whole, but they never light up.

The lights: green is working, orange waits, blue is done, red was cut off, dark has not started. A lane that starts
after another says so in its title bar.

**Going closer.** Click a rack, an agent or a machine; the panel on the right then tells about it, for an agent with every
step. The wheel zooms, dragging moves the board, Esc goes one step back.

**Replay.** Switch to "Replay" and choose a wave. The slider and the phase buttons jump, the space bar plays and stops,
and the speed goes from 1x to 1000x. "Then" adds hours after the wave's end, in which the gate, the merge and the
release happen. The page's address names the run; add `&at=600` to it to open the replay ten minutes into the wave.

**A wave that went on after a stop** is two runs of the same wave. In the second one, agents that finished in the first are done
from the beginning and say "in an earlier run"; their steps and times are in the replay of that run.

## When something looks wrong

| You see | It means |
|---|---|
| "No wave yet" | no wave of this project was found; it appears once one starts. Check that you started Wellenblick in the right project, and Claude Code too: a wave started from a session in another folder is not found |
| a note that `wave-factory.toml` is missing or cannot be read | the board works with defaults: no devices, no gate part B, no release |
| a note that your `forbid` patterns cannot be read, or that one entry is no valid regex | what they should hide is **not** hidden. Repair `wave-factory.toml`, then start Wellenblick again |
| a note that Git shows no commits | Git cannot read the project; its own reason stands in the note. Everything else is shown |
| a note that the address names no wave | the run in the page's address does not exist here; the live board is shown instead |
| a note that the live view hit an error | it has started again by itself. The note goes away once the view has worked for five minutes. If it comes back, please report it, with what the terminal shows |
| a lock that is "unknown" | `/proc/locks` or the lock's file cannot be read, so nobody can say whether it is held |
| a note about skipped lines | some lines of the transcripts were broken or of a shape Wellenblick does not know; the rest is shown. Claude Code does not promise this format, so an update of it can cause many |
| an agent that waits for long | nothing came from it for a while: a long build, or it hangs. The desk can tell |
| "cannot listen on 127.0.0.1:8790" | the port is taken, perhaps by a Wellenblick you started before; use `--port 0` |

## What it reads, and what it never does

It reads the transcripts Claude Code writes on your computer (`~/.claude/projects/`), the project's `wave-factory.toml`,
the records of gates and waves in Wave Factory's state folder, the locks from `/proc/locks`, and the commits of the
wave's branches.

- It writes nothing and starts no work. No button on the page changes anything outside the page.
- It listens on 127.0.0.1 only, so no other computer reaches it, and it answers only pages opened under that address or
  `localhost`. It loads nothing from the internet and sends nothing there.
- It hides passwords, tokens and keys, and whatever `forbid` under `[release]` matches, before a text leaves the program.
  That goes by known shapes and can miss one: look at a screenshot before you share it.
- Other users logged in on the same computer can open the page while it runs.

The locks are only right where the wave runs: a container has a view of its own of `/proc/locks`, so a Wellenblick inside
one does not see what is held outside, or the other way round.

It runs on Linux only, because it reads the locks from `/proc`, and it understands Claude Code only.
