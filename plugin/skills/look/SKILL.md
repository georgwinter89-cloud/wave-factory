---
name: look
description: Show a Wave Factory wave live in the browser with Wellenblick - lanes, agents, tests, gate and locks as a circuit board - or replay an earlier one. Use when the user wants to watch a wave, see what the agents are doing, or look at a past run.
---

# Look at a wave

Start Wellenblick as a background job, in the project's main checkout:

    wellenblick --project <the project's folder>

It prints its address, normally http://127.0.0.1:8790/. Give the owner that link. Only this computer can open it. On the
page: the live wave, any earlier run with a time slider, the languages English and German. It writes nothing but what the
owner saves under Settings: the limits of this computer, which projects are protected, and values of `wave-factory.toml`.

- The owner changed `wave-factory.toml` there: the change holds from the next wave on and is not committed yet. Look at it
  with `git diff wave-factory.toml` and commit it.
- An agent of a wave does not start Wellenblick: then nothing can be saved on the page.
- The port is in use: maybe Wellenblick runs already, so try the link first. Otherwise start it with `--port <another>`.
- A certain run: `--run <the run's id>`, which begins with `wf_`.
- The command is missing: the skill `wave-factory:setup` has the line that installs it.
- Nothing to see: a wave appears once its first agent has started, and only waves started from this project's folder.

Stop the job when the owner no longer needs it, by the job you started and nothing else.
