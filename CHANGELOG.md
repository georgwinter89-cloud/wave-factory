# Changelog

Newest first. A version that needs something from you in your projects says so under **In your project**.

## Unreleased

**The plugin for Claude Code**

- The agents of a wave can ask each other and the desk while they work, and tell each other what has changed. The messages reach them by themselves, through a hook of the plugin. It runs after each tool call in every session in which the plugin is on, and does nothing outside of a wave.
- The desk is woken by a question that is for it. It answers from what is decided and written down, and asks you about the rest.
- The desk can let a lane edit a file that the plan forgot, while the wave runs. Before, such a lane had to leave the file alone, and its tests stayed red until the lanes were joined. The desk tells you of each one, and the integrator sees them in its table of files.
- The plugin has an icon.
- Before `accept` finishes a wave, an agent that only reads looks at the entries in `factory/`: right place, one matter, words you understand, still open.
- In a full wave the lanes repair more by themselves: when the second looks find something in the first fixer's repairs, a last fixer works on it before the lane is done, and the check of the whole looks at its commits. A full wave with three lanes has 28 to 96 agents at most, instead of 28 to 93.
- The lens for upkeep goes by `factory/UPKEEP.md` as it was at the commit the wave started from. A change of the file while a wave runs holds from the next wave on.
- `setup`, `spec` and `plan` write points into `factory/OPEN.md` as `accept` does: first what you have to know, in plain words, and what only agents need below it behind `For agents:`. When the explanations in your notes are from an earlier version, `plan` offers to bring them in line.
- The guide says how the notes are meant to be read, who reads them once more at the end of a wave, and what the last fixer does.

**The program `wave-factory`**

- `wave-factory talk` sends, answers and shows the messages of a wave. `wave-factory talk show --wave <wave>` has them all, also afterwards.
- `wave-factory talk await <number>` waits for the answer to a question that was asked earlier. An agent that waits while its own lane is asked something stops waiting and gets that question, so that two lanes that ask each other no longer lose nine minutes.
- `wave-factory talk allow --to <lane> <file>` lets a lane edit a file until the wave is over. It is for the desk alone, and refuses a file that another lane owns, was allowed or has changed, and every one of the desk's own files. `wave-factory talk allowed` lists what was allowed.
- `wave-factory talk show` and `wave-factory talk wait` put `> ` before each line of a message's text, so that words of an agent cannot pass for words of the program.
- `wave-factory doctor` says when the explanations in `factory/OPEN.md` or `factory/waves/README.md` are not those of the installed version. `wave-factory init` then prints the new ones, and changes no file that is there.
- `wave-factory doctor`, typed in a terminal, says when the script that a protected project's Claude Code sessions need is gone, and which two commands repair that. `wave-factory machine unprotect --all` now also takes out the project it is run in when no list names that one any more.
- A release raises the tag in texts that say how to install by it, such as a README. Name them as `version_texts` in `[release]`.
- The `Cargo.lock` of a second workspace that depends on the released package, as `fuzz/` often does, follows in the release's commit.
- `wave-factory release` names packages you use that were withdrawn from crates.io. It is a hint and stops nothing.
- A point in `factory/OPEN.md` may have a line `For agents: <files, names, causes>`.
- `wave-factory plan` says when `factory/UPKEEP.md` in your checkout is not that of the commit the wave starts from. Its number of agents counts the last fixers.
- `wave-factory resume` knows the last fixer. A wave that was begun with an earlier version goes on as it was. What a cut agent left half done is named to you, with folder and commit, whenever no agent is sure to take it over. Before, it was lost without a word when no checker had found anything.
- Lanes that start at the same moment do not disturb each other any more. `wave-factory worktree` failed now and then with `failed to read ... commondir` while another git was making a worktree. It now waits for that one, and names an entry that a killed git left half made.
- What a cargo of another name, such as `cargo-1.99`, got with `--config` counts for the queue also when another cargo has started it: its runner and its wrapper are no longer passed over.
- A `wave-factory` that was built for musl leaves out no runner for test programs any more on a computer with glibc.
- In a protected project a wrapper that `RUSTC_WRAPPER` or `CARGO_BUILD_RUSTC_WRAPPER` names by a relative path is looked for in the folder cargo was started in, as cargo does it. Before, a build from a member's folder, or with a package outside of the workspace, failed or took another file of that name. A cargo that a build script starts gets the wrapper of the outer cargo, as without the queue.
- A compiler that `RUSTC` names by a relative path is found for the tests of a workspace's member as well. Before, they did not start when a runner has a condition.
- The numbers of points that are gone stand in a line `Gone: S9, S12` in `factory/SPEC.md`, and `wave-factory notes` refuses a point that has one of them. `wave-factory plan` says when a lane would build such a point. A file without the line is as right as before.

**The program `wave-viewer`**

- The board has a card for the messages of a wave. It says who waits for an answer and since when, and a ball runs over it for each message. A click opens a page with all of them, live and in a replay; its second tab shows which files belong to which lane, and what a lane changed that is not its own.
- You can take points out of the specification, the open points and the things to try, with the bin beside them, and bring them back until the desk commits it. Of a point that the program can do already the page asks whether the program shall lose it as well: then that becomes an open point for the next wave.
- Words behind `For agents:` are folded away, so that you read the rest alone.
- A last fixer has a place of its own in its lane, behind the second looks, and what a second look found shows its answer.
- The project's documents can be read before the first wave.
- An answer that you type into `factory/OPEN.md` by hand counts without a date, too: `Answer: yes`. The page says that it has none.
- A test run counts for the command that started it, also when an agent runs tests in the background and others beside them. This needs the `wave-factory` of the same version.
- The board has room for any number of test devices: when there are too many, those that ran least share one card.

**In your project**

- Update the programs together with the plugin: an earlier `wave-factory` does not know the messages, and then none arrive.
- Do you name `version_texts` in `wave-factory.toml`? An earlier `wave-factory` or `wave-viewer` refuses the file because of the new key: update both first.
- `wave-factory doctor` shows a note `explanations`: the head of `factory/OPEN.md` now says that an answer without a date counts and that points can be taken out in the viewer. `plan` offers to bring it in line.
- Did you take points out of `factory/SPEC.md` earlier? Their numbers are in no line `Gone:` yet. The skill `spec` says how to find them.
- Run `wave-factory permissions --add` once more. The messages need a new rule, `wave-factory talk:*`; without it Claude Code asks you about each one.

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
