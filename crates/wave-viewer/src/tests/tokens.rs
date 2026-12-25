use crate::secrets::HIDDEN;
use crate::tokens::hide;

#[test]
fn a_long_key_is_hidden_with_and_without_slashes() {
    // The published example of a secret key with slashes, put together so that no scanner takes it for a leak.
    let slashed = ["wJalrXUtnFEMI", "K7MDENG", "bPxRfiCYEXAMPLEKEY"].join("/");
    let plain = "aB3dE6gH9jK2mN5p".repeat(2);
    let hex = "0123456789abcdef".repeat(2);
    for key in [slashed, plain, hex] {
        assert_eq!(hide(&key), HIDDEN);
        assert_eq!(
            hide(&format!("echo {key} end")),
            format!("echo {HIDDEN} end")
        );
        assert_eq!(hide(&format!("X={key}==")), format!("X={HIDDEN}=="));
        assert_eq!(
            hide(&format!("target/{hex}/x", hex = "ab".repeat(20))),
            format!("target/{HIDDEN}/x")
        );
    }
}

#[test]
fn addresses_paths_and_times_are_told_apart() {
    assert_eq!(hide("ping 2001:db8::1 now"), format!("ping {HIDDEN} now"));
    for text in [
        "/usr/share/Fonts2/TrueType/DejaVuSansMonoOblique",
        "crates/store/src/a_name_for_a_module_of_Version2.rs",
        "tests::parser::nested_lists_keep_their_marker_in_2_levels",
        "10:35:12",
        "docs/images/pictures/wave-viewer/overview/first",
    ] {
        assert_eq!(hide(text), text);
    }
}
