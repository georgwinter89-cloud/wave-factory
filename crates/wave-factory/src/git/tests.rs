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
