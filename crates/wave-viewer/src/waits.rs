//! Background runs and the waits for them. An agent starts a long run detached and then waits for its process in
//! pieces (`timeout 560 tail --pid=…`): a wait that ends before its time is up means that the run is over. Which run a wait is for
//! is said here alone: the board, the counts and the locks of a replay read it from the event.

use crate::say::Say;

/// How a command waits for a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    pub limit: Limit,
    /// The process, when the command names it by its number.
    pub pid: Option<u32>,
}

/// How long: without a limit, or for so many milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    Open,
    Until(i64),
}

pub fn wait_of(cmd: &str) -> Option<Wait> {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    let number = |x: &&str| pid(x.trim_matches(['"', '\'', ';', ')']));
    let on_macos = |two: &[&str]| two[0].ends_with("wave-factory") && two[1] == "await";
    if let Some(at) = w.windows(2).rposition(on_macos) {
        let told = w[at..].iter().position(|x| *x == "--seconds");
        let time = told.and_then(|i| seconds(w.get(at + i + 1)?.trim_end_matches([';', ')'])));
        return Some(Wait {
            limit: time.map_or(Limit::Open, |s| Limit::Until((s * 1000.0) as i64)),
            pid: w.get(at + 2).and_then(number),
        });
    }
    let flag = w.iter().rposition(|x| x.starts_with("--pid"))?;
    let named = match &w[flag]["--pid".len()..] {
        "" => w.get(flag + 1).copied(),
        rest => rest.strip_prefix('='),
    };
    Some(Wait {
        limit: limit_of(&w[flag.saturating_sub(6)..flag]),
        pid: named.as_ref().and_then(number),
    })
}

/// The limit that `timeout` sets, from the words before the flag.
fn limit_of(before: &[&str]) -> Limit {
    let Some(i) = before.iter().rposition(|x| x.ends_with("timeout")) else {
        return Limit::Open;
    };
    // The last number before the command: `timeout -k 5 540 tail …`.
    before[i + 1..]
        .iter()
        .rev()
        .find_map(|x| seconds(x))
        // `timeout 0` waits without a limit.
        .filter(|s| *s > 0.0)
        .map_or(Limit::Open, |s| Limit::Until((s * 1000.0) as i64))
}

/// A duration as `timeout` and `sleep` take it, in seconds: `540`, `1.5m`, `2h`, `1d`.
pub fn seconds(x: &str) -> Option<f64> {
    if !x.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None; // a number may also be called `inf` or `nan`
    }
    let units = [('s', 1.0), ('m', 60.0), ('h', 3600.0), ('d', 86_400.0)];
    let (n, unit) = units
        .iter()
        .find_map(|(c, unit)| Some((x.strip_suffix(*c)?, *unit)))
        .unwrap_or((x, 1.0));
    n.parse::<f64>().ok().map(|n| n * unit)
}

/// Whether the awaited run is over, from how long the wait took. A failed or cut-off call proves nothing.
pub fn over(wait: Option<Wait>, took: i64, error: bool) -> bool {
    match wait.map(|w| w.limit) {
        _ if error => false,
        None => false,
        Some(Limit::Open) => true,
        Some(Limit::Until(ms)) => took < ms.saturating_sub(1500),
    }
}

/// The number of the process, when that is all there is: what `… & echo $!` prints.
pub fn pid(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

/// A run in the background, from its call on.
struct Run {
    call: String,
    say: Say,
    /// Whether an event tells of it. The board does not know the others.
    is_shown: bool,
    pid: Option<u32>,
    is_over: bool,
}

/// The runs of one actor in the background, in the order of their calls.
#[derive(Default)]
pub struct Runs(Vec<Run>);

impl Runs {
    pub fn begin(&mut self, call: String, say: Say, is_shown: bool) {
        self.0.push(Run {
            call,
            say,
            is_shown,
            pid: None,
            is_over: false,
        });
    }

    /// Its call was answered; the answer may be the number of its process.
    pub fn answered(&mut self, call: &str, pid: Option<u32>) {
        if let Some(run) = self.run(call) {
            run.pid = pid;
        }
    }

    pub fn end(&mut self, call: &str) {
        if let Some(run) = self.run(call) {
            run.is_over = true;
        }
    }

    fn run(&mut self, call: &str) -> Option<&mut Run> {
        self.0.iter_mut().rfind(|r| r.call == call)
    }

    /// How many have begun: a wait is never for one that begins after it.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// The call and the words of the run that a wait is for, of the first `count`: the one whose process it names, also when that is
    /// over already. Else nobody says it, and it is taken to be for the newest one not known to be over; one that the board knows
    /// comes first.
    pub fn awaited(&self, count: usize, wait: Option<Wait>) -> Option<(&str, &Say)> {
        let runs = &self.0[..count];
        let pid = wait.and_then(|w| w.pid);
        let named = runs.iter().rfind(|r| pid.is_some() && r.pid == pid);
        let open = || runs.iter().filter(|r| !r.is_over);
        let run = named
            .or_else(|| open().rfind(|r| r.is_shown))
            .or_else(|| open().next_back())?;
        Some((&run.call, &run.say))
    }
}
