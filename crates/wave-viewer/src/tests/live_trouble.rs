//! What the live board says when git cannot be read, or when a look at the files breaks.

use super::live::{Page, shown_runs};
use super::{Disk, RUN, agent, args, git};
use crate::live::{Watch, attend};
use crate::say::Key;

#[test]
fn a_project_git_cannot_read_says_why_no_commits_come() {
    let d = Disk::without_git();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    let sent = p.look(3);
    assert!(sent.contains(&"notes".to_string()), "{sent:?}");
    assert_eq!(p.state().notes[0].key, Key::NoGit);

    // Another run whose wave nobody knows: git is not asked for it, and what it said of the first is over.
    d.run(&d.root(), "wf_02", &[agent(7, "build CL", "Build", 0, 60)]);
    p.look(20);
    assert_eq!(shown_runs(&p).as_deref(), Some("wf_02"));
    assert_eq!(p.state().notes, []);
}

#[test]
fn the_word_about_git_goes_once_git_can_be_read() {
    let d = Disk::without_git();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    d.launched(&d.root(), RUN, args("small", &d.root(), &[("PA", "")]));
    let mut p = Page::new(&d, None);
    p.look(3);
    assert_eq!(p.state().notes[0].key, Key::NoGit);
    std::fs::remove_file(d.root().join(".git")).unwrap();
    git(&d.root(), &["init", "-q", "-b", "main"]);
    assert!(p.look(30).contains(&"notes".to_string()));
    assert_eq!(p.state().notes, []);
}

#[test]
fn a_look_that_breaks_is_told_and_the_watch_begins_again() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let mut p = Page::new(&d, Some(RUN));
    let calm = attend(&mut p.watch, &p.shared, &p.tx, Watch::step);
    let pause = attend(&mut p.watch, &p.shared, &p.tx, |_, _, _| {
        panic!("an invented break")
    });
    assert!(pause > calm);
    assert_eq!(p.state().notes[0].key, Key::LiveBroke);
    assert!(p.look(1).contains(&"notes".to_string()));
    let s = p.state();
    assert_eq!(
        (s.run.unwrap().id, s.events.len()),
        (RUN.to_string(), 3),
        "each event once"
    );
}

#[test]
fn a_break_is_told_until_the_view_works_again() {
    let d = Disk::configured();
    d.run(&d.root(), RUN, &[agent(1, "build PA", "Build", 0, 60)]);
    let mut p = Page::new(&d, Some(RUN));
    attend(&mut p.watch, &p.shared, &p.tx, |_, _, _| {
        panic!("an invented break")
    });
    let told = |p: &Page| p.state().notes.iter().map(|n| n.key).collect::<Vec<_>>();
    // The first look begins the wave anew, and a page that opens again reads its notes from there.
    assert!(p.look(1).contains(&"reload".to_string()));
    assert_eq!(told(&p), [Key::LiveBroke]);
    p.look(100);
    assert_eq!(told(&p), [Key::LiveBroke], "commits were read since");
    p.look(500);
    assert_eq!(told(&p), []);
}
