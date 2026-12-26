# Changelog

Newest first. A version that needs something from you in your projects says so under **In your project**.

## Unreleased

Wave Factory builds and runs on macOS, tried on Apple Silicon only. The released 0.1.0 does not; this comes with the next version.

**On macOS**

- Both programs build there, and `brew install --HEAD` installs them from a tap in this repository. A plain `brew install` of 0.1.0 stops at once and says that it needs Linux.
- Locks are read through libproc, where Linux has `/proc/locks`, and the runtime folder is the user's own temporary folder when `XDG_RUNTIME_DIR` is not set.
- `wave-factory detach` and `wave-factory await` do there what `setsid` and `tail --pid` do on Linux.
- A killed slot ends its program through a small watcher process, where Linux uses a parent-death signal.
- `wave-factory machine protect`, the queue, `reserve_gb` and the test records work as on a Linux without systemd. The shared memory limit is missing: `memory_gb` has no effect, and `protect` says so. macOS also has no way to have builds ended first when the memory runs out.
- `wave-factory resume` can miss a command of an agent there that is one of Apple's own programs, is alone in its group and has no parent left: macOS hides its environment.

## 0.1.0

The first public version. For Rust projects on Linux, with Claude Code. [The README](https://github.com/georgwinter89-cloud/wave-factory/blob/main/README.md) says how to install it, what it costs and what it does not do.

**The plugin for Claude Code**

- Seven skills: `setup`, `spec`, `plan`, `wave`, `look`, `accept` and `release`. You can call them by name or say what you want.
- `setup` installs what is missing after one yes: Rust with rustfmt and clippy, the two programs in the version that fits the plugin, and the line for the `PATH`. What needs a password it shows as one command. Later it updates the programs in the same way.
- The workflow `wave` in the sizes small, lean and full: agents build in parallel, check each other with one question each, answer every finding, and join the result.
- `factory/SPEC.md` says how the finished program shall be: points that are fixed or open, built or not. No wave builds an open point.
- `factory/` also keeps the decisions, the open points, what you should try by hand, the build rules and the plans of the waves. The form of these files is checked, so that programs can read them.
- Every commit of an agent says in its last line who made it: `Wave-Agent: <label>`.

**The program `wave-factory`**

- Sets up a project, checks a wave's plan, makes the worktrees, runs the quick checks and the full tests, keeps a list of known red tests, and merges exactly the commit that was tested.
- `wave-factory doctor` names what is missing on the computer and in the project, and whether programs and plugin fit together.
- `wave-factory permissions` shows which permissions of Claude Code the agents of a wave need. With `--add` you add them.
- `wave-factory resume` goes on with a wave that was interrupted. An agent that had finished does not start again.
- One memory limit and one queue for all protected projects of a computer: when memory runs out a build is ended, and not Claude Code. `wave-factory machine` shows and sets it, and `wave-factory machine unprotect --all` takes it back everywhere.
- One user at a time for a shared test device, with a time limit.
- Releases on GitHub, with a scan for secrets and a dry run first.

**The program `wave-viewer`**

- Shows a wave live as a circuit board in the browser, and replays earlier ones. In English and German.
- Shows each agent's steps, report and context, every changed file with its diff and who changed it, every test by name with its file, and the project's documents.
- Has switches for what you decide: points of the specification, open points, build rules, and the lanes and size of the next wave. A settings page changes the memory limit and the usual values of `wave-factory.toml`.
- `wave-viewer --demo` plays an invented wave, without a project.
