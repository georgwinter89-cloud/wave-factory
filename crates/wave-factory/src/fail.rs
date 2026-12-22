//! How a command ends badly, and with which exit code.

use crate::signals;
use std::fmt::{self, Display};

#[derive(Debug)]
pub enum Fail {
    /// A check said no.
    Refused(String),
    /// Wrong use or a broken setup.
    Broken(String),
    /// Ctrl-C, TERM or a closed terminal ended it.
    Stopped { signal: i32, why: String },
}

pub type Res<T> = Result<T, Fail>;

pub fn refused(why: impl Into<String>) -> Fail {
    Fail::Refused(why.into())
}

pub fn broken(why: impl Into<String>) -> Fail {
    Fail::Broken(why.into())
}

pub fn stopped(signal: i32) -> Fail {
    Fail::Stopped {
        signal,
        why: format!("stopped by {}", signals::name(signal)),
    }
}

impl Fail {
    pub fn code(&self) -> u8 {
        match self {
            Fail::Refused(_) => 1,
            Fail::Broken(_) => 2,
            Fail::Stopped { signal, .. } => 128 + *signal as u8,
        }
    }

    /// The same end, with what became of the work said before its reason.
    pub fn after(self, what: &str) -> Fail {
        let both = |why: String| format!("{what}: {why}");
        match self {
            Fail::Refused(why) => Fail::Refused(both(why)),
            Fail::Broken(why) => Fail::Broken(both(why)),
            Fail::Stopped { signal, why } => Fail::Stopped {
                signal,
                why: both(why),
            },
        }
    }
}

impl Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::Refused(why) | Fail::Broken(why) | Fail::Stopped { why, .. } => f.write_str(why),
        }
    }
}

/// Turns any error into a broken setup that says what was being done.
pub trait OrBroken<T> {
    fn or_broken(self, doing: impl FnOnce() -> String) -> Res<T>;
}

impl<T, E: Display> OrBroken<T> for Result<T, E> {
    fn or_broken(self, doing: impl FnOnce() -> String) -> Res<T> {
        self.map_err(|e| Fail::Broken(format!("{}: {e}", doing())))
    }
}
