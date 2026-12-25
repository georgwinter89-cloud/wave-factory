use super::{Disk, RUN, T0, append, args, call, lines, result, told};
use crate::launch::{Launch, Launches, args_of};
use serde_json::{Value, json};
use wave_factory::transcripts::script::with_args;

struct Desk {
    disk: Disk,
    seen: Launches,
}

impl Desk {
    fn new(lines_: &[Value]) -> Self {
        let disk = Disk::configured();
        disk.write(&disk.desk(&disk.root()), &lines(lines_));
        let seen = Launches::default();
        Desk { disk, seen }
    }

    fn find(&mut self, run: &str) -> Option<Launch> {
        self.seen.find(&self.disk.desk(&self.disk.root()), run)
    }

    fn goes_on(&self, more: &[Value]) {
        append(&self.disk.desk(&self.disk.root()), &lines(more));
    }
}

fn plan() -> Value {
    args("small", "/home/alice/notes".as_ref(), &[("PA", "")])
}

fn start(t: i64, id: &str, input: Value) -> Value {
    call(t, id, "Workflow", input)
}

fn named(t: i64, id: &str, run: &str) -> Value {
    result(t, id, &format!("Started.\nRun ID: {run}\n"), false)
}

#[test]
fn the_arguments_may_be_an_object_or_a_text() {
    for input in [
        json!({ "args": plan() }),
        json!({ "args": plan().to_string() }),
    ] {
        let mut d = Desk::new(&[start(1, "toolu_1", input), named(2, "toolu_1", RUN)]);
        let l = d.find(RUN).unwrap();
        assert_eq!((l.t, l.args), (T0 + 1000, Some(plan())));
        assert_eq!(d.find("wf_99"), None);
    }
}

#[test]
fn a_resumed_run_keeps_the_arguments_it_had() {
    let mut d = Desk::new(&[
        start(1, "toolu_1", json!({ "args": plan() })),
        named(2, "toolu_1", "wf_01"),
        start(9, "toolu_2", json!({ "resumeFromRunId": "wf_01" })),
        named(10, "toolu_2", "wf_02"),
        start(11, "toolu_3", json!({ "resumeFromRunId": "wf_77" })),
        named(12, "toolu_3", "wf_03"),
    ]);
    let l = d.find("wf_02").unwrap();
    assert_eq!((l.t, l.args), (T0 + 9000, Some(plan())));
    assert_eq!(d.find("wf_03").unwrap().args, None, "nobody knows that run");
}

#[test]
fn the_run_may_be_named_beside_the_answer() {
    let mut answer = result(2, "toolu_1", "Started.", false);
    answer["toolUseResult"] = json!({ "runId": RUN });
    let mut d = Desk::new(&[start(1, "toolu_1", json!({ "args": plan() })), answer]);
    assert_eq!(d.find(RUN).unwrap().args, Some(plan()));
}

#[test]
fn an_answer_may_come_later_or_name_no_run() {
    let mut d = Desk::new(&[
        told(0, "human", "Go."),
        start(1, "toolu_1", json!({ "args": plan() })),
        start(2, "toolu_2", json!({ "args": {} })),
        result(3, "toolu_2", "refused", true),
    ]);
    assert_eq!(d.find(RUN), None);
    d.goes_on(&[named(4, "toolu_1", RUN)]);
    assert_eq!(d.find(RUN).unwrap().t, T0 + 1000);
}

/// A script with these arguments inside, as `wave-factory resume` writes it.
fn script(args: &Value) -> String {
    with_args("//\nconst A = checkArgs(args)\n", args).unwrap()
}

#[test]
fn a_script_may_bring_its_arguments() {
    let mut d = Desk::new(&[]);
    let file = d.disk.base().join("002-search.resume.js");
    d.disk.write(&file, &script(&plan()));
    super::changed_at(&file, T0);
    d.goes_on(&[
        start(1, "toolu_1", json!({ "scriptPath": file })),
        named(2, "toolu_1", "wf_01"),
    ]);
    let l = d.find("wf_01").unwrap();
    assert_eq!((l.args, l.script), (Some(plan()), Some(file.clone())));
    // `resume` was asked again and wrote the same answers once more.
    super::changed_at(&file, T0 + 5000);
    d.goes_on(&[
        start(3, "toolu_2", json!({ "scriptPath": file })),
        named(4, "toolu_2", "wf_02"),
    ]);
    let l = d.find("wf_02").unwrap();
    assert_eq!(l.args, Some(plan()));
    // Without the file nobody knows, but the record keeps the script as it ran.
    std::fs::remove_file(&file).unwrap();
    d.goes_on(&[
        start(5, "toolu_3", json!({ "scriptPath": file })),
        named(6, "toolu_3", "wf_03"),
    ]);
    let l = d.find("wf_03").unwrap();
    assert_eq!(l.args, None);
    let record = json!({ "script": script(&plan()), "args": null });
    assert_eq!(args_of(Some(&record), Some(&l)), Some(plan()));
    assert_eq!(
        args_of(Some(&json!({ "args": plan() })), None),
        Some(plan())
    );
    assert_eq!(
        args_of(Some(&json!({ "script": "return 1" })), Some(&l)),
        None
    );
}
