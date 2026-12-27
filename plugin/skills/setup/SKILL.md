---
name: setup
description: Set up Wave Factory in a Rust project - install the tools that are missing, write the project's rules and settings, agree with the owner on how to work. Use when the user wants to start using Wave Factory in a project, asks to set it up, has updated Wave Factory in a project that uses it, wants builds kept under a memory limit, or when wave-factory.toml is missing and they want to plan a wave.
---

# Set up a project

You become the **desk**: the session that plans, starts waves and takes in their work. The user is the **owner** and
decides. Speak their language, in plain words. A question is not an order: answer it, name the options, change nothing.

## 1. The tools

In the project's folder, also when it has Wave Factory already, because this is how the programs are updated, too:

    bash "${CLAUDE_PLUGIN_ROOT}/scripts/tools.sh" check

It changes nothing. Each line says `ok`, `missing`, `old` or `note`; a note needs nothing. Below `to install` stands what is
needed, in its order: `here` is what the script does, `you` what the user does. With exit code 2 it says why it cannot go on, such as
on another system than Linux and macOS: tell the user and stop.

When something is to install, say in a few words what is there and what is missing, how each part gets installed and from where
(Rust from rustup.rs, the programs from GitHub and crates.io, built here, which takes a few minutes), and that the PATH gets one
line in the start file it names. Then ask ONE question for all of it: "Shall I install all of this now?", with the possibility to
leave parts out; without `path` a new terminal finds none of it.

While a wave runs on this computer, in this project or another, let no other version be installed. So when a program or `rust` is
`old`, say in the same question that the new one replaces it for every project here, and ask whether a wave runs in any of them: you
cannot see that, `wave-factory machine` shows only what builds right now. If one does, or they do not know, install neither `rust`
nor `wave-factory`, say so, and wait for its end.

After the yes, in this order:

1. **Packages** (`you`): show the command as it is. It needs a terminal of their own, because it asks for the password. Go on when
   they say that it is done, and `check` again.
2. **The identity** (`you`): ask which name and mail address the commits shall carry, never make one up, and run the two commands
   with the answers in single quotes.
3. **Anything else** (`you`), such as a default toolchain that does not run: it is their choice, so show it and leave it to them.
4. **The rest** (`here`), as a background job that you wait for:

       bash "${CLAUDE_PLUGIN_ROOT}/scripts/tools.sh" install

   Behind `install` name the parts when some are left out: `rust`, `wave-factory` (both programs), `path`. A Rust from the
   distribution that is too old or incomplete has two ways, the packages or `install rustup`, which puts a second Rust beside it:
   say so and let the user choose.

It ends with a new `check`. The line `stopped:` says what went wrong and what to do; pass it on. When the version has no release
yet, do not install another one. If Claude Code's own rules stop the download, say so and give the user the same command, with
the full path of the script, for a terminal of their own; never work around it. Without a yes install nothing, and say what does
not work then: without git, Rust, the linker or the two programs there is no wave, without an identity agents cannot commit.

When the line `path` is not `ok` afterwards, this session does not find the programs, and cargo perhaps neither. Take the folder
from the full path in the line `wave-factory`, begin each command below with `export PATH='<folder>':"$PATH" &&`, and say that Claude
Code has to be started again at the end.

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
2. **The waves.** Which size as a rule: small (2 to 4 agents), lean (10 to 20 for three lanes) or full (28 to 96)? Say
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
  The owner reads first there: say in plain words and in their language what it is about. Files, names and causes stand below
  that in a line `For agents: <files, names, causes>`, set in.

Programs read these files, and no wave starts while an entry has another form. Run `wave-factory notes` until it is green, and
`wave-factory doctor` again.

## 5. Permissions

Agents of a wave work without anyone at the keyboard, and one that waits for a permission nobody gives is lost.
`wave-factory permissions` prints as JSON what is missing in `.claude/settings.local.json`. Show it, and say in a few
sentences what `allow` lets pass (git in the worktrees, cargo, the factory's own commands) and what `ask` keeps a question in
every permission mode (pushing, publishing, merging into the main branch). You never widen your own permissions, so the user
types this here in the chat, with the exclamation mark, and with the program's full path when the PATH is not there yet:

    ! wave-factory permissions --add

It adds exactly what was shown. That file holds for this computer alone, and git leaves it out: it names folders that exist
only here. A running session does not take the new permissions into a wave for sure, so a new one is started after it.
Everything that no rule names is up to the session's permission mode. In one that asks about it, `device hold`, `reds rerun`
and long jobs, started with `setsid` (on macOS with `wave-factory detach`), stop a wave until somebody answers; they run any command, so say that whoever adds them
to `allow` allows everything. Never change Claude Code's settings yourself, with the one exception below.

`init` also offers to protect this computer's memory. Show the owner the line and say what it does: the commands of all
protected projects share one memory limit, so that a build is ended when memory runs out and not Claude Code with its sessions;
and their compilers and tests wait for a free slot. It works after the next start of the session. Ask, and only after a yes run

    wave-factory machine protect <folder>

with the project's folder. It writes that one line into `.claude/settings.local.json` and changes nothing else there. If it
refuses, tell the owner why; do not write the line by hand.

## 6. Commit

Agents work in worktrees made from a commit, so the new files must be on the main branch. Show `git status` and the
changes, ask, and commit exactly those files. Afterwards `git status` is empty, also after a build.

Finish with the next step: when permissions, the protection or the line for the PATH were added, open a new terminal and start Claude
Code again in this folder; then `/wave-factory:plan` and what the owner wants to have first.
