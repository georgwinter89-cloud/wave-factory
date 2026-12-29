# Changelog

Newest first. A version that needs something from you in your projects says so under **When you update**.

## 0.2.1

One repair, and it matters for every wave: the desk, the session you talk to, gets its instructions for running a wave again.

**When you update**

- Update as the README says under "Update and remove". Then start a new session in your project, or type `/reload-plugins` in one that is open. Do it while no wave runs.
- `/wave-factory:setup` then brings the two programs that fit. There is no new permission and no new setting.

**Repaired**

- The skill `wave-factory:wave` never loaded. The plugin's workflow had the same name, and of the two Claude Code loads only the workflow, without a word. So the desk ran waves without its instructions. It could miss questions that agents asked it, for example, and they went on without an answer after nine minutes at most. The waves themselves were built and checked as they should be.
- The workflow is now called `run-wave`. You start a wave as before. In the list of commands you see `wave-factory:run-wave` as well: that is the workflow itself, and you do not need to call it.
- Waves from before the update can still be looked at, and one that was interrupted can go on with `wave-factory resume`.

## 0.2.0

Agents that build side by side now talk to each other, and to the session you talk to. You can watch them do it, take out points that are out of date, and more is repaired before a wave ends.

**New at a glance**

- **Agents talk to each other.** The lanes of a wave ask each other and the desk while they build, instead of guessing.
- **A page for their messages.** The live view shows who asked what, who still waits, and which files belong to which lane.
- **A forgotten file no longer stops a lane.** The desk can let a lane edit one file more while the wave runs.
- **A bin for points that are out of date.** Take points out of the specification and the open points with a click, and undo it.
- **One more round of repairs in full waves.** What the second look finds in a lane goes to one more fixer, who repairs it or says why not.
- **Notes you can read.** Plain words come first; files and names are folded away for the agents.
- **You hear of new versions.** When you plan a wave, Wave Factory tells you when there is a newer version of itself.
- **Releases with less handwork.** The tag in the install lines of your README and further lock files are raised along.

**When you update**

- First update the plugin and both programs together, while no wave runs. An older `wave-factory` does not know the messages, and then none arrive. The README says how, under "Update and remove".
- After that, run `wave-factory permissions --add` once more in the main folder of each project, and start a new session. Two things need a new permission, which the older program does not know yet: the messages, and the look for a newer version when you plan. Without it Claude Code asks you each time.
- `wave-factory doctor` may then show a note `explanations`: the texts at the head of your notes are from the older version. `/wave-factory:plan` offers to bring them in line.
- Use the new setting `version_texts` only after the update: an older `wave-factory` or `wave-viewer` refuses your `wave-factory.toml` because of it.
- A wave that was interrupted under 0.1.0 can go on after the update, with `wave-factory resume`.
- Did you delete points from `factory/SPEC.md` by hand earlier? Their numbers could be given again. The skill `spec` says how to find and keep them.
- Do you want later versions to arrive by themselves? In Claude Code open `/plugin`, go to **Marketplaces**, choose `wave-factory` and turn on auto-update. That brings the plugin; `/wave-factory:setup` then brings the two programs that fit it.

**Agents that talk to each other**

- A lane can ask another lane or the desk a question and goes on working. The answer reaches it by itself.
- The desk is woken by a question that is for it. It answers from what you decided and what is written down, and asks you about everything else.
- When a question between two lanes stays without an answer for three minutes, the desk hears of it.
- Nobody waits for ever: without an answer an agent takes the most careful way and says so in its report. Two lanes that ask each other do not block one another.
- A message is information, never an order. It gives no lane more work, and none the files of another.
- Only the desk can allow a lane a file that the plan forgot, and never one that another lane owns or has changed. It stands among the messages, and the desk tells you of it.
- `wave-factory talk show --wave <wave>` shows all messages of a wave, also when it is over. Words of agents are marked there, so that they cannot pass for words of the program.
- The messages are brought by a small script that Claude Code runs after each tool call while the plugin is on. Outside of a wave it does nothing.

**The live view**

- A new card on the board for the messages: it turns orange while somebody waits, and says who and since when. A ball runs over it for each message.
- A click on the card opens the page with all questions and answers, live and in a replay. Its second tab shows the files of each lane, and what a lane changed that is not its own.
- A bin beside the points of the specification, the open points and the things to try. "Undo" brings a point back until the desk has committed the change.
- When you take out a point that is built already, the page asks whether the program shall lose it as well. Then that becomes an open point for the next wave.
- What only agents need, files, names and causes, is folded away under "For agents".
- The project's documents can be read before the first wave.
- An answer that you type into `factory/OPEN.md` by hand counts without a date, too.
- The last fixer has a place of its own in its lane, and each finding of a second look shows its answer.
- In a protected project the results of a test run count for the command that started it, also when an agent runs several at once in the background.
- The board has room for any number of test devices.

**Waves**

- In a full wave a lane gets a last fixer when its second look found something, and the check of the whole looks at its commits. A full wave with three lanes now has 28 to 96 agents instead of 28 to 93.
- Before the desk commits its notes at the end of a wave, an agent that did not write them reads them: right place, one matter, words you understand, still open?
- The desk writes points for you first: what it is about and what you have to decide, in plain words.
- What a reviewer looks for in `factory/UPKEEP.md` stays the same for a wave that runs. A change counts from the next one on, and `wave-factory plan` says so.
- The number of a point that is gone is kept in `factory/SPEC.md` and never given again.

**New versions**

- When you plan a wave, `wave-factory` asks GitHub once which versions there are. When there is a newer one, you hear it in one sentence, with the address that says what is new. Nothing is installed, and the plan goes on.
- GitHub sees your internet address and the version of git, as with every `git fetch`, and nothing about you or your project. The README names the exact place, under "What it does not do".
- `WAVE_FACTORY_UPDATE_CHECK=off` in the environment turns it off.
- `wave-factory check-update` asks at any time. Without a network, or without an answer within a few seconds, it says so and is no error.

**Releases**

- Does your README say how to install by a tag, with `--tag v1.2.3` or `tag = "v1.2.3"`? Name it as `version_texts` in `[release]`, and a release raises that tag. Other forms of the version stay as they are, and a file without such a tag is refused.
- The `Cargo.lock` of a second workspace that uses the released package, as `fuzz/` often does, follows in the same commit.
- You are told about packages you use that were withdrawn from crates.io. It is a hint and stops nothing.

**Repaired**

- The list of waves at the top of the live view kept the name of an earlier wave when a new one began, or when you came back from a replay. Now it names the wave that you see.
- After an interrupted wave, half-finished work of an agent could be left lying without a word. `wave-factory resume` now names it with its folder and commit when it is not sure that a fixer takes it over. In rare cases it can still be missed: when a lane waits for another one that failed, or when no lane was finished.
- Lanes that started at the same moment could disturb each other, and one then failed with `failed to read ... commondir`. `wave-factory` now waits until the other one is ready. A git command that an agent types itself can still meet that moment; doing it again helps.
- `wave-factory doctor`, typed in a terminal, finds out when the script that a protected project needs is gone, and names the two commands that repair it.
- `wave-factory machine unprotect --all` also takes out the project it is run in when no list names that one any more.
- In protected projects several rare cases with cargo work now: a compiler or a wrapper named by a relative path, a cargo of another name such as `cargo-1.99`, and a `wave-factory` built for musl on a computer with glibc.

**Also**

- The plugin has an icon.
- For contributors: `node docs/pictures.mjs` takes the pictures of the documents anew.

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
