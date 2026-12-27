---
name: release
description: Publish a new version of a Rust project that uses Wave Factory - a dry run first, then tag, push and GitHub release after the owner's yes. Use when the user asks for a release or a new version, or wants to know what a release would contain.
---

# Release a version

What is public cannot be taken back. Two steps, and the owner's yes between them.

## 1. Prepare

`wave-factory.toml` needs a `[release]` table, and `gh` must be signed in; the owner does that. The main branch must be
clean and its gate green, and its remote must push to one address of the form host/owner/name.

What the owner switched in Wave Factory Viewer lies uncommitted in `factory/` of the main checkout. Look with `git status` and
`git diff HEAD -- factory/`, before the gate and before you write the notes. The skill `wave-factory:plan` says in section 1 which lines
are switches: read it there. Commit these first and by themselves, without another question, and name each of them to the owner. Ask
about everything else in the diff, and about whatever else is not committed, before you commit or remove it.

Does the version stand in another file than `version_file`, such as a plugin's `plugin.json`? Then that file belongs into
`more_version_files` of `[release]`, or its users never hear of the new version. Does a text such as the README say how to install by
the tag of the version, with `--tag v<version>` or `tag = "v<version>"`? Then it belongs into `version_texts`, or people go on
installing the old one. Show the lines, and enter and commit them after a yes.

Suggest the version number from what changed since the last tag: something that breaks users, something new, only repairs.
Let the owner choose. Write the section `## <version>` into the notes file (`CHANGELOG.md`): what a user notices, in their
words, not a list of commits. Show it, and commit it after a yes.

## 2. Dry

    wave-factory release dry <version>

It publishes nothing. It checks the state, scans for secrets, builds the files and prints what publishing would do. If it
misses a green gate for the main branch's head (normal, when notes were committed after the last merge), run it there and
repeat. A wave name has no dots, so for version 0.2.0 it is:

    wave-factory gate all --wave release-0-2-0

A `note:` says that a package the project uses was withdrawn from crates.io, or that this could not be found out. It stops nothing.
Pass each one on to the owner: users see a warning at `cargo install --locked`, and the command in the note takes another version.
Run it only after a yes, then commit, run the gate and repeat the dry run.

If it finds a secret it names the file, line and kind: never print the value. A secret that is in the history already must be
replaced where it is used; tell the owner.

## 3. Show and ask

Show the version, the notes, the files with their sizes, where it goes, and everything the dry run warned about. Then ask:
"Shall I publish version <version>? That cannot be undone." Stop and wait for a clear yes to exactly this version.

## 4. Publish

    wave-factory release publish <version> --owner-said '<the owner'\''s own words>'

Single quotes, always, and every `'` inside written as `'\''`: between double quotes the shell would run what stands in
backticks or `$(...)` in the owner's words. It repeats the checks, raises the version in every version file and version text by one commit, tags, pushes the main branch and
the tag, and makes the GitHub release. If it stops halfway, do not repair by hand: show what it printed, say what is
public already, and ask.

When it says that the push broke off and nobody knows whether the version is out, the commit and the tag stay. It prints the
commands to look, to go on and to give up. Look first, show the owner what is there, and do not publish again.

Give the owner the address of the release.
