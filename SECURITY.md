# Security

## Reporting a problem

Please do not open a public issue for a security problem. Use **Security > Report a vulnerability** on the
[repository's page](https://github.com/georgwinter89-cloud/wave-factory/security): only the maintainer reads it.

Say what you did, what happened, and which versions you use (`wave-factory --version`, `claude --version`). Leave out
passwords, tokens and code of others. This is a project of spare time: expect an answer within days, not hours.

Only the newest release gets repairs.

## What counts

- A way to merge, push or publish without the owner's yes that does not need an agent to work around the rules on purpose.
- Lost or overwritten work: files, commits or branches that a command of Wave Factory removes without having said so.
- The viewer: reached from another computer, written to by a web page or by another user, or a secret shown that has one
  of the shapes it knows.
- A secret that `wave-factory release` publishes although its scan should know it.
- Text in a project, a transcript or a web page that makes one of the two programs run a command.

## What Wave Factory does not promise

- **It is no sandbox.** Agents run cargo, and cargo runs what is in the project: build scripts, tests, macros. The rules that
  keep agents from merging or releasing guard against mistakes. What agents may run at all is decided by Claude Code's permissions.
- **The secret scan knows shapes.** It can miss one. Look at what a release contains.
- **Every `run` and `build` line in `wave-factory.toml` is a command,** and it runs with your rights: the quick checks, the gate, the
  files of a release. Read that file before you use Wave Factory in a project of somebody else.
- **The setup downloads programs and starts them,** after your yes: Rust's own installer from https://sh.rustup.rs, and the source of
  Wave Factory from GitHub, with the crates it needs. It never asks for your password.
- **Other users of the same computer** can read the viewer's page while it runs, but not change anything there.
