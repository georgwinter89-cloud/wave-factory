//! The parts of `wave-factory`. The program is a thin shell around [`cli::main`]; the public modules are what
//! the viewer shares with it: asking git, finding the project and its state, its locks, work with files, the secret patterns,
//! Claude Code's transcripts, the entries of the notes in `factory/`, the check of a wave file, the record of a wave's messages, the lines in which libtest
//! sums up, and what all projects on this computer share: memory, slots and settings.

pub mod cli;
pub mod config;
pub mod fail;
pub mod files;
pub mod git;
pub mod locks;
pub mod machine;
pub mod notes;
pub mod project;
pub mod secrets;
pub mod transcripts;
pub mod wavefile;

mod cargo;
mod clock;
mod desk;
mod device;
mod doctor;
mod gate;
mod init;
#[cfg(target_os = "macos")]
mod jobs;
mod json_text;
mod merge;
mod names;
mod newer;
mod out;
mod overwrite;
mod permissions;
mod precheck;
mod processes;
mod reds;
mod release;
mod resume;
mod shapes;
mod shell;
mod signals;
mod space;
mod steps;
mod supervise;
mod talk;
mod testlog;
mod workspaces;
mod worktree;

pub use clock::today;
pub use desk::agent;
pub use processes::user;
pub use space::GB;
pub use talk::record;
pub use testlog::libtest;
