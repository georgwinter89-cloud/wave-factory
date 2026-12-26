//! `talk await`: waiting for the answer to a question that was asked before.

use super::deliver::Session;
use super::{command, record, talk, until_said, world};
use crate::harness::{World, finish, spawn};

/// PA has asked PB, and gone on with other work.
fn asked() -> World {
    let w = world();
    talk(&w, "build PA", &["ask", "--to", "PB", "What is it called?"]).expect(0, &[]);
    w
}

#[test]
fn an_agent_can_wait_for_the_answer_to_a_question_it_has_asked_before() {
    let w = asked();
    let waiter = spawn(&mut command(&w, "build PA", &["await", "1"]));
    talk(&w, "build PB", &["answer", "1", "parse"]).expect(0, &[]);
    let ran = finish(waiter).expect(0, &["answer to question 1, from build PB"]);
    assert!(ran.out.ends_with("    parse\n"), "{}", ran.out);
    assert_eq!(record(&w).len(), 2, "it asks nothing once more");
}

/// A fixer takes over from the builder, whose question it did not ask itself.
#[test]
fn each_agent_of_the_lane_gets_every_answer_that_is_there_at_once() {
    let w = asked();
    talk(&w, "build PB", &["answer", "1", "parse"]).expect(0, &[]);
    talk(&w, "desk", &["answer", "1", "parse it is"]).expect(0, &[]);
    for who in ["build PA", "build PA", "fix PA", "build PA retry"] {
        let args = ["await", "1", "--minutes", "9"];
        talk(&w, who, &args).expect(0, &["from build PB", "    parse it is"]);
    }
}

#[test]
fn an_answer_comes_once_from_the_hook_and_from_the_command_whenever_it_is_called() {
    let s = Session::new();
    s.agent("a1", "build PA");
    s.say("build PA", &["ask", "--to", "PB", "What is it called?"]);
    s.say("build PB", &["answer", "1", "parse"]);
    assert!(s.news("a1").contains("> parse"));
    talk(&s.w, "build PA", &["await", "1"]).expect(0, &["    parse"]);

    s.say("build PA", &["ask", "--to", "PB", "And yours?"]);
    s.say("build PB", &["answer", "3", "print"]);
    talk(&s.w, "build PA", &["await", "3"]).expect(0, &["    print"]);
    assert_eq!(s.news("a1"), "", "the command has printed it");
    assert_eq!(s.held("a1"), "");
}

#[test]
fn it_ends_with_its_time_in_the_words_of_ask() {
    let w = asked();
    let late = talk(&w, "build PA", &["await", "1", "--minutes", "0.001"]);
    let late = late.expect(1, &["no answer yet to question 1", "most careful way"]);
    let args = ["ask", "--to", "PB", "--wait", "0.001", "x"];
    let asked = talk(&w, "build PA", &args).expect(1, &[]);
    assert_eq!(late.err.replace("question 1", "question 2"), asked.err);
    for minutes in ["0", "-1", "9.1", "NaN", "inf"] {
        let minutes = format!("--minutes={minutes}");
        let ran = talk(&w, "build PA", &["await", "1", &minutes]);
        ran.expect(2, &["--minutes", "at most 9 minutes"]);
    }
}

#[test]
fn only_a_question_of_its_own_lane_can_be_waited_for() {
    let w = asked();
    talk(&w, "build PA", &["tell", "--to", "PB", "x"]).expect(0, &[]);
    talk(&w, "desk", &["ask", "--to", "PB", "x"]).expect(0, &[]);
    for (who, number, code, words) in [
        ("build PA", "7", 2, "message 7 is not there"),
        ("build PA", "2", 2, "message 2 is no question"),
        ("build PB", "1", 1, "question 1 is from lane PA"),
        ("build PA", "3", 1, "question 3 is from the desk"),
        ("desk", "1", 1, "question 1 is from lane PA"),
        ("check PA safety", "1", 1, "only builders"),
    ] {
        talk(&w, who, &["await", number]).expect(code, &[words]);
    }
    talk(&w, "build PB", &["answer", "3", "for the desk"]).expect(0, &[]);
    talk(&w, "desk", &["await", "3"]).expect(0, &["for the desk"]);
    let ran = spawn(&mut command(&w, "desk", &["wait"]));
    until_said(&w, 4);
    talk(&w, "build PB", &["tell", "--to", "desk", "news"]).expect(0, &[]);
    let ran = finish(ran).expect(0, &["news"]);
    assert!(!ran.out.contains("for the desk"), "{}", ran.out);
}
