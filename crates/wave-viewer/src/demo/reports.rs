//! What the builders of the invented lanes report.

use super::answers::work;
use super::pictures;
use super::story::{CL, HT, PA};
use serde_json::{Value, json};

pub fn pa_report() -> Value {
    work(
        "The parser keeps the levels of a list. `ListItem` has `children`, and after 32 levels everything is an item of the \
         deepest list.\n\nThe old parser stays as it is: nothing calls it any more.",
        &[
            PA.file,
            "crates/inkwell-core/src/tree.rs",
            "crates/inkwell-core/tests/nested.rs",
        ],
        "cargo test -p inkwell-core",
        "46 before, 48 after",
        "3a91c04",
        json!({ "later": ["`old_parser.rs` can go once nobody compares with it."] }),
    )
}

pub fn cl_report() -> Value {
    work(
        "`inkwell --watch` builds again when a file changes. An editor that writes twice causes one build.",
        &[CL.file, "crates/inkwell/src/main.rs"],
        "cargo test -p inkwell",
        "19 before, 23 after",
        "9be4410",
        json!({
            "for_owner": ["Should `--watch` also open the page in the browser? Now it only builds."],
            "tests": [
                { "run": "cargo test -p inkwell", "result": "23 passed" },
                { "run": "wave-factory device hold pi -- ssh pi inkwell --watch", "result": "rebuilt 3 pages in 12 ms" },
            ],
        }),
    )
}

pub fn ht_report() -> Value {
    work(
        "A nested list is written inside its item. Quotes in a text are escaped, too.",
        &[HT.file, "crates/inkwell-html/src/escape.rs", pictures::FILE],
        "cargo test -p inkwell-html",
        "29 before, 31 after",
        "71fd3c2",
        json!({ "for_lanes": [{
            "lane": "CL", "file": "crates/inkwell/Cargo.toml", "need": "Turn on the feature `nested` of inkwell-html.",
        }] }),
    )
}
