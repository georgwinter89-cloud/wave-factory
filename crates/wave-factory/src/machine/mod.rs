//! One memory limit and one queue for all sessions on this computer (SPEC.md 3.5).
//!
//! Claude Code runs each command of a protected project through `wave-factory shell`. That moves the command into the
//! shared slice (`slice.rs`), and points cargo at `wave-factory slot`, which lets compilers and test programs of all
//! projects wait for one of the shared slots (`queue.rs`). The kernel holds both, there is no daemon. The viewer reads the
//! whole through [`state()`] and [`projects()`].

mod child;
mod claude;
mod command;
mod doctor;
mod enter;
mod kept;
mod memory;
mod owner;
mod projects;
mod queue;
mod runtime;
mod settings;
mod slice;
mod slot;
mod standstill;
mod state;
mod systemd;
mod tmp;

pub use owner::Owner;
pub use projects::{Listed, may_protect, projects, protect, remember, unprotect};
pub use settings::{Change, InForce, Protected, Settings, check, set};
pub use slice::Share;
pub use state::{State, Work, state};

pub(crate) use claude::{SETTINGS, edit, read as read_settings};
pub(crate) use command::{print, propose, said};
pub(crate) use doctor::doctor;
pub(crate) use enter::{enter, shell};
pub(crate) use owner::state_folder;
pub(crate) use projects::{change_settings, unprotect_all};
pub(crate) use runtime::{forget, note_once};
pub(crate) use slot::{called_as_link, slot};
