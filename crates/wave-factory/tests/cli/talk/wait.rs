//! `talk ask --wait` and the desk's `talk wait`: what ends them, and what they print.

use super::{command, record, talk, until_said, world};
use crate::harness::{finish, spawn};

#[test]
fn whoever_waits_gets_the_answer_as_soon_as_it_is_there() {
    let w = world();
    let args = ["ask", "--to", "PB", "--wait", "9", "What is it called?"];
    let asker = spawn(&mut command(&w, "build PA", &args));
    until_said(&w, 1);
    talk(&w, "build PB", &["answer", "1", "parse"]).expect(0, &[]);
    let ran = finish(asker).expect(0, &["question 1 to lane PB"]);
    assert!(ran.out.contains("answer to question 1, from build PB"));
    assert!(ran.out.ends_with("    parse\n"), "{}", ran.out);
}

#[test]
fn a_wait_without_an_answer_ends_with_its_time() {
    let w = world();
    let args = ["ask", "--to", "PB", "--wait", "0.001", "What is it called?"];
    talk(&w, "build PA", &args).expect(
        1,
        &[
            "question 1",
            "no answer yet",
            "most careful way",
            "what you assumed",
        ],
    );
    for wait in ["0", "-1", "9.1", "NaN", "inf"] {
        let wait = format!("--wait={wait}");
        talk(&w, "build PA", &["ask", "--to", "PB", &wait, "x"]).expect(2, &["at most 9 minutes"]);
    }
    assert_eq!(record(&w).len(), 1, "a wrong time asks nothing");
}

/// The end of the wait wakes the desk, so it must neither miss a message nor come twice for the same one.
#[test]
fn the_desk_s_wait_ends_with_each_message_for_it_once() {
    let w = world();
    let wait = || spawn(&mut command(&w, "desk", &["wait"]));
    // A question to a lane that is still young wakes nobody.
    talk(&w, "build PA", &["ask", "--to", "PB", "for a lane"]).expect(0, &[]);
    let desk = wait();
    talk(&w, "build PA", &["ask", "--to", "desk", "for you"]).expect(0, &[]);
    let ran = finish(desk).expect(0, &["for you", "talk answer 2 --wave 001-parser"]);
    assert!(!ran.out.contains("for a lane"), "{}", ran.out);
    talk(&w, "desk", &["show", "--open"]).expect(0, &["for a lane", "for you"]);

    let desk = wait();
    talk(
        &w,
        "build PB",
        &["tell", "--to", "all", "the name is parse"],
    )
    .expect(0, &[]);
    let ran = finish(desk).expect(0, &["the name is parse"]);
    assert!(!ran.out.contains("for you"), "{}", ran.out);

    // What the desk has asked is answered, and what it says itself is no news.
    talk(&w, "desk", &["ask", "--to", "PB", "by the desk"]).expect(0, &[]);
    let desk = wait();
    talk(&w, "build PB", &["answer", "4", "for the desk"]).expect(0, &[]);
    let ran = finish(desk).expect(0, &["for the desk"]);
    assert!(!ran.out.contains("by the desk"), "{}", ran.out);
}

#[test]
fn a_question_to_a_lane_reaches_the_desk_when_nobody_answers() {
    let w = world();
    talk(&w, "build PA", &["ask", "--to", "PB", "settled"]).expect(0, &[]);
    talk(&w, "build PB", &["answer", "1", "yes"]).expect(0, &[]);
    talk(&w, "build PA", &["ask", "--to", "PB", "forgotten"]).expect(0, &[]);
    let wait = || spawn(&mut command(&w, "desk", &["wait", "--after", "0"]));
    let ran = finish(wait()).expect(0, &["forgotten", "no answer yet"]);
    assert!(!ran.out.contains("settled"), "{}", ran.out);
    // It was printed, so only the next one ends the wait.
    let desk = wait();
    talk(&w, "build PB", &["ask", "--to", "PA", "the next"]).expect(0, &[]);
    let ran = finish(desk).expect(0, &["the next"]);
    assert!(!ran.out.contains("forgotten"), "{}", ran.out);
}

/// The desk that waits for an answer itself has read it.
#[test]
fn an_answer_the_desk_has_waited_for_does_not_wake_it_again() {
    let w = world();
    let args = ["ask", "--to", "PB", "--wait", "9", "x"];
    let desk = spawn(&mut command(&w, "desk", &args));
    until_said(&w, 1);
    talk(&w, "build PB", &["answer", "1", "got already"]).expect(0, &[]);
    finish(desk).expect(0, &["got already"]);
    talk(&w, "build PB", &["tell", "--to", "desk", "news"]).expect(0, &[]);
    let ran = talk(&w, "desk", &["wait"]).expect(0, &["news"]);
    assert!(!ran.out.contains("got already"), "{}", ran.out);
}
