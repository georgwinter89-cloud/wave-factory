//! Which commits the invented wave made, and when.

use super::changes::{self as patches, Made, made};
use super::pictures;
use super::story::{CL, HT, PA, WAVE};

pub const KEEP_MARKER: &str = "Keep the marker of an empty item";
pub const ONE_INDENT: &str = "Name the indent once";
pub const ITEM_INDENT: &str = "Take the indent of an item from its level";

/// The commits, with the minutes at which the lanes and the joining ended; of HT also when its last fixer began.
pub fn commits(pa: f64, cl: f64, (ht, ht_end): (f64, f64), merged: f64) -> Vec<Made> {
    let join = |id: &str| format!("Merge branch 'lane/{id}-{WAVE}' into int/{WAVE}");
    vec![
        made(
            "",
            pa - 7.0,
            "d17c0b2",
            "",
            "A table may be wider than the text",
            &[("factory/OPEN.md", patches::LATER)],
        ),
        made(
            "PA",
            pa - 6.0,
            "3a91c04",
            "build PA",
            PA.title,
            &[
                (PA.file, patches::LISTS),
                ("crates/inkwell-core/src/tree.rs", patches::TREE),
                ("crates/inkwell-core/tests/nested.rs", patches::NESTED),
            ],
        ),
        made(
            "PA",
            pa - 1.8,
            "5d02b7e",
            "fix PA",
            KEEP_MARKER,
            &[
                (PA.file, patches::MARKER),
                ("crates/inkwell-core/tests/lists.rs", patches::MARKER_TEST),
            ],
        ),
        made(
            "CL",
            cl - 4.0,
            "9be4410",
            "build CL",
            CL.title,
            &[
                (CL.file, patches::WATCH),
                ("crates/inkwell/src/main.rs", patches::MAIN),
            ],
        ),
        made(
            "HT",
            ht - 6.0,
            "71fd3c2",
            "build HT",
            HT.title,
            &[
                (HT.file, patches::RENDER),
                ("crates/inkwell-html/src/escape.rs", patches::ESCAPE),
                (pictures::FILE, pictures::PATCH),
            ],
        ),
        made(
            "HT",
            ht - 1.8,
            "c06a915",
            "fix HT",
            ONE_INDENT,
            &[(HT.file, patches::INDENT)],
        ),
        made(
            "HT",
            ht_end - 0.1,
            "e81d5f7",
            "fix HT last",
            ITEM_INDENT,
            &[(HT.file, patches::ITEM_INDENT)],
        ),
        made("IN", merged, "e4410a7", "build IN", &join("PA"), &[]),
        made("IN", merged + 0.4, "18c9d3f", "build IN", &join("CL"), &[]),
        made(
            "IN",
            merged + 0.8,
            "b27e650",
            "build IN",
            &join("HT"),
            &[
                ("crates/inkwell/Cargo.toml", patches::CARGO),
                ("factory/CONTRACTS.md", patches::CONTRACTS),
            ],
        ),
    ]
}
