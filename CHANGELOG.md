# Changelog

## Unreleased

- One memory limit and one queue for all sessions on a computer: the commands of protected projects share a systemd slice, so
  that a build is ended for lack of memory and not Claude Code with its sessions, and their compilers and tests wait for a
  free slot. `wave-factory machine` shows and sets it, `wave-factory machine protect` puts a project under it.
- `doctor` says whether the project is protected, and names what fills `/tmp` where that is memory.
- Wellenblick tells more of a wave: each agent's report, how full its context is, who changed which file and how, every test by
  name, the project's documents, and who builds or waits on this computer.
- Wellenblick has a settings page for the shared memory, the protected projects and the project's `wave-factory.toml`. It is
  the first thing that Wellenblick writes.

## 0.1.0

The first version.

- The plugin for Claude Code: the skills setup, plan, wave, accept, release and look, and the workflow `wave` in the sizes
  small, lean and full.
- The program `wave-factory`: project setup, checks of a wave's plan, worktrees, precheck, gate, known red tests, a lock
  for shared test devices, merge, and releases on GitHub.
- A wave that was interrupted goes on with `wave-factory resume`: no agent that had finished starts again.
- The program `wellenblick`: a wave live in the browser, and the replay of earlier ones, in English and German.
