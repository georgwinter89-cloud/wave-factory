//! Background runs and the waits for them. An agent starts a long run detached and then waits for its process in
//! pieces (`timeout 560 tail --pid=…`): a wait that ends before its time is up means that the run is over.

/// How a command waits for a process: not at all, without a limit, or for so many milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    No,
    Open,
    Until(i64),
}

pub fn wait_of(cmd: &str) -> Wait {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    let Some(pid) = w.iter().rposition(|x| x.starts_with("--pid")) else {
        return Wait::No;
    };
    let from = pid.saturating_sub(6);
    let Some(i) = w[from..pid].iter().rposition(|x| x.ends_with("timeout")) else {
        return Wait::Open;
    };
    // The last number before the command: `timeout -k 5 540 tail …`.
    w[from + i + 1..pid]
        .iter()
        .rev()
        .find_map(|x| seconds(x))
        // `timeout 0` waits without a limit.
        .filter(|s| *s > 0.0)
        .map_or(Wait::Open, |s| Wait::Until((s * 1000.0) as i64))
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
pub fn over(wait: Wait, took: i64, error: bool) -> bool {
    match wait {
        _ if error => false,
        Wait::No => false,
        Wait::Open => true,
        Wait::Until(ms) => took < ms.saturating_sub(1500),
    }
}
