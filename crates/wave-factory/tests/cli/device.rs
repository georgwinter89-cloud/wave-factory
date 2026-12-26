use crate::harness::{PLAIN, Ran, World, finish, first_word, pid_in, runs, send, until, wait_for};
use std::time::{Duration, Instant};

fn world() -> World {
    World::new(&format!(
        "{PLAIN}[[device]]\nname = \"board\"\nnote = \"on the shelf\"\n[[device]]\nname = \"phone\"\n"
    ))
}

fn hold(w: &World, device: &str, minutes: &str, script: &str) -> Ran {
    w.run(&[
        "device",
        "hold",
        device,
        "--who",
        "PA",
        "--minutes",
        minutes,
        "--",
        "sh",
        "-c",
        script,
    ])
}

#[test]
fn the_command_runs_and_its_exit_code_comes_back() {
    let w = world();
    let ran = hold(&w, "board", "1", "echo \"on $WAVE_FACTORY_DEVICE\"; exit 5").expect(5, &[]);
    assert_eq!(
        ran.out, "on board\n",
        "nothing but the command's own output"
    );
}

#[test]
fn the_status_names_the_holder_and_another_user_waits() {
    let w = world();
    let script = &format!("echo $$ > pid; {}; echo done", until("go"));
    let args = [
        "device",
        "hold",
        "board",
        "--who",
        "alice",
        "--minutes",
        "1",
        "--",
        "sh",
        "-c",
        script,
    ];
    let first = w.start(&args);
    pid_in(&w.root.join("pid"));
    let status = w.run(&["device", "status"]).expect(0, &["phone: free"]);
    assert!(
        status.out.contains("board: held by alice (pid "),
        "{}",
        status.out
    );
    assert!(status.out.contains("(on the shelf)"));
    // The other device is not in the way.
    hold(&w, "phone", "1", "true").expect(0, &[]);
    let mut second = w.start(&[
        "device",
        "hold",
        "board",
        "--who",
        "PB",
        "--minutes",
        "1",
        "--",
        "test",
        "-e",
        "go",
    ]);
    let said = first_word(&mut second);
    assert!(
        said.contains("waiting for the device board: alice"),
        "{said}"
    );
    assert!(second.try_wait().unwrap().is_none(), "it waits");
    w.write("go", "");
    finish(first).expect(0, &["done"]);
    finish(second).expect(0, &[]);
    w.run(&["device", "status"]).expect(0, &["board: free"]);
}

#[test]
fn the_status_names_what_a_killed_hold_left_running() {
    let w = world();
    let script = &format!("echo $$ > pid; {}", until("go"));
    let args = "device hold board --who alice --minutes 1 -- sh -c";
    let mut args: Vec<&str> = args.split(' ').collect();
    args.push(script);
    let mut hold = w.start(&args);
    let command = pid_in(&w.root.join("pid"));
    let gone = format!("pid {}", hold.id());
    send(hold.id(), "KILL");
    hold.wait().unwrap();
    let held = "board: held by what alice left running when it ended: ";
    let ran = if cfg!(target_os = "macos") {
        let shell = format!("{command} bash");
        w.run(&["device", "status"]).expect(0, &[held, &shell])
    } else {
        let left = format!("{held}{command} sh");
        w.run(&["device", "status"]).expect(0, &[&left])
    };
    assert!(!ran.out.contains(&gone), "{}", ran.out);
    w.write("go", "");
    wait_for("the end of the command", || (!runs(command)).then_some(()));
    w.run(&["device", "status"]).expect(0, &["board: free"]);
}

#[test]
fn when_the_minutes_are_over_everything_it_started_ends() {
    let w = world();
    hold(&w, "board", "0.01", "sleep 60 & echo $! > pid; wait").expect(
        1,
        &[
            "0.01 minutes are over",
            "the lock of board is free",
            "on the device itself may still run",
        ],
    );
    let left = pid_in(&w.root.join("pid"));
    wait_for("the end of what it started", || (!runs(left)).then_some(()));
}

#[test]
fn term_ends_the_hold() {
    let w = world();
    let args = [
        "device",
        "hold",
        "board",
        "--who",
        "PA",
        "--minutes",
        "1",
        "--",
        "sh",
        "-c",
        "echo $$ > pid; sleep 60",
    ];
    let child = w.start(&args);
    let command = pid_in(&w.root.join("pid"));
    send(child.id(), "TERM");
    let sent = Instant::now();
    finish(child).expect(143, &[]);
    assert!(
        sent.elapsed() < Duration::from_secs(20),
        "it did not wait for the command's own end"
    );
    assert!(!runs(command));
}

#[test]
fn wrong_use_is_refused() {
    let w = world();
    hold(&w, "printer", "1", "true").expect(2, &["no device \"printer\"", "board, phone"]);
    for minutes in ["0", "-1", "nan", "inf"] {
        let minutes = format!("--minutes={minutes}");
        w.run(&[
            "device", "hold", "board", "--who", "PA", &minutes, "--", "true",
        ])
        .expect(2, &["--minutes"]);
    }
    w.run(&[
        "device",
        "hold",
        "board",
        "--who",
        " ",
        "--minutes",
        "1",
        "--",
        "true",
    ])
    .expect(2, &["--who"]);
    w.run(&[
        "device",
        "hold",
        "board",
        "--who",
        "PA",
        "--minutes",
        "1",
        "--",
        "no-such-program",
    ])
    .expect(2, &["cannot run no-such-program"]);
    let inner = format!(
        "'{}' device hold phone --who PA --minutes 1 -- true",
        env!("CARGO_BIN_EXE_wave-factory")
    );
    hold(&w, "board", "1", &inner).expect(2, &["inside a hold of board"]);
}
