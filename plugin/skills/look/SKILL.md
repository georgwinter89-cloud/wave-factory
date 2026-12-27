---
name: look
description: Show a Wave Factory wave live in the browser with Wave Factory Viewer - lanes, agents, tests, gate and locks as a circuit board - replay an earlier one, or open its pages for changed files, tests, project documents and settings. Use when the user wants to watch a wave, see what the agents are doing, look at a past run, or switch points and settings with a click.
---

# Look at a wave

Start Wave Factory Viewer as a background job, in the project's main checkout:

    wave-viewer --project <the project's folder>

It prints its address, normally http://127.0.0.1:8790/. Give the owner that link. Only this computer can open it. On the
page: the live wave, any earlier run with a time slider, the languages English and German. It writes only what the owner sets there:

- Under Settings: the limits of this computer, which projects are protected, and values of `wave-factory.toml`.
- With the switches in the project's documents: points of `factory/SPEC.md` fixed or open, answers to open questions, points for the
  next wave or later, what works when they try it, build rules proposed or in force, and the lanes and the size of a planned wave. The bin beside a
  point takes it out, and until you commit that the owner can bring it back there.

No switch starts a wave, merges, releases or pushes: for that the owner tells you.

- The owner changed `wave-factory.toml` there: the change holds from the next wave on and is not committed yet. Look at it
  with `git diff wave-factory.toml` and commit it.
- The owner switched something in the documents: it lies uncommitted in `factory/`, and the click is their yes to exactly that. The
  skill `wave-factory:plan` says in section 1 how you commit it.
- An agent of a wave does not start Wave Factory Viewer: then nothing can be saved on the page.
- The port is in use: maybe Wave Factory Viewer runs already, so try the link first. Otherwise start it with `--port <another>`.
- A certain run: `--run <the run's id>`, which begins with `wf_`.
- The command is missing: the skill `wave-factory:setup` installs it.
- Nothing to see: a wave appears once its first agent has started, and only waves started from this project's folder. An owner who
  wants to see the board before the first wave gets the invented one: `wave-viewer --demo --port 0`.

Stop the job when the owner no longer needs it, by the job you started and nothing else.
