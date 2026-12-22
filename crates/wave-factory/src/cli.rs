//! The command line.

use crate::config::Part;
use crate::fail::{Fail, Res};
use crate::project::Project;
use crate::{
    device, doctor, gate, init, merge, out, precheck, reds, release, resume, wavefile, worktree,
};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use std::process::ExitCode;

/// Builds a Rust project with waves of parallel agents.
///
/// Exit codes: 0 good, 1 red or refused by a check, 2 wrong use or a broken setup, 128 and more stopped by a signal.
#[derive(Parser)]
#[command(name = "wave-factory", version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Set up this folder as a project; existing files stay as they are
    Init {
        /// The project's name; without it the folder's
        #[arg(long)]
        name: Option<String>,
    },
    /// Check that the machine and the project have what the factory needs
    Doctor,
    /// Print the config with every default filled in and absolute paths
    Config {
        /// The only form there is
        #[arg(long, required = true)]
        json: bool,
    },
    /// Check a wave file and print the arguments for the workflow
    Plan {
        /// The wave file, usually in factory/waves/
        file: PathBuf,
    },
    /// Take up a wave whose run stopped: write the script that goes on with the answers it already has
    Resume {
        wave: String,
        /// The run to go on from, instead of the wave's last one
        #[arg(long, value_name = "wf_ID")]
        run: Option<String>,
        /// Claude Code's folder; without it $CLAUDE_CONFIG_DIR or ~/.claude
        #[arg(long, value_name = "DIR")]
        claude_dir: Option<PathBuf>,
    },
    /// The lanes' worktrees
    #[command(subcommand)]
    Worktree(WorktreeCommands),
    /// Run the quick checks in this worktree
    Precheck,
    /// Run the gate and record it
    Gate {
        part: GatePart,
        /// The wave whose result is tested
        #[arg(long)]
        wave: String,
    },
    /// The list of known red tests, factory/KNOWN-REDS.md; alone it lists the open rows
    Reds {
        #[command(subcommand)]
        command: Option<RedsCommands>,
    },
    /// Merge a wave's result into the main branch, after the owner's yes
    Merge {
        wave: String,
        /// The owner's own words
        #[arg(long)]
        owner_said: String,
    },
    /// Shared test devices, one user at a time
    #[command(subcommand)]
    Device(DeviceCommands),
    /// A version for the public
    #[command(subcommand)]
    Release(ReleaseCommands),
}

#[derive(Subcommand)]
enum WorktreeCommands {
    /// Make the worktree and the branch of a lane
    Add {
        lane_id: String,
        wave: String,
        /// The commit to start from
        from: String,
        /// The integrator's: the branch int/WAVE, the id IN
        #[arg(long)]
        integrator: bool,
    },
    /// List the lanes' worktrees and what becomes of them
    List,
    /// Remove a wave's worktrees that are merged and clean
    Remove { wave: String },
}

#[derive(Clone, Copy, ValueEnum)]
enum GatePart {
    /// The fast tests
    A,
    /// The slow ones; the desk's alone
    B,
    /// Every part that has steps; the desk's alone
    All,
}

#[derive(Subcommand)]
enum RedsCommands {
    /// List the open rows
    List,
    /// Run a command three times alone: always green means load, else the red is real
    Rerun {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
    /// List open rows whose date is over or whose wave is merged
    Overdue,
    /// Check the form of the table
    Check,
}

#[derive(Subcommand)]
enum DeviceCommands {
    /// Run a command while nobody else can use the device
    Hold {
        name: String,
        /// Who uses it: the lane's label or a person
        #[arg(long)]
        who: String,
        /// After this many minutes the command is stopped
        #[arg(long)]
        minutes: f64,
        #[arg(required = true, last = true)]
        command: Vec<String>,
    },
    /// Who holds which device
    Status,
}

#[derive(Subcommand)]
enum ReleaseCommands {
    /// Check and build everything, change and publish nothing
    Dry { version: String },
    /// Publish, after the owner's yes
    Publish {
        version: String,
        /// The owner's own words
        #[arg(long)]
        owner_said: String,
    },
}

pub fn main() -> ExitCode {
    let code = run(Cli::parse().command).unwrap_or_else(|fail| {
        out::note(fail.to_string());
        fail.code()
    });
    ExitCode::from(code)
}

/// The last line of a check says RED also when it was refused or stopped before its own verdict.
fn check(done: Res<u8>) -> Res<u8> {
    match done {
        Err(fail @ (Fail::Refused(_) | Fail::Stopped { .. })) => {
            out::verdict(false, fail.to_string());
            Ok(fail.code())
        }
        done => done,
    }
}

fn run(command: Commands) -> Res<u8> {
    match command {
        Commands::Init { name } => init::init(name.as_deref()),
        Commands::Doctor => doctor::doctor(),
        Commands::Config { json: _ } => {
            let p = Project::here()?;
            out::plain(serde_json::to_string_pretty(&p.full_config()).expect("plain data"));
            Ok(0)
        }
        Commands::Plan { file } => wavefile::plan(&Project::here()?, &file),
        Commands::Resume {
            wave,
            run,
            claude_dir,
        } => resume::resume(
            &Project::here()?,
            &wave,
            run.as_deref(),
            claude_dir.as_deref(),
        ),
        Commands::Worktree(command) => {
            let p = Project::here()?;
            match command {
                WorktreeCommands::Add {
                    lane_id,
                    wave,
                    from,
                    integrator,
                } => worktree::add(&p, &lane_id, &wave, &from, integrator),
                WorktreeCommands::List => worktree::list(&p),
                WorktreeCommands::Remove { wave } => worktree::remove(&p, &wave),
            }
        }
        Commands::Precheck => check(precheck::precheck(&Project::here()?)),
        Commands::Gate { part, wave } => {
            let part = match part {
                GatePart::A => Some(Part::A),
                GatePart::B => Some(Part::B),
                GatePart::All => None,
            };
            check(gate::gate(&Project::here()?, part, &wave))
        }
        Commands::Reds { command } => {
            let p = Project::here()?;
            match command {
                None | Some(RedsCommands::List) => reds::list(&p),
                Some(RedsCommands::Rerun { command }) => reds::rerun(&p, &command),
                Some(RedsCommands::Overdue) => reds::overdue(&p),
                Some(RedsCommands::Check) => reds::check(&p),
            }
        }
        Commands::Merge { wave, owner_said } => merge::merge(&Project::here()?, &wave, &owner_said),
        Commands::Device(command) => {
            let p = Project::here()?;
            match command {
                DeviceCommands::Hold {
                    name,
                    who,
                    minutes,
                    command,
                } => {
                    let hold = device::Hold {
                        device: &name,
                        who: &who,
                        minutes,
                        command: &command,
                    };
                    device::hold(&p, &hold)
                }
                DeviceCommands::Status => device::status(&p),
            }
        }
        Commands::Release(command) => {
            let p = Project::here()?;
            match command {
                ReleaseCommands::Dry { version } => check(release::dry(&p, &version)),
                ReleaseCommands::Publish {
                    version,
                    owner_said,
                } => release::publish(&p, &version, &owner_said),
            }
        }
    }
}
