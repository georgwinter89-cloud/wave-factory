# wave-factory.toml

The file lies at the root of the project and is committed. `wave-factory init` writes a first version. Every command
reads it; an unknown key is an error that names the key. `wave-factory config` checks the file and says that it is good.
`wave-factory config --json` prints the whole config with every default filled in and absolute paths (`ports` and `command` are
`null` where there are none), and `wave-factory doctor` says whether it can be read.

This page has three parts: [the keys](#the-keys), three examples ([a single crate](#a-single-crate), [a workspace](#a-workspace),
[slow tests and a device](#slow-end-to-end-tests-and-a-device)), and [machine.toml](#machinetoml), the settings of the computer. The setup
fills in the file with you, and the viewer's page "Settings" changes the usual values, so you rarely start from nothing. The words
lane, area, lens and gate are explained in [chapter 1 of the guide](guide.md#1-the-idea).

Only `[project] name` is required. A gate step is not required to start, but without one nothing can be merged or
released, because nothing says that the result works.

**The `run` and `build` lines are commands, and they run with your rights.** Read the file before you use Wave Factory in a project of
somebody else.

## The keys

### `[project]`

| Key | Default | Meaning |
|---|---|---|
| `name` | required | Letters, digits, `-`, `_`, `.`. Part of folder names, so choose it once. |
| `main` | `"main"` | The branch that only the owner's yes changes. |
| `language` | `"en"` | The language the desk speaks with the owner. Files and code are not affected. |

### `[wave]`

| Key | Default | Meaning |
|---|---|---|
| `size` | `"small"` | The size of a wave whose file names none: `small`, `lean` or `full`. |
| `worktrees` | `"../<name>-wt"` | Where the lanes' worktrees go, relative to the project: a folder of their own, neither inside the project nor around it. Each has its own `target` folder, so the disk needs room. |
| `jobs` | `0` | Cargo jobs for each agent. 0 means a quarter of the cores, at least 2. |
| `scout_model` | `""` | The model of the agents that only read and list. Empty means the session's model. |

### `[areas.<name>]`

The parts of the project that lanes work in. A wave file names areas, and an area that is not here is an error.

| Key | Default | Meaning |
|---|---|---|
| `paths` | required | Folders and files, relative to the project. |
| `ports` | none | `[lowest, highest]`, for tests that open ports. Ranges of two areas never overlap. Lanes in the same area share its range out among them. |

### `[[precheck]]`

Quick steps without tests, run by every lane before its report with `wave-factory precheck`. As many as you like, in
this order. No default: without a step, `precheck` is an error.

| Key | Default | Meaning |
|---|---|---|
| `name` | required | Shown in the output. Each name once. |
| `run` | required | A line for `sh`, run at the root of the worktree. |

A step is green when it ends with 0 and cargo printed no warning. It reads nothing from the terminal.

### `[gate]`, `[[gate.a]]`, `[[gate.b]]`

| Key | Default | Meaning |
|---|---|---|
| `min_free_gb` | `10` | The gate refuses to start with less free space on the disk of the worktree or of the state folder. |
| `a` | none | Steps with `name` and `run`, as above: the fast tests. The agent that finishes the wave's result runs them once. |
| `b` | none | Slow tests, and those that depend on timing. Only the desk runs them, when nothing else is busy. |

Every step runs, also after a red one. A step must not change tracked files or leave new ones: what it makes belongs into
`.gitignore`. Only `target/` at the root needs no line there: the agents of a wave build in it, and `init` and `worktree add`
keep it out of git on this computer. A process that a step leaves running is stopped.

When a wave's branch changes, drops or does not have a step of the main branch, the gate runs that step as the main branch
has it too, and says so. To replace a step that no longer fits, change it on the main branch first. This holds for the `run`
lines only: a script, a cargo alias or a test that a step calls is taken from the branch, so read what the branch changes there.

### `[[lens]]`

Further checkers for each lane of a full wave.

| Key | Default | Meaning |
|---|---|---|
| `key` | required | Lower-case letters, digits, dashes. Not one of `correctness`, `safety`, `tests`, `upkeep`, `all`, `wiring`, `integration`, `post`. |
| `text` | required | What this checker looks at, as you would tell a person. |

### `[[device]]`

Test devices that exist once. `wave-factory device hold <name> --who <who> --minutes <n> -- <command>` gives one user at
a time access. When the minutes are over, the command is stopped and the lock is free. Over ssh that ends the
connection and not the program at the other end, so give that one a limit of its own, a little shorter:
`wave-factory device hold pi --who alice --minutes 10 -- ssh pi timeout -k 5 9m ./run-tests.sh`.

| Key | Default | Meaning |
|---|---|---|
| `name` | required | Letters, digits, `-`, `_`, `.`. |
| `note` | `""` | What an agent has to know before it uses the device. Never a password: this file is committed. |

### `[[program]]`

Programs that agents use for this project and that are no shared test devices, such as Blender. Nobody has to wait for one.
The viewer shows each as a card with a wire to the agents that use it.

| Key | Default | Meaning |
|---|---|---|
| `name` | required | Letters, digits, `-`, `_`, `.`. Each name once. |
| `note` | `""` | What it is for. |
| `command` | none | The program as it is called, without arguments. Only the last part of a path counts: `/opt/blender/blender` is `blender`. Without this key it is called like its `name`, in capitals or not. Two programs never have the same one. |

### `[release]`

Without this table, `wave-factory release` is an error.

| Key | Default | Meaning |
|---|---|---|
| `version_file` | `"Cargo.toml"` | The file with the version: a `.toml` manifest with it in `[workspace.package]` or `[package]`, or a `.json` file with a text `version` at its top level. A path inside the project that git tracks and that is no link, like `notes`. |
| `more_version_files` | `[]` | Further files with the same version, which a release raises in the same commit, in the same two forms, such as the `plugin.json` of a plugin for Claude Code. Paths like that of `version_file`, each file once. |
| `version_texts` | `[]` | Texts with any ending that say how to install by the tag of the version, such as `README.md`. The release raises that tag in the same commit. Paths like that of `version_file`, each file once in all of these lists, and never the one of `notes`: its older sections name older versions rightly. |
| `notes` | `"CHANGELOG.md"` | The text under `## <version>` becomes the release's text. A date may follow the version on that line. |
| `build` | `""` | A line for `sh` that makes the files to attach. It runs after the version was set. |
| `artifacts` | `[]` | The files to attach. `*` and `?` stand inside a name, `**` for any depth of folders. A pattern that matches nothing is an error. |
| `forbid` | `[]` | Regular expressions for what must not become public, besides the token shapes the scan knows: a host name, a customer. |
| `allow` | `[]` | Regular expressions for lines that are false alarms. The scan says how many lines it skipped. Keep them narrow. |

The scan looks at every tracked file with its name, and at everything the commits since the last tag say and add, with
their authors, committers and file names. It prints places and the names of patterns, never values. `wave-factory resume` holds
the same patterns against work it is about to commit.

Besides the known shapes of tokens it finds assignments like `password = ...` whose value has 8 characters or more, with a
letter and a digit among them and no space. A password of letters alone is not found; name it in `forbid`. In source code
such a value counts only in quotes. The name may end in an environment or a number: `DB_PASSWORD_PROD`, `API_KEY_2`. In every other file (scripts, settings, a Dockerfile, documents) and in commit messages
it counts without quotes too, so an example in a README can be a false alarm: write `<your-token>` there, or use `allow`.

All version files must hold the same version before a release; one that has the new version already is left as it is. When two
differ, the release names both and stops. Only the version changes in them, and the tracked
`Cargo.lock` of the workspace that a raised manifest belongs to follows, also when that is a tool with a workspace of its own.

A workspace of its own that only depends on a raised package by its path, as `fuzz/` often does, has a `Cargo.lock` with that
package's version, too. When git tracks it, it follows in the same commit, and `dry` names it. Only packages of the project may
change in a lock file: when cargo would change another one, or needs the network, the release takes everything back and names the
file. A lock file that nobody can read is named in a note and stays as it is. When the version was raised by hand before, no lock
file follows: bring them in line yourself.

In `version_texts` the release raises `v<version>` directly behind the option for the tag of `cargo install`, with a space or `=`
between them, or as the whole value of a key `tag` in quotes, as in `parser = { git = "...", tag = "v0.1.0" }`. Nothing else changes
there: a version in other words, a badge, a link, or a tag in quotes behind the option stays as it is. A tag that is new already
is fine. A file without any tag in these two forms is refused, and so is one with the tag of a third version, which can also be
that of another project: the message names file and line. No such file may be larger than 4 MB.

Packages from crates.io can be withdrawn by their authors (yanked). They still build, but users see a warning when they install
your program with `--locked`. `dry` and `publish` ask cargo about the packages in the `Cargo.lock` of the project's workspace and
print a `note:` for each such package, with the command that takes another version. After that command run the gate again. The
workspace is that of the first version file which is a `Cargo.toml`. When only JSON files hold the version, it is the project's one
workspace, at the root or below it, and of several the one that the first version file lies in. The note never stops a release. When it cannot be found out, without a network for example, one note says so and why.
Packages of another registry are not looked at, and a note says how many.

The remote of the main branch, else `origin`, is where a release goes. It must push to one address of the form
host/owner/name, because `gh` is told that repository.

In TOML, write expressions in single quotes, then a `\` needs no second one.

## A single crate

```toml
[project]
name = "csvlite"

[areas.csvlite]
paths = ["src/", "tests/"]

[[precheck]]
name = "format"
run = "cargo fmt --check"

[[precheck]]
name = "clippy"
run = "cargo clippy --all-targets"

[[gate.a]]
name = "tests"
run = "cargo test"

[[gate.a]]
name = "documentation"
run = "cargo doc --no-deps"

[release]
```

Waves are small here: one lane, and nobody has to join anything. `[release]` alone takes all its defaults.

## A workspace

```toml
[project]
name = "listkit"
language = "de"

[wave]
size = "lean"
jobs = 6
scout_model = "haiku"

[areas.core]
paths = ["crates/core/"]

[areas.server]
paths = ["crates/server/"]
ports = [20000, 20099]

[areas.cli]
paths = ["crates/cli/"]

[[precheck]]
name = "format"
run = "cargo fmt --all --check"

[[precheck]]
name = "clippy"
run = "cargo clippy --workspace --all-targets"

[[gate.a]]
name = "tests"
run = "cargo test --workspace"

[gate]
min_free_gb = 30

[[lens]]
key = "grammar"
text = "Compare every rule of the parser with docs/grammar.md and name each difference."

[release]
build = "cargo build --release && mkdir -p target/dist && tar -czf target/dist/listkit-linux.tar.gz -C target/release listkit"
artifacts = ["target/dist/*.tar.gz"]
forbid = ['staging\.example\.com']
```

Three areas allow waves of up to three lanes that do not touch each other. The lens runs only in full waves.

## Slow end-to-end tests and a device

```toml
[project]
name = "thermo"

[areas.firmware-tools]
paths = ["crates/tools/"]

[areas.gateway]
paths = ["crates/gateway/", "e2e/"]
ports = [21000, 21049]

[[precheck]]
name = "clippy"
run = "cargo clippy --workspace --all-targets"

[[gate.a]]
name = "tests"
run = "cargo test --workspace"

[[gate.b]]
name = "end to end"
run = "cargo test -p gateway --test e2e -- --ignored --test-threads 1"

[[gate.b]]
name = "on the board"
run = "wave-factory device hold pi --who gate --minutes 15 -- ./e2e/on-board.sh"

[[device]]
name = "pi"
note = "ssh pi; the sensor board is on its first USB port. Reset it with ./e2e/reset.sh afterwards."

[[program]]
name = "OpenSCAD"
note = "makes the models of the case in case/"
```

The tests with `#[ignore]` take minutes and fail beside other work, so they are part B: the desk runs them alone, before it
asks the owner for the merge. Agents and the gate take turns at the board.

# machine.toml

This one is not part of a project and is not committed: it holds for all projects on this computer. It lies in
`~/.config/wave-factory/`, or in `$XDG_CONFIG_HOME/wave-factory/`. Without it every key has its default, and no project is
protected. Chapter 14 of the [guide](guide.md) says what it is good for. On macOS `memory_gb` has no effect, because there is no
shared memory limit there; the other keys work.

```text
memory_gb = 0        # the memory limit for all protected projects together
slots = 0            # how many compilers and test programs run at once
reserve_gb = 2       # this much memory has to be free before another one starts

[[project]]          # one for each protected project
path = "/home/alice/csvlite"
```

| Key | Default | Meaning |
|---|---|---|
| `memory_gb` | `0` | In whole gigabytes, for the commands of all protected projects together. 0 means 70 percent of the computer's memory. It must be above `reserve_gb`. |
| `slots` | `0` | Compilers and test programs that run at the same time, of all protected projects together. 0 means the number of cores. |
| `reserve_gb` | `2` | On a computer with less than 8 GB the default is a quarter of its memory. A new one starts only when the computer and the limit each have this much left. One always gets on. 0 turns the look at the memory off. |
| `[[project]]` `path` | none | The main checkout of a protected project. |

Usually nobody edits the file: `wave-factory machine set --memory-gb 24 --slots 12` changes the values, and
`wave-factory machine protect <folder>` and `wave-factory machine unprotect <folder>` the list. They write the file anew, so comments
of your own are lost. A limit that you change by hand holds from the next command of a protected project on, also for those that
run by then; `wave-factory machine set` gives it to them at once. An unknown key is an error in `wave-factory doctor`; the commands of
your sessions go on with the defaults and say so once.
