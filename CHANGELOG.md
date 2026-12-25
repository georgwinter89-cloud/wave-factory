# Changelog

Newest first. A version that needs something from you in your projects says so under **In your project**.

## 0.1.0

The first public version.

**The plugin for Claude Code**

- Seven skills: `setup`, `spec`, `plan`, `wave`, `look`, `accept` and `release`. You can call them by name or say what you want.
- The workflow `wave` in the sizes small, lean and full: agents build in parallel, check each other with one question each, answer
  every finding, and join the result.
- `factory/SPEC.md` says how the finished program shall be: points that are fixed or open, built or not. No wave builds an open point.
- `factory/` also keeps the decisions, the open points, what you should try by hand, the build rules and the plans of the waves. The
  form of these files is checked, so that programs can read them.
- Every commit of an agent says in its last line who made it: `Wave-Agent: <label>`.

**The program `wave-factory`**

- Sets up a project, checks a wave's plan, makes the worktrees, runs the quick checks and the full tests, keeps a list of known red
  tests, and merges exactly the commit that was tested.
- `wave-factory resume` goes on with a wave that was interrupted. An agent that had finished does not start again.
- One memory limit and one queue for all protected projects of a computer: when memory runs out a build is ended, and not Claude
  Code. `wave-factory machine` shows and sets it.
- One user at a time for a shared test device, with a time limit.
- Releases on GitHub, with a scan for secrets and a dry run first.

**The program `wave-viewer`**

- Shows a wave live as a circuit board in the browser, and replays earlier ones. In English and German.
- Shows each agent's steps, report and context, every changed file with its diff and who changed it, every test by name with its file,
  and the project's documents.
- Has switches for what you decide: points of the specification, open points, build rules, and the lanes and size of the next wave.
  A settings page changes the memory limit and the usual values of `wave-factory.toml`.
- `wave-viewer --demo` plays an invented wave, without a project.
