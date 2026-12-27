//! Runs the real program in temporary projects. Its state always lies inside the temporary folder.

mod check_update;
mod config;
mod device;
mod doctor;
mod gate;
mod harness;
mod init;
#[cfg(target_os = "macos")]
mod jobs;
mod locks;
mod machine;
mod merge;
mod merge_safety;
mod merge_together;
mod notes;
mod permissions;
mod plan;
mod plan_points;
mod precheck;
mod reds;
mod release;
mod release_push;
mod release_refusals;
mod release_safety;
mod resume;
mod resume_refusals;
mod resume_rescue;
mod stopped;
mod stops;
mod talk;
mod testlog;
mod workspaces;
mod worktree;
