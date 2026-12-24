---
name: accept
description: Take in a finished wave - run the gate, explain what is red, say what is open and what to try by hand, and merge into the main branch only after the owner's yes. Use after a wave ended, or when the user asks to accept, test or merge a wave's branch.
---

# Accept a wave

You are the desk. Part B of the gate, the decision about its result, and the merge are yours alone; part A has usually been
run by the wave's last agent already.

## 1. What the wave changed in its own rules

The gate runs with the settings of the branch it tests, and what is merged steers every later agent. So look first, in the
main checkout; `<branch>` is the wave's `branch`:

    git -c core.quotePath=false diff --no-renames <main>...<branch> -- wave-factory.toml ':(glob)**/AGENTS.md' ':(glob)**/CLAUDE.md' ':(glob)**/.claude' ':(glob)**/.claude/**' ':(glob)**/.cargo' ':(glob)**/.cargo/**' ':(glob)**/clippy.toml' ':(glob)**/.clippy.toml' ':(glob)**/rustfmt.toml' ':(glob)**/.rustfmt.toml' ':(glob)**/rust-toolchain' ':(glob)**/rust-toolchain.toml' factory/BUILD-RULES.md factory/UPKEEP.md factory/DECISIONS.md factory/OPEN.md

Normally it prints nothing: agents are told to leave these files alone. Otherwise show the owner every line, say what it
would loosen or change, and ask about it by itself. Without a yes, take it back on the wave's branch before the gate runs.
Read what the branch changes in scripts, build files and cargo aliases that a gate step calls, too.

## 2. The gate

Work in the worktree of the branch that holds the result: `<worktrees>/<wave>-IN`, or `<worktrees>/<wave>-<lane>` after a
small wave. Nothing else should be building on this computer; if the wave was stopped or lost agents, look for leftover
jobs first, as the skill `wave-factory:wave` says in "After a stop".

    wave-factory gate all --wave <wave>

This runs part A and, where the project has one, part B. If the wave's report shows part A green for exactly the branch's
head, `wave-factory gate b --wave <wave>` is enough. A run can take long: start it in the background and wait to be told.

The last line is GREEN or RED and names the record. A warning is red too.

The gate also runs the steps of the main branch that this branch has changed, dropped or not yet got. They are named
`(as on <main>)`; tell the owner about them before you ask for the yes. When such a step is out of date, the wanted change goes
into `wave-factory.toml` on the main branch first, after a yes of its own, and the gate runs again.

## 3. The reds

For every red: is it in `factory/KNOWN-REDS.md`? If not, run it alone:

    wave-factory reds rerun <the command for this one test>

Green three times out of three means the computer was busy; anything else is real. Show the owner a table:

| Test | Message | Why | What happens next |
|---|---|---|---|

Write "probably" when you are not sure. A real red is repaired before the merge: a few lines by you on the wave's branch,
more in a small wave from its head. After any new commit on the branch, the gate runs again: `merge` takes only a green
record of exactly the head. A red that is only load: run the gate again on a quiet computer. Its row in
`factory/KNOWN-REDS.md` comes with the notes in step 5; do not touch the branch for it.

Never make a red green by changing the test, the limit or the gate. If the owner wants that, it is their decision and
goes into `factory/DECISIONS.md`.

## 4. Report and ask

In plain words, short:

- what is new, as somebody who uses the program would say it;
- the gate: green or red, warnings, the table;
- what is open: the wave's `open`, `unchecked`, and its questions to the owner;
- what they should try by hand, step by step: what to type or click, what they should see.

Then one question: "May I merge this into <main> and commit the notes about it?" Stop and wait. Silence, a question or
"looks good so far" is not a yes.

## 5. After the yes

In the main checkout, on the main branch, clean:

    wave-factory merge <wave> --owner-said '<the owner'\''s own words>'

Single quotes, always, and every `'` inside written as `'\''`: between double quotes the shell would run what stands in
backticks or `$(...)` in the owner's words. If it refuses, it says why. Remove the reason, never the check:

- A conflict: merge the main branch into the wave's branch in its worktree, resolve it there, run the gate again.
- A file git does not track lies where the merge puts one: ask the owner where it shall go. It is theirs.
- The main branch has got a new gate step: run the gate again.

If it says that main moved on after the wave began, run `wave-factory gate all --wave <wave>` in the main checkout afterwards:
the two have not been tested together. If it names files of the desk's, the owner must have seen them in step 1.

Then the notes. Programs read them, so each entry has exactly its form:

- What is left goes into `factory/OPEN.md`, one bullet `- <point>` below a line `## <group>`, further lines set in by two
  spaces; no other text stands below a group. What is done leaves it.
- The owner's answers go into `factory/DECISIONS.md`: a line `## <title> (<yyyy-mm-dd>)`, nothing but the date in the
  brackets, and below it bullets `- <what was decided>`.
- Reds get their rows in `factory/KNOWN-REDS.md`, with the wave or the date they are due.

Check them, and commit only when this is green; it names file and line of what is not right:

    wave-factory notes

Then, after the commit:

    wave-factory worktree remove <wave>

`worktree remove` leaves what is not merged or not clean, and says so. Do not remove that by force; ask. It also leaves a
worktree with files that git ignores, such as a local database or `node_modules/`: show the owner the names it prints, delete
those files after a yes, and repeat the command.

If something went wrong in this wave that a rule would have prevented, propose the rule with its reason. It goes into
`factory/BUILD-RULES.md` only after a yes, as `<next number>. **<core>** <reason>`; `wave-factory notes` checks that too.
Merging publishes nothing: a push or a release needs its own yes.
