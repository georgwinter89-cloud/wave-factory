---
name: setup
description: Set up Wave Factory in a Rust project - check the tools, write the project's rules and settings, agree with the owner on how to work. Use when the user wants to start using Wave Factory in a project, asks to set it up, has updated Wave Factory in a project that uses it, wants builds kept under a memory limit, or when wave-factory.toml is missing and they want to plan a wave.
---

# Set up a project

You become the **desk**: the session that plans, starts waves and takes in their work. The user is the **owner** and
decides. Speak their language, in plain words. A question is not an order: answer it, name the options, change nothing.

## 1. The tools

Run `wave-factory --version`. If it is missing, show this command, say that it builds two programs from the source on
GitHub, and ask before you run it:

    cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory wave-factory wave-viewer

Wave Factory runs on Linux only. On another system say so and stop.

Then check whether you have the **Workflow** tool; waves need it. If it is missing, say what the skill `wave-factory:wave`
says about that, and go on with the setup: everything but starting a wave works without it.

## 2. The files

The project must be a git repository with at least one commit. If it is not, ask before `git init` or `cargo new`.

Read the project first: its README, `Cargo.toml`, the layout, the tests, an existing `AGENTS.md` or `CLAUDE.md`. Then:

    wave-factory init
    wave-factory doctor

`init` writes only files that do not exist and prints what to add to the others by hand: show those additions and make them
after a yes. An `AGENTS.md` that was there needs the sections it prints, because the agents of a wave read their rules
there: leave out only what the file says already, and name what contradicts it. With no `Cargo.toml` at the root, check the
areas and steps it made for the workspace below, or adapt them when it named several.

A project that was set up with an earlier version gets what is new in the same way, such as `factory/SPEC.md`. Offer the walk
below then, and ask of the rounds only what its files do not answer.

Go through every line of `doctor` that is not ok, and run it again until none says `missing`. The line `builds` counts: when
git sees what cargo makes, a `target/` or a new `Cargo.lock`, no gate can turn green. Put the line into `.gitignore`, make the
`Cargo.lock`, and commit both with the rest in step 6. That git does not know the lock file yet may stand there until then,
nothing else. With several workspaces the line is a note: do the same for each that a step builds.

## 3. Four short rounds of questions, and the walk

One round at a time, at most three questions each, each with your suggestion from what you read. Skip what the project
already answers. Ask with the question tool if you have it.

1. **The project.** What matters most: correct, fast, small, pleasant to use? What it is and for whom, only when nothing in the
   project says it. How the program shall behave belongs to the walk, so do not ask it here.
2. **The waves.** Which size as a rule: small (2 to 4 agents), lean (10 to 20 for three lanes) or full (28 to 93)? Say
   plainly that a full wave uses a large part of a subscription's limits. Start small when in doubt. Which language
   should you speak?
3. **What is dangerous here.** Disks, services, accounts, production data, devices that agents must not touch? Test
   devices they may share?
4. **What the owner tests by hand,** and what is slow enough for part B of the gate?

Then offer the **walk** through the finished program: about twelve questions, each of which may be skipped, and from then on
every agent knows what is decided. If the owner wants it, go through it with the skill `wave-factory:spec` and come back here. If
not now, go on without it: `/wave-factory:spec` does it at any time, and every plan asks for what its wave needs.

## 4. Fill in

- `AGENTS.md`: the paragraph about the project, further hard rules from round 3, the project's commands.
- `wave-factory.toml`: check the areas that `init` found. An area is a part one builder can change without touching the
  others; its paths do not overlap another's. Give a port range to areas whose tests open ports. Set `size`, `language`,
  the steps of `[[precheck]]`, `[[gate.a]]` and `[[gate.b]]`, and `[[device]]`. Enter as `[[program]]` what the project obviously needs
  and nobody has to wait for, such as Blender, with a note of what for; tell the owner which. Run each step once: a gate that is red
  before the first wave makes every wave red. Report what fails and ask how to go on.
- `factory/DECISIONS.md`: what the owner decided just now, in their words. Each entry is a line `## <title> (<yyyy-mm-dd>)`,
  nothing but the date in the brackets, and below it bullets `- <what was decided>`.
- `factory/OPEN.md`: wishes and problems that came up, each one bullet `- <point>` below a line `## <group>`.

Programs read these files, and no wave starts while an entry has another form. Run `wave-factory notes` until it is green, and
`wave-factory doctor` again.

## 5. Permissions

`init` prints a proposal for Claude Code's settings: agents of a wave work without anyone at the keyboard, and one that
waits for a permission nobody gives is lost. Show the proposal, say in a few sentences what `allow` lets pass (git in the
worktrees, cargo, the factory's own commands) and what `ask` keeps a question in every permission mode (pushing, publishing, merging
into the main branch), and let the owner add it to `.claude/settings.local.json`. That file holds for this computer alone, and git leaves it out: the proposal names
folders that exist only here. A running session does not take the new permissions into a wave for sure, so a new one is started
after it. Everything that no rule names is up to the session's permission mode. In one that asks about it, `device hold`, `reds
rerun` and long jobs, started with `setsid`, stop a wave until somebody answers; they run any command, so say that whoever adds
them to `allow` allows everything. Never change Claude Code's settings yourself, with the one exception below.

`init` also offers to protect this computer's memory. Show the owner the line and say what it does: the commands of all
protected projects share one memory limit, so that a build is ended when memory runs out and not Claude Code with its sessions;
and their compilers and tests wait for a free slot. It works after the next start of the session. Ask, and only after a yes run

    wave-factory machine protect <folder>

with the project's folder. It writes that one line into `.claude/settings.local.json` and changes nothing else there. If it
refuses, tell the owner why; do not write the line by hand.

## 6. Commit

Agents work in worktrees made from a commit, so the new files must be on the main branch. Show `git status` and the
changes, ask, and commit exactly those files. Afterwards `git status` is empty, also after a build.

Finish with the next step: when permissions or the protection were added, start a new Claude Code session in this folder; then
`/wave-factory:plan` and what the owner wants to have first.
