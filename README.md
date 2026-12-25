# Wave Factory

Wave Factory is a Claude Code plugin with two small Rust programs, for building Rust projects with several AI agents at
once. You talk to one Claude Code session; it plans the work with you, cuts it into parts that do not touch, and starts a
**wave**: agents that build the parts in parallel, check each other, repair what was found, and join the result. Nothing
reaches your main branch, a release or the public before you say yes.

![Wave Factory Viewer shows a running wave as a circuit board](docs/images/viewer.png)

*Wave Factory Viewer, the live view of a wave: one rack per part, with its agents, tests and locks.*

## Install

You need Linux, git 2.38 or newer, a current stable Rust toolchain with rustfmt and clippy, and Claude Code with a paid plan. On the
Pro plan, turn on the row *Dynamic workflows* in `/config`.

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
folder `factory/`. It changes a file you already have only after showing you the lines and getting your yes, and it shows
you the Claude Code permissions that a wave needs instead of setting them. If you like, it then walks through the finished
program with you and records in `factory/SPEC.md` what is decided and what is still open: agents build the one exactly, and ask
you about the other first.

## The first wave

1. **Plan.** `/wave-factory:plan` and say what you want, in your own words. Claude reads the code, asks what only you can
   decide, and shows the lanes (the parts), the size and the number of agents.
2. **Go.** Say yes. The wave runs by itself; you can keep talking to Claude. How long it takes depends on
   the work and on how long your project builds; a full wave is a matter of hours.
3. **Watch,** if you like: `/wave-factory:look` opens Wave Factory Viewer at http://127.0.0.1:8790/.
4. **Accept.** `/wave-factory:accept` runs your full tests on the result, explains what is red, and tells you what to try
   by hand. It merges after your yes.
5. **Release,** if the project has releases: `/wave-factory:release` does a dry run, shows it, and publishes after your
   yes.

[The guide](docs/guide.md) explains the whole method, [docs/config.md](docs/config.md) the settings, and
[docs/viewer.md](docs/viewer.md) the live view.

## Sizes, and what they cost

| Size | What runs | Agents |
|---|---|---|
| small | one lane: a builder, a checker, a fixer if needed | 2 to 4 |
| lean | several lanes like that, an integrator, a check of the whole | 10 to 20 for three lanes |
| full | per lane a scout, a builder, four checkers, a fixer and second looks; the same again for the joined work | 28 to 93 for three lanes |

The first number is a wave in which no check finds anything; the second one in which every check does and every agent that
only reads had to start twice. Each agent is a full Claude session that reads, builds and tests. **This uses much of a subscription's limits:** a full
wave can take a large part of a week's worth, and a small plan may not get through one. Start with `small`; it is useful by
itself. You choose the size before every wave, and see the number of agents first.

## What it does not do

- It does not make agents infallible. The checks find much, not all; read what you merge.
- It is no sandbox. The rules that keep agents from merging or releasing guard against mistakes, not against intent.
  Claude Code's own permissions are the lock.
- It works with Claude Code only, on Linux only, for Rust projects.
- It does not decide for you, and no setting makes it merge or publish by itself.
- It sends nothing anywhere by itself. Claude Code talks to Anthropic as always, and `release` to GitHub after your yes.

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like. [How to contribute](CONTRIBUTING.md).

Wave Factory is a community project and is not affiliated with Anthropic.
