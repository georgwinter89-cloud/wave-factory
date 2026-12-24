//! The invented project's knowledge files that nobody can change on the page.

/// A file's text by its name from the project's folder on.
pub fn text(file: &str) -> Option<&'static str> {
    Some(match file {
        "AGENTS.md" => AGENTS,
        "factory/DECISIONS.md" => DECISIONS,
        "factory/CONTRACTS.md" => CONTRACTS,
        "factory/KNOWN-REDS.md" => REDS,
        "factory/UPKEEP.md" => UPKEEP,
        _ => return None,
    })
}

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

- A text that Markdown does not know stays a text.
- Nobody wants a website that stops at a typing error.

## Only one page for each file (2025-12-19)

- A page for each heading was tried. The links became too long to say aloud.

## A watch mode without a new crate (2026-01-05)

- Asking for the files' times every 200 ms is enough for a folder of notes, and works on every system.
";

const CONTRACTS: &str = "\
# Contracts

What one crate promises another.

| Interface | Where | Owner (area) | Used by | The test that holds it |
|---|---|---|---|---|
| `parse` gives a `Page` and never fails: what it does not know is text | `crates/inkwell-core/src/tree.rs` | core | html, cli | `lists.rs` in `crates/inkwell-core/tests/` |
| `ListItem::children` is the list inside an item, empty for most; the parser stops at 32 levels, so whoever walks the tree may call itself | `crates/inkwell-core/src/lists.rs` | core | html | `nested.rs` in `crates/inkwell-core/tests/` |
";

const REDS: &str = "\
# Known red tests

None right now.

| test | message | class | owner | first | last | due | state |
|---|---|---|---|---|---|---|---|
";

const UPKEEP: &str = "\
# Upkeep

What a reviewer looks for.

1. **Two ways to one thing.** `lists.rs` and `quotes.rs` find the indent of a line each for itself.
2. **Tests that share a folder.** Those that write pages use the same one and must not run twice at once.
";
