//! What the invented project's owner can switch: its specification, its open points, its rules and its next wave.

/// Each file by its name from the project's folder on.
pub const NOTES: [(&str, &str); 5] = [
    ("factory/SPEC.md", SPEC),
    ("factory/OPEN.md", OPEN),
    ("factory/BUILD-RULES.md", RULES),
    ("factory/waves/001-lists.json", LISTS),
    ("factory/waves/002-pages.json", PAGES),
];

const SPEC: &str = "\
# Inkwell

How the finished program shall be. A fixed point is the owner's word; an open one waits for it.

## Goal

- S1 [fixed, built] Inkwell turns a folder of Markdown files into a small website.
- S2 [fixed, built] A thousand pages are ready after two seconds at most.

## A run

- S3 [open, built] Without a folder to write to, the pages go into `site` beside the notes.
- S4 [fixed] `--watch` builds again when a file changes.
- S5 [open] What happens when the folder for the pages holds files already?
- S6 [fixed] The last line says how many pages are new.

## Pages

- S7 [fixed, built] A page never holds a script.
- S8 [fixed] Lists can have levels, numbered ones too.
- S9 [open] Pictures stand beside the text.
- S10 [fixed] What becomes of a link to a file that is not there?
  Answer (2026-01-05): The link stays, and the run warns with the file and the line.

## Looks

- S11 [open] The page is dark when the system is dark.
";

const OPEN: &str = "\
# Open

## For the next wave

- A link in a heading loses its title.
  For agents: `crates/inkwell-html/src/render.rs`, `heading` writes the text alone; found by the checker of lane HT
- Two files of the same name overwrite each other's page.

## Later

- A search over all pages.
- A table may be wider than the text.

## Waiting for the owner

- Shall `--watch` look at pictures, too?
  Options: Yes | No
  For agents: `crates/inkwell/src/watch.rs` looks at `.md` files alone
- Which font do the pages get?
  Options: The system's | One with serifs | Leave it as it is
- Which paper is the size of a printed page?
  Answer: A4

## To try by hand

- [new] Make a website of your own notes. Do all links lead somewhere?
  How: `inkwell ~/notes`, then open `site/index.html`
- [new] Change a file while `--watch` runs. Is the page new after a second?
  How: `inkwell --watch ~/notes`
- [works 2026-01-07] Can the pages be read on a phone?
  How: take a long page with a table

## Proposed build rules

- **An error is one line.** What the user can do about it stands behind the colon. *Why: three builders wrote three ways.*
";

/// The points for later as the last commit has them, and with one that the desk wrote down since then: only what is
/// committed can be taken out.
pub const SINCE: [&str; 2] = [
    "- A table may be wider than the text.\n",
    "- A table may be wider than the text.\n- The first line of a page could be its title.\n",
];

const RULES: &str = "\
# How code is written here

1. **A file has one matter.** Before 400 lines it is split.
2. **An error names its place:** the file and the line of the text that caused it.
3. **What a user typed never ends the program.** It becomes text on the page.
";

/// The wave that the demo replays.
pub const LISTS: &str = r#"{
  "wave": "001-lists",
  "size": "full",
  "goal": "Nested lists work from the parser to the page, and the program rebuilds when a file changes.",
  "base": "main",
  "lanes": [
    {
      "id": "PA",
      "title": "Nested lists in the parser",
      "areas": ["core"],
      "owned": ["crates/inkwell-core/"],
      "text": "An item that stands further in than the one above it belongs to a list inside that one. A text with too many levels must not end the program: beyond 32 the rest stays at the deepest one.",
      "spec": ["S8"]
    },
    {
      "id": "HT",
      "title": "HTML for nested lists",
      "areas": ["html"],
      "owned": ["crates/inkwell-html/"],
      "shared": ["CHANGELOG.md"],
      "text": "Write the list of an item inside that item. Compare one page with what Pandoc makes of the same text.",
      "after": "PA",
      "spec": ["S8"]
    },
    {
      "id": "CL",
      "title": "Watch mode for the command line",
      "areas": ["cli"],
      "owned": ["crates/inkwell/"],
      "shared": ["CHANGELOG.md"],
      "text": "`inkwell --watch` stays and builds again when a file changes. Editors write a file twice when they save it: once is enough.",
      "spec": ["S4"]
    }
  ]
}
"#;

const PAGES: &str = r#"{
  "wave": "002-pages",
  "size": "lean",
  "goal": "The pages show pictures, and a run says what it did.",
  "base": "main",
  "lanes": [
    {
      "id": "OU",
      "title": "The folder for the pages, and the last line",
      "areas": ["cli"],
      "owned": ["crates/inkwell/"],
      "text": "Say at the end how many pages are new. What happens to files that are there already is in S5.",
      "spec": ["S5", "S6"]
    },
    {
      "id": "PI",
      "title": "Pictures beside the text",
      "areas": ["core", "html"],
      "owned": ["crates/inkwell-core/", "crates/inkwell-html/src/render.rs"],
      "text": "A picture that stands alone in its paragraph goes beside the text that follows.",
      "spec": ["S9"]
    },
    {
      "id": "DA",
      "title": "A dark page",
      "areas": ["html"],
      "owned": ["crates/inkwell-html/src/style.rs"],
      "text": "One more set of colors, chosen by what the system says.",
      "spec": ["S11"],
      "off": true
    },
    {
      "id": "CO",
      "title": "Colors for code on the dark page",
      "areas": ["html"],
      "owned": ["crates/inkwell-html/src/code.rs"],
      "text": "Colors that can be read on both pages.",
      "after": "DA",
      "off": true
    }
  ]
}
"#;
