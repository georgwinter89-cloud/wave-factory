use super::*;

const KEY: &str = "PREFIX";

/// Setting it gives a text that says the same and `env.PREFIX`, and holds the old one around the new piece.
fn added(text: &str) -> String {
    let new = set(text, KEY, "/home/alice/My \"P\"").unwrap();
    let mut wanted: Value = serde_json::from_str(text).unwrap();
    wanted["env"][KEY] = "/home/alice/My \"P\"".into();
    let got: Value = serde_json::from_str(&new).unwrap_or_else(|e| panic!("{e}\n{new}"));
    assert_eq!(got, wanted, "{new}");
    let same = text.bytes().zip(new.bytes()).take_while(|(a, b)| a == b);
    let rest = &text[same.count()..];
    assert!(new.ends_with(rest.trim_start()), "{text}\n{new}");
    new
}

const ODD: &str = "{\n    \"z\": \"// no comment { \\\" , \",\n    \"env\" : {\"B\": \"1\", \"A\":\"/* x */\"},\n\
                   \n    \"a\": {\"env\": {\"PREFIX\": [1, {\"b\": -1.5e3}, null]}},\"m\":true  }  \n";

#[test]
fn every_other_byte_stays() {
    let new = added(ODD);
    let piece = ", \"PREFIX\": \"/home/alice/My \\\"P\\\"\"";
    assert_eq!(new.replacen(piece, "", 1), ODD);
    assert_eq!(remove(&new, KEY).unwrap(), ODD);
    let other = set(&new, KEY, "/x").unwrap();
    assert_eq!(remove(&other, KEY).unwrap(), ODD);
    assert_eq!(set(&other, KEY, "/x").unwrap(), other);
    // The first and the only one go as cleanly as the last.
    let first = "{\"env\": {\"PREFIX\": \"/x\", \"B\": 1}}";
    assert_eq!(remove(first, KEY).unwrap(), "{\"env\": {\"B\": 1}}");
    let only = "{\r\n  \"env\": {\r\n    \"PREFIX\": \"/x\"\r\n  }\r\n}";
    assert_eq!(remove(only, KEY).unwrap(), "{\r\n  \"env\": {}\r\n}");
}

#[test]
fn the_entry_looks_like_its_neighbours() {
    assert_eq!(
        set("{}\n", "K", "/x").unwrap(),
        "{\n  \"env\": {\n    \"K\": \"/x\"\n  }\n}\n"
    );
    assert_eq!(
        set("{\n\t\"a\": 1\n}", "K", "/x").unwrap(),
        "{\n\t\"a\": 1,\n\t\"env\": {\n\t\t\"K\": \"/x\"\n\t}\n}"
    );
    assert_eq!(
        set("{\n    \"env\": {}\n}", "K", "/x").unwrap(),
        "{\n    \"env\": {\n        \"K\": \"/x\"\n    }\n}"
    );
    assert_eq!(
        set("{\n  \"env\": {\n    \"A\": \"1\"\n  }\n}", "K", "/x").unwrap(),
        "{\n  \"env\": {\n    \"A\": \"1\",\n    \"K\": \"/x\"\n  }\n}"
    );
    for text in [
        "{\"a\": 1}",
        "{ }",
        "{\"env\":{}}",
        "{\"a\":[],\"env\":{\"b\":{}}}",
        " {\"a\":\"\\\\\"}",
    ] {
        added(text);
    }
}

#[test]
fn what_cannot_be_changed_safely_is_refused() {
    for (text, why) in [
        ("", "empty"),
        ("{\"a\": 1,}", "no valid JSON"),
        ("{} // mine", "no valid JSON"),
        ("[]", "no JSON object"),
        ("{\"env\": []}", "`env` is no object"),
        ("{\"env\": {}, \"env\": {}}", "\"env\" twice"),
        (
            "{\"env\": {\"PREFIX\": \"a\", \"\\u0050REFIX\": \"b\"}}",
            "\"PREFIX\" twice",
        ),
    ] {
        for said in [set(text, KEY, "/x"), remove(text, KEY)] {
            let said = said.unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
    }
    assert_eq!(value(ODD, KEY), Ok(None), "only the one in `env` counts");
    assert_eq!(value(ODD, "B"), Ok(Some("1".into())));
}

/// The lists of `text` longer by these; every other value is the same.
fn longer(text: &str, more: &[(&str, &[&str])]) -> String {
    let more: Vec<(&str, Vec<String>)> = more
        .iter()
        .map(|(key, list)| (*key, list.iter().map(|t| t.to_string()).collect()))
        .collect();
    let lists: Vec<(&str, &[String])> = more.iter().map(|(key, l)| (*key, &**l)).collect();
    extend(text, "permissions", &lists).unwrap_or_else(|e| panic!("{e}: {text}"))
}

#[test]
fn a_list_grows_in_the_layout_it_has() {
    let two = [("allow", &["x \"[1]\"", "y"][..])];
    for (text, want) in [
        (
            "{}\n",
            "{\n  \"permissions\": {\n    \"allow\": [\n      \"x \\\"[1]\\\"\",\n      \"y\"\n    ]\n  }\n}\n",
        ),
        (
            "{\n\t\"a\": 1\n}",
            "{\n\t\"a\": 1,\n\t\"permissions\": {\n\t\t\"allow\": [\n\t\t\t\"x \\\"[1]\\\"\",\n\t\t\t\"y\"\n\t\t]\n\t}\n}",
        ),
        (
            "{\"permissions\":{\"allow\":[\"a\",\"b\"]}}",
            "{\"permissions\":{\"allow\":[\"a\",\"b\",\"x \\\"[1]\\\"\",\"y\"]}}",
        ),
        (
            "{\"permissions\": {\"allow\": [\"a\"]}}",
            "{\"permissions\": {\"allow\": [\"a\", \"x \\\"[1]\\\"\", \"y\"]}}",
        ),
        (
            "{\"permissions\": {\"allow\": []}}",
            "{\"permissions\": {\"allow\": [\"x \\\"[1]\\\"\", \"y\"]}}",
        ),
        // The line ends of another system.
        (
            "{\r\n  \"permissions\": {\r\n    \"allow\": [\r\n      \"a ]\"\r\n    ]\r\n  }\r\n}",
            "{\r\n  \"permissions\": {\r\n    \"allow\": [\r\n      \"a ]\",\r\n      \"x \\\"[1]\\\"\",\r\n      \"y\"\r\n    ]\r\n  }\r\n}",
        ),
    ] {
        assert_eq!(longer(text, &two), want);
    }
    // Several lists at once, and one that gets nothing is not made.
    let several = longer(
        "{\"b\": 1}",
        &[("ask", &["a"]), ("allow", &[]), ("dirs", &["d"])],
    );
    let several: Value = serde_json::from_str(&several).unwrap();
    let want = serde_json::json!({"b": 1, "permissions": {"ask": ["a"], "dirs": ["d"]}});
    assert_eq!(several, want);
}

#[test]
fn an_env_goes_only_when_it_is_empty() {
    for (text, want) in [
        ("{\"env\": {}}", "{}"),
        ("{\"a\": 1, \"env\": { }}", "{\"a\": 1}"),
        ("{\"env\": {\"A\": \"1\"}}", "{\"env\": {\"A\": \"1\"}}"),
        ("{\"a\": 1}", "{\"a\": 1}"),
    ] {
        assert_eq!(remove_empty_env(text).unwrap(), want);
    }
}
