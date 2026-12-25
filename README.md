# Wave Factory

Wave Factory builds Rust projects with several Claude Code agents at once. You talk to one Claude Code session. It plans the
work with you, cuts it into parts that do not touch, and starts a **wave**: agents build the parts in parallel, check each
other, repair what was found, and join the result. What they build reaches your main branch, a release or the public only
after you say yes.

It is a Claude Code plugin with two small programs: `wave-factory` does the checks, the tests and the merge, and
`wave-viewer` shows a wave live in your browser.

![Wave Factory Viewer shows a running wave as a circuit board](docs/images/viewer.png)

*Wave Factory Viewer during a wave of three parts: one rack per part with its agents, the project's rules on the left, compiler,
tests and git on the right. Every ball of light is something that really happened, such as a build or a commit.*

## Is it for you?

**Yes,** if you have a Rust project under git, work on Linux with Claude Code, and want larger pieces built while you decide what
gets built and what is merged.

**No,** if you use another language, macOS or Windows, or if your subscription's limits are tight already. A wave starts many
Claude sessions; the [table below](#sizes-and-what-they-cost) says how many. For a change of a few lines a wave is too much: just
ask Claude.

## Look first, without a wave

The viewer has an invented wave built in. It needs Linux and Rust, no project and no Claude Code:

```sh
cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory wave-viewer
wave-viewer --demo
```

Open http://127.0.0.1:8790/ and click a rack, an agent or a machine. All its pages can be tried there; what you switch in the
demo changes nothing on your computer.

## Install

You need:

- Linux, and git 2.38 or newer
- a current stable Rust toolchain with rustfmt and clippy
- Claude Code with a paid plan, or with access through the API. On the Pro plan, turn on the row *Dynamic workflows* in `/config`
- room on the disk: each part of a wave has a build folder of its own

In a shell:

```sh
cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory wave-factory wave-viewer
```

In Claude Code, opened in your project:

```
/plugin marketplace add georgwinter89-cloud/wave-factory
/plugin install wave-factory@wave-factory
/reload-plugins
/wave-factory:setup
```

If Claude Code does not know the last command yet, restart it.

The setup checks your tools, asks a few questions about your project, and writes `AGENTS.md`, `wave-factory.toml` and the
folder `factory/`. It changes a file you already have only after showing you the lines and getting your yes. It shows
you the Claude Code permissions that a wave needs, and you add them yourself. If you like, it then walks through the finished
program with you and records in `factory/SPEC.md` what is decided and what is still open. Agents build what is decided, and you are
asked about the rest first.

## The first wave

1. **Plan.** `/wave-factory:plan` and say what you want, in your own words. Claude reads the code, asks what only you can
   decide, and shows the parts, called lanes, with the size of the wave and the number of agents.
2. **Go.** Say yes. The wave runs by itself; you can keep talking to Claude. How long it takes depends on
   the work and on how long your project builds; a full wave is a matter of hours.
3. **Watch,** if you like: `/wave-factory:look` starts the viewer for your project.
4. **Accept.** `/wave-factory:accept` runs your full tests on the result, explains what is red, and tells you what to try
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
| full | per lane a scout, a builder, four checkers, a fixer and second looks at the repairs; the same again for the joined work | 28 to 93 for three lanes |

The first number is a wave in which no check finds anything; the second one in which every check does and every agent that
only reads had to start twice.

Each agent is a full Claude session that reads, builds and tests. **This uses much of a subscription's limits:** a full wave can
take a large part of a week's worth, and a small plan may not get through one. With API access you pay for every token. Start with
`small`; it is useful by itself. You choose the size before every wave, and see the number of agents first.

## What you can see

Click an agent, and its report stands beside the board: here what the checkers found, and what the fixer did about it.

![An agent's report: two findings, one fixed and one left for later](docs/images/report.png)

The viewer also shows every changed file with who changed it, the tests with their results, and your project's rules and
decisions. Points of the specification, the lanes of the next wave and some settings can be switched there with a click. Past waves
can be replayed. The page speaks English and German. [docs/viewer.md](docs/viewer.md) has more pictures.

![The changed files of a wave, each with the agent that changed it](docs/images/changes.png)

## What it does not do

- It does not make agents infallible. The checks find much, not all; read what you merge.
- It is no sandbox. The rules that keep agents from merging or releasing guard against mistakes, not against intent.
  Claude Code's own permissions are the lock.
- It does not decide for you, and no setting makes it merge or publish by itself.
- Its programs send nothing anywhere, with one exception: a release goes to GitHub after your yes. Claude Code talks to Anthropic as
  always, and cargo fetches crates as always.

## Questions

**Why only Rust?** Because the checks know Rust. The setup divides the work along crates, a warning of cargo makes the test run red, test
results are read in the form that Rust's test programs print, and what the agents are told speaks of cargo, clippy and `unsafe`.

**macOS or Windows?** No. The programs read locks and processes from `/proc`, and the shared memory limit uses systemd. WSL is not tested.

**Does it work with other AI tools?** No. It uses the plugins and the dynamic workflows of Claude Code.

**What does it change in my project?** The setup adds the files named above. After that agents work on branches of their own, in
folders beside your project. What Wave Factory keeps in the project is text that you can read and that git tracks.

**Why not just ask Claude to start a few agents?** For small things, do. Wave Factory adds what is missing when the work gets bigger: a
separate folder for each builder, checkers that did not write the code, an answer to every finding, a full test run of exactly the
commit that is merged, and files that hold what was decided.

**Can my computer take it?** Several builds at once need much memory. `wave-factory machine protect <folder>` puts the builds of a project
under one memory limit, so that a build is ended when memory runs out, and not Claude Code. The setup offers it. The viewer lists tests by
name only for projects that have it.

**Is it used for real?** This repository is built with it. Its decisions, rules and wave plans are in [factory/](factory/).

## When something goes wrong

- `wave-factory doctor`, run in your project, names what is missing and how to get it.
- **`wave-factory` is not found:** cargo puts programs into `~/.cargo/bin`. Add that folder to your `PATH` and start Claude Code again.
- **Everything else:** [chapter 13 of the guide](docs/guide.md#13-when-something-goes-wrong), and
  [the viewer's list](docs/viewer.md#when-something-looks-wrong). If neither helps, open an issue.

## Update and remove

**Update** both parts, the programs and the plugin, so that they fit together. In a shell:

```sh
cargo install --locked --git https://github.com/georgwinter89-cloud/wave-factory wave-factory wave-viewer
claude plugin marketplace update wave-factory
claude plugin update wave-factory@wave-factory
```

Then start a new Claude Code session. Do it between two waves. The [changelog](CHANGELOG.md) says when a project needs a change.

**Remove** in this order. The first line is only for projects that you protected, once for each:

```sh
wave-factory machine unprotect <folder>
claude plugin uninstall wave-factory@wave-factory
claude plugin marketplace remove wave-factory
cargo uninstall wave-factory wave-viewer
```

Restart Claude Code. After that you can delete `~/.config/wave-factory` and `~/.local/state/wave-factory`, which holds the records of
your waves. Not before: the commands of a protected project run through a script in that second folder. The files in your project are yours
to keep or delete, and so are the permissions you added to `.claude/settings.local.json`.

## More

- [The guide](docs/guide.md): the whole method, and why it is so
- [docs/config.md](docs/config.md): the settings
- [docs/viewer.md](docs/viewer.md): the live view
- [docs/formats.md](docs/formats.md): the form of every file and record, for programs that read them
- [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md)

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like.

Wave Factory is a community project and is not affiliated with Anthropic.
