//! The parts of `wave-factory`. The program is a thin shell around [`cli::main`]; the public modules are what
//! Wellenblick shares with it: asking git, finding the project and its state, its locks, the
//! secret patterns and Claude Code's transcripts.

pub mod cli;
pub mod config;
pub mod fail;
pub mod git;
pub mod locks;
pub mod project;
pub mod secrets;
pub mod transcripts;

mod clock;
mod desk;
mod device;
mod doctor;
mod files;
mod gate;
mod init;
mod merge;
mod names;
mod out;
mod overwrite;
mod precheck;
mod processes;
mod reds;
mod release;
mod resume;
mod shell;
mod signals;
mod space;
mod steps;
mod supervise;
mod wavefile;
mod workspaces;
mod worktree;
