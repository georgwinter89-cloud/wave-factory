use super::*;

#[test]
fn the_worktree_list_is_read_with_and_without_a_branch() {
    let text = "worktree /home/alice/parser\0HEAD aa11\0branch refs/heads/main\0\0\
                worktree /home/alice/parser-wt/001-core-PA\0HEAD bb22\0detached\0\0";
    let list = parse_worktrees(text);
    assert_eq!(list.len(), 2);
    assert_eq!(
        (list[0].branch.as_deref(), list[0].head.as_str()),
        (Some("main"), "aa11")
    );
    assert_eq!(
        list[1].path,
        PathBuf::from("/home/alice/parser-wt/001-core-PA")
    );
    assert_eq!(list[1].branch, None);
}

#[test]
fn the_agent_of_a_commit_is_read_from_its_last_paragraph() {
    for (message, agent) in [
        (
            "Read links\n\nWords.\n\nWave-Agent: build PA\n",
            Some("build PA"),
        ),
        (
            "Read links\n\nWave-Agent: fix IN post\nCo-Authored-By: Alice <alice@example.com>\n",
            Some("fix IN post"),
        ),
        (
            "Read links\n\nCo-Authored-By: Alice <alice@example.com>\nwave-agent:  build PA ",
            Some("build PA"),
        ),
        (
            "Two in one\n\nWave-Agent: build PA\nWave-Agent: fix PA\n",
            Some("fix PA"),
        ),
        (
            "With a line of dashes\n\n---\n\nWave-Agent: build PA\n",
            Some("build PA"),
        ),
        (
            "Cut off\n\nWave-Agent: build PA\n\nCo-Authored-By: Alice <alice@example.com>\n",
            None,
        ),
        ("Glued\nWave-Agent: build PA\n", None),
        ("Prose\n\nThe line Wave-Agent: build PA is missing.\n", None),
        ("Merge wave 001\n\nWave: 001-parser\n", None),
        ("Nobody\n\nWave-Agent:\n", None),
        ("", None),
    ] {
        assert_eq!(wave_agent(message).as_deref(), agent, "{message:?}");
    }
    let long = format!(
        "Long\n\n{}\nWave-Agent: build PA\n",
        "words and words\n".repeat(20_000)
    );
    assert_eq!(wave_agent(&long).as_deref(), Some("build PA"));
}
