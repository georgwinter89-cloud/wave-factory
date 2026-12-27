# Wave Factory

Wave Factory builds Rust projects with several Claude Code agents at once. You talk to one Claude Code session. It plans the
work with you, cuts it into parts that do not touch, and starts a **wave**: agents build the parts in parallel, check each
other, repair what was found, and join the result. What they build reaches your main branch, a release or the public only
after you say yes.

It is a Claude Code plugin with two small programs: `wave-factory` does the checks, the tests and the merge, and
`wave-viewer` shows a wave live in your browser.

![Wave Factory Viewer shows a wave as a circuit board: the project's rules on the left, one rack of agents for each of three parts in the middle, compiler, tests and git on the right](docs/images/viewer.png)

*The live view, here with the invented wave that is built into it. In a wave of your own every ball of light is something that
really happened, such as a build or a commit. [Try it](#look-first-without-a-wave) without a project.*

## Features

[Planning](#planning) · [Building](#building) · [Checking](#checking) · [You decide](#you-decide) ·
[The live view](#the-live-view) · [Your computer](#your-computer) · [Releases](#releases) · [Setup and updates](#setup-and-updates)

### Planning

- **Say what you want in your own words.** Claude reads the code, asks what only you can decide, and cuts the work into parts, the lanes.
- **A specification, point by point.** A walk through the finished program records what is decided and what is open. No wave builds
  an open point.
- **Three sizes.** From 2 agents for one small piece to a full crew for work where a mistake is expensive.
- **The number of agents before you say yes.** You see from how many to how many a wave can take, and can take out a lane.
- **A checked plan.** A program checks the lanes, their files and their points before a wave starts.
- **A memory in plain files.** Decisions, open points, interfaces and rules lie in your project under git, so a new session knows
  what the old one knew.

### Building

- **Several agents at once.** Each lane has its own folder, branch, build folder, files and ports.
- **A scout first.** In full waves an agent reads the code and draws a map for the builder.
- **Agents that talk to each other.** They ask another lane or the session you talk to, and the answer reaches them by itself.
- **A forgotten file stops nobody.** The session you talk to can let a lane edit one file more while the wave runs.
- **Lanes that build on each other.** One can start from the finished work of another.
- **Somebody who joins it all.** An integrator merges the lanes, resolves conflicts and carries out what one lane asked of another.
- **It can go on after a stop.** An interrupted wave takes up its work again and keeps what was finished.
- **Every commit names its agent.** You can see later who made what.

### Checking

- **Checked by others.** Agents that did not write the code ask four questions: is it correct,
  safe, tested, and easy to keep up?
- **Checkers of your own.** Add a question that matters in your project, such as a standard to follow. They run in full waves.
- **An answer to every finding.** Repaired, rejected with a reason, or kept for later. None is dropped in silence.
- **A second look at the repairs.** In full waves the repairs are checked too, and a last fixer takes what that finds.
- **A check of the whole.** Does the real program reach what was built, and did joining lose something?
- **Quick checks for each lane, all tests for the result.** Slow tests can run apart, when nothing else is busy. A warning counts as red.
- **Tests that a wave cannot loosen unseen.** When it changes or drops a test step of your main branch, the old step runs as well.
- **Busy or broken?** A red test is run three times alone. Tests that are red for a known reason get a row with a date.

### You decide

- **A yes for each big step.** Starting a wave, merging it and publishing a version each wait for you.
- **Only what was tested is merged.** The merge wants green tests for exactly that commit, and is refused without them.
- **A list to try by hand.** It says what to type or click and what you should see. What does not work is proposed for the next wave.
- **Rules that grow with the project.** New rules, checks and settings are proposed with the reason, and hold only after your yes.
- **Notes you can read.** Plain words first, details for agents folded away, and a second agent reads them before they are kept.

### The live view

- **A wave as a circuit board.** Every ball of light is something that really happened: a build, a test, a message, a commit.
- **Each agent from close by.** Its steps, its report, and how full its context is.
- **All messages.** Who asked what, who still waits, and which files belong to which lane.
- **All changes.** Each file with its diff and who changed it, and pictures before and after.
- **All tests by name.** With their results and their code, in projects that share the memory limit below.
- **Replay.** Any earlier wave, with a time slider and up to 1000 times as fast.
- **Decide with a click.** Settle points, answer questions, put a rule in force, choose the lanes and the size of the next wave, or
  take out what is out of date, with undo.
- **A page for the settings.** Of the project and of your computer.
- **Private.** Only your computer can open it, it loads nothing from the internet, and it hides what looks like a password or token.
- **In English and German,** with an invented wave to try without a project.

### Your computer

- **One memory limit for all builds.** When memory runs out, a build is ended and not Claude Code. It needs systemd.
- **One queue for compilers and tests.** Several projects can run waves at once without choking the computer.
- **Test devices, one agent at a time.** A board, a phone or a server is lent out with a time limit.
- **Your programs too.** Agents are told of tools such as Blender, and the live view shows them.
- **A doctor.** `wave-factory doctor` names what is missing or wrong, and what to do.
- **Careful cleaning.** Folders of a wave go only when their work is merged and nothing of their own lies in them.

### Releases

- **A dry run first.** It shows everything that would happen, and publishes nothing.
- **A search for secrets.** In all files and in every commit since the last version, with patterns of your own if you like.
- **The version everywhere at once.** In manifests, lock files and the install lines of your README.
- **The GitHub release.** With your changelog as its text and the files you want to attach.
- **A hint about withdrawn packages.** You hear when a crate you use was taken back from crates.io.

### Setup and updates

- **The setup installs what is missing,** after one yes, and writes the rules and settings of your project with you.
- **You give the permissions.** One line shows what the agents need, another one adds it.
- **You hear of new versions** when you plan a wave. Nothing is installed by itself, and the look can be turned off.

The [changelog](CHANGELOG.md) says what came with which version.

## Is it for you?

**Yes,** if you have a Rust project under git, work on Linux with Claude Code, and want larger pieces built while you decide what
gets built and what is merged.

**No,** if you use another language, macOS or Windows, or if your subscription's limits are tight already. Wave Factory is free, but
a wave starts many Claude sessions; the [table below](#sizes-and-what-they-cost) says how many. For a change of a few lines a wave is
too much: just ask Claude.

## Install

You need Linux and Claude Code, with a paid plan or with access through the API. On the Pro plan, turn on the row
*Dynamic workflows* in `/config` first.

Open your project in Claude Code and type these four lines, one after the other:

```
/plugin marketplace add georgwinter89-cloud/wave-factory
/plugin install wave-factory@wave-factory
/reload-plugins
/wave-factory:setup
```

If Claude Code does not know the last one yet, restart it.

**The setup installs what is missing.** It looks for git, a C linker, Rust 1.94 or newer with rustfmt and clippy, the two programs, and
whether your shell finds them. Then it says what it would download and from where, and asks once. After your yes:

- Rust comes from its official installer, https://sh.rustup.rs.
- The two programs are built from the source on GitHub, in the version that fits the plugin. That takes a few minutes.
- If your shell does not find them, one line with their folder goes into the shell's start file, such as `~/.bashrc`.
- What needs your password, such as git from your distribution, it does not install. It shows you one command for a terminal of your own.

**Then it sets up your project.** It asks a few questions and writes `AGENTS.md`, `CLAUDE.md`, `wave-factory.toml` and the folder
`factory/`. It changes a file you already have only after showing you the lines and getting your yes.

If you like, the setup then walks through the finished program with you and records in `factory/SPEC.md` what is decided and what is
still open. Agents build what is decided, and you are asked about the rest first.

The agents of a wave need some permissions of Claude Code, because nobody sits there to press the button. You add them with one line
in the chat:

```
! wave-factory permissions --add
```

`wave-factory permissions` shows beforehand what that would add. Know what you allow: cargo and the full tests then run without a
question, and they run code that the agents write, with your rights. Pushing, publishing and merging stay a question.

If the chat does not find `wave-factory` right after the installation, start Claude Code again, or use the line with the full path that
the setup shows.

**Then start a new session** of Claude Code in this folder before the first wave. A running one does not surely take new permissions
into a wave, and agents that lack one wait for an answer that nobody gives.

### By hand

If you want to see each step, install the programs yourself. It takes the tools that the setup looks for, git in version 2.38 or newer,
and `~/.cargo/bin` in your `PATH`:

```sh
cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory --tag v0.2.0 wave-factory wave-viewer
```

The four lines above come after it. The setup then finds everything there.

### With Homebrew

You can get the two programs from Homebrew instead. This repository is not called `homebrew-wave-factory`, so the tap needs its address:

```sh
brew tap georgwinter89-cloud/wave-factory https://github.com/georgwinter89-cloud/wave-factory
brew trust --formula georgwinter89-cloud/wave-factory/wave-factory
brew install georgwinter89-cloud/wave-factory/wave-factory
```

Without the second line Homebrew refuses a formula that is not its own. It builds them with Rust from Homebrew, so it takes a few minutes. The plugin comes separately with the four lines above, or from the copy
that Homebrew keeps: `brew info wave-factory` shows the two lines for that. On macOS the formula stops at once and says that version 0.2.0
needs Linux.

## Look first, without a wave

The viewer has an invented wave built in. It needs Rust 1.94 or newer, a C linker, and `~/.cargo/bin` in your `PATH`, but no project and
no Claude Code:

```sh
cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory --tag v0.2.0 wave-viewer
wave-viewer --demo
```

Open http://127.0.0.1:8790/ and click a rack, an agent or a machine. All its pages can be tried there; what you switch in the
demo changes nothing on your computer.

## The first wave

| Word | Meaning |
|---|---|
| **owner** | you |
| **desk** | the Claude Code session you talk to; it plans, starts waves and takes in their work |
| **wave** | one run of agents that builds one or more pieces of work and joins them |
| **lane** | one of these pieces, with its own folder, branch and files |
| **gate** | the full test run |

1. **Plan.** Type `/wave-factory:plan` and say what you want, in your own words. Claude reads the code, asks what only you can
   decide, and shows the lanes with the size of the wave and the number of agents.
2. **Go.** Say yes. The wave runs by itself; you can keep talking to Claude. How long it takes depends on
   the work and on how long your project builds; a full wave is a matter of hours.
3. **Watch,** if you like: `/wave-factory:look` starts the viewer for your project.
4. **Accept.** `/wave-factory:accept` runs the gate on the result, explains what is red, and tells you what to try
   by hand. It merges after your yes.
5. **Release,** if the project has releases: `/wave-factory:release` does a dry run, shows it, and publishes after your
   yes.

You need not remember the commands: saying what you want is enough.

## Sizes, and what they cost

In each lane a **builder** writes the code and its tests, **checkers** read it with one question each, and a **fixer** answers every
finding. In larger waves a **scout** reads the code before the builder does, and an **integrator** joins the lanes.

| Size | What runs | Agents |
|---|---|---|
| small | one lane: a builder, a checker, a fixer if needed | 2 to 4 |
| lean | several lanes like that, an integrator, a check of the whole | 10 to 20 for three lanes |
| full | per lane a scout, a builder, four checkers, a fixer, second looks at the repairs, and a last fixer when these found something; for the joined work the same crew, without the last fixer | 28 to 96 for three lanes |

The first number is a wave in which no check finds anything; the second one in which every check does and every agent that
only reads had to start twice.

Each agent is a full Claude session that reads, builds and tests. **This uses much of a subscription's limits:** a full wave can
take a large part of a week's worth, and a small plan may not get through one. With API access you pay for every token. Start with
`small`; it is useful by itself. You choose the size before every wave, and see the number of agents first.

It also needs room on the disk: each lane has a build folder of its own, and the gate starts only with 10 GB free, unless you set
another number.

## What you can see

Click an agent, and its report stands beside the board: here what the checkers found, and what the fixer did about it.

![The report of a fixer beside its lane: one finding is fixed, one is left for later with the reason](docs/images/report.png)

The viewer also shows every changed file with who changed it, what the lanes and the desk write to each other, the tests with their
results, and your project's rules and decisions. Points of the specification, the lanes of the next wave and some settings can be
switched there with a click, and a point that is out of date can be taken out. Past waves can be replayed. The page speaks English and German. [docs/viewer.md](docs/viewer.md) has more pictures.

![The list of the files that a wave changed, each with the agents that changed it, and the change itself](docs/images/changes.png)

## What it does not do

- It does not make agents infallible. The checks find much, not all; read what you merge.
- It is no sandbox. The rules that keep agents from merging or releasing guard against mistakes, not against intent.
  Claude Code's own permissions are the lock, and they do not hold back what a build script or a test does.
- It does not decide for you, and no setting makes it merge or publish by itself.
- Its two programs send nothing anywhere, with two exceptions. A release goes to GitHub after your yes. And when you plan a wave,
  `wave-factory` asks GitHub which versions of Wave Factory there are. The exact place is
  https://github.com/georgwinter89-cloud/wave-factory/tags, where you can read the same list. GitHub sees your internet address and the
  version of git (newer ones add the word Linux), as with every `git fetch`. It sees nothing about you, your project or the
  version you have, and nothing is installed. To turn this question off, set `WAVE_FACTORY_UPDATE_CHECK=off` in the environment, for example with
  the line `export WAVE_FACTORY_UPDATE_CHECK=off` in `~/.bashrc`, and start Claude Code again from a new terminal.
- Claude Code talks to Anthropic as always, and cargo fetches crates as always. The setup downloads what you said yes to.

**Use it only in projects you trust.** The `run` and `build` lines in `wave-factory.toml` are commands, and they run with your rights.
Read that file before you use Wave Factory in a project of somebody else. [SECURITY.md](SECURITY.md) says more.

## Questions

**Why only Rust?** Because the checks know Rust. The setup divides the work along crates, a warning of cargo makes the gate red, test
results are read in the form that Rust's test programs print, and what the agents are told speaks of cargo, clippy and `unsafe`.

**macOS or Windows?** No. The programs read locks and processes from `/proc`, and the shared memory limit uses systemd.

**Which Linux?** It is built and used on x86-64 with glibc, as most distributions have it. For musl (Alpine) and ARM the programs are
only compiled in the automatic checks, and nobody has tried them by hand. WSL is not tried either.
The setup was tried from nothing on Ubuntu 24.04. Ubuntu 22.04 comes with git 2.34, which is too old: a wave needs 2.38, and
[git's page for Linux](https://git-scm.com/downloads/linux) shows how to get a newer one there.

**Which Claude Code?** It was built and used with version 2.1.337 and later. An older one may lack what waves need: run
`claude update`.

**Does it work with other AI tools?** No. It uses the plugins and the dynamic workflows of Claude Code.

**What does it change in my project?** The setup adds the files named above. After that agents work on branches of their own, in
the folder `<name>-wt` beside your project. What Wave Factory keeps in the project is text that you can read and that git tracks.

**Why not just ask Claude to start a few agents?** For small things, do. Wave Factory adds what is missing when the work gets bigger: a
separate folder for each builder, checkers that did not write the code, an answer to every finding, a full test run of exactly the
commit that is merged, and files that hold what was decided.

**Can my computer take it?** Several builds at once need much memory. `wave-factory machine protect <folder>` puts the builds of a project
under one memory limit, so that a build is ended when memory runs out, and not Claude Code. The setup offers it. The viewer lists tests by
name only for projects that have it.

**Is it used for real?** This repository is built with it. Its decisions, rules and wave plans are in [factory/](factory/).

## When something goes wrong

- **`wave-factory` is not found, or something else is missing:** if it was installed a moment ago, start Claude Code again.
  Otherwise type `/wave-factory:setup` again. It looks what is missing, and installs that after your yes.
- `wave-factory doctor`, run in your project, names what is wrong there and what to do.
- **Everything else:** [chapter 13 of the guide](docs/guide.md#13-when-something-goes-wrong), and
  [the viewer's list](docs/viewer.md#when-something-looks-wrong). If neither helps, open an issue.

## Update and remove

**Update** when no wave runs in any of your projects, because they all share the two programs. First the plugin, in a terminal:

```sh
claude plugin marketplace update wave-factory
claude plugin update wave-factory@wave-factory
```

If you installed with Homebrew, run `brew upgrade wave-factory` as well.

Then start Claude Code again in your project and type `/wave-factory:setup`. It sees that the programs have another version than the
plugin, and installs the fitting ones after your yes. As long as there is no new version, `claude plugin update` does nothing. The
[changelog](CHANGELOG.md) says when a project needs a change.

**To hear of new versions** you need to do nothing: when you plan a wave, Wave Factory tells you when there is a newer one, with the address
that says what is new. It never updates by itself. [What it does not do](#what-it-does-not-do) names the place where it looks, and how
to turn that off.

If you want to hear of them sooner, turn on auto-update: in Claude Code open `/plugin`, go to **Marketplaces**, choose `wave-factory` and turn it on.
It is off for marketplaces like this one until you do. Claude Code then fetches a new version of the plugin by itself, and uses it after
`/reload-plugins` or the next start. The two programs do not come with it: type `/wave-factory:setup` afterwards, when no wave runs. Or choose
*Watch*, *Custom*, *Releases* on GitHub, and it tells you of each version.

**Remove** in this order, in a terminal. First:

```sh
wave-factory machine unprotect --all
```

Claude Code runs the commands of a protected project through a script of Wave Factory. This line takes the script out of the settings
of all your projects, so connect a disk that holds one of them first. Go on only when the line names no project as left. If it names one,
repair what it says there and run it again: until then that project needs the script, and you need `wave-factory` to take it out. Then:

```sh
claude plugin uninstall wave-factory@wave-factory
claude plugin marketplace remove wave-factory
cargo uninstall wave-factory wave-viewer
```

If you installed the programs with Homebrew, use `brew uninstall wave-factory` in the place of `cargo uninstall`, and `brew untap
georgwinter89-cloud/wave-factory` after it if you want the tap gone too.

Then restart Claude Code. After that, and not before, you can delete `~/.config/wave-factory` and `~/.local/state/wave-factory`. The second
one holds that script and the records of your waves.

What stays is yours to keep or delete: `AGENTS.md`, `CLAUDE.md`, `wave-factory.toml` and `factory/` in your project, the permissions in its
`.claude/settings.local.json`, the folder `<name>-wt` beside it, and Rust. The setup may also have added one line to your shell's start
file, for the `PATH`. It ends with `# for Wave Factory` and stands in `~/.bashrc` (bash), `~/.zshrc` (zsh) or
`~/.config/fish/conf.d/wave-factory.fish` (fish). When you keep Rust, keep it too, or your shell may no longer find `cargo`.

## More

- [The guide](docs/guide.md): the whole method, and why it is so
- [docs/config.md](docs/config.md): the settings
- [docs/viewer.md](docs/viewer.md): the live view
- [docs/formats.md](docs/formats.md): the form of every file and record, for programs that read them
- [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md)

## Support

Wave Factory is free. If it saves you time, you can [buy me a coffee on Ko-fi](https://ko-fi.com/georgwinter89).

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like.

Wave Factory is a community project and is not affiliated with Anthropic.
