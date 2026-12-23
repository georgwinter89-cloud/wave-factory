//! The invented project's knowledge files.

/// A file's text by its name from the project's folder on.
pub fn text(file: &str) -> Option<&'static str> {
    Some(match file {
        "SPEC.md" => SPEC,
        "AGENTS.md" => AGENTS,
        "factory/DECISIONS.md" => DECISIONS,
        "factory/CONTRACTS.md" => CONTRACTS,
        "factory/OPEN.md" => OPEN,
        "factory/KNOWN-REDS.md" => REDS,
        "factory/BUILD-RULES.md" => RULES,
        "factory/UPKEEP.md" => UPKEEP,
        _ => return None,
    })
}

const SPEC: &str = "\
# Inkwell

Turns a folder of Markdown files into a small website.

## What it does

- Reads every `.md` file below a folder and writes one page for each.
- Links between the files become links between the pages.
- `--watch` builds again when a file changes.

## What it does not do

No scripts on the page, no themes, no server.
";

const AGENTS: &str = "\
# Rules for whoever works here

1. A page never holds a script.
2. Every change of the parser has a test with the text that made it necessary.
3. `cargo fmt` and `cargo clippy` say nothing.

The why of each decision is in `factory/DECISIONS.md`.
";

const DECISIONS: &str = "\
# Decisions

What the owner decided, and why. The newest stands last.

## The parser never fails (2025-12-02)

A text that Markdown does not know stays a text. Nobody wants a website that stops at a typing error.

## Only one page for each file (2025-12-19)

A page for each heading was tried. The links became too long to say aloud.

## A watch mode without a new crate (2026-01-05)

Asking for the files' times every 200 ms is enough for a folder of notes, and works on every system.
";

const CONTRACTS: &str = "\
# Contracts

What one crate promises another.

## The parser gives a tree

`parse` gives a `Page`. It never fails: what it does not know is text.

## A list item has children

`ListItem::children` is the list inside an item, empty for most. The parser stops at 32 levels, so whoever walks the
tree may call itself.
";

const OPEN: &str = "\
# Open

## Bugs

- A link in a heading loses its title.

## Wishes

- Numbered lists with levels.
- Pictures next to the text.
- A dark page when the system is dark.
";

const REDS: &str = "\
# Known red tests

None.
";

const RULES: &str = "\
# How code is written here

- A file has one matter. Before 400 lines it is split.
- An error names the file and the line of the text that caused it.
- What a user typed never ends the program.
";

const UPKEEP: &str = "\
# Upkeep

- `lists.rs` and `quotes.rs` find the indent of a line in two ways.
- The tests write their pages into one folder and must not run twice at once.
";
