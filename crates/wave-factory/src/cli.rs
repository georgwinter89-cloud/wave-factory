//! The command line.

use crate::config::{self, Part};
use crate::fail::{Fail, Res, broken};
use crate::project::Project;
use crate::{
    device, doctor, gate, init, machine, merge, out, permissions, precheck, reds, release, resume,
    shapes, wavefile, worktree,
};
use clap::{ArgGroup, Parser, Subcommand, ValueEnum};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

/// Builds a Rust project with waves of parallel agents.
///
/// You rarely type these commands yourself: the plugin for Claude Code does. Begin there with `/wave-factory:setup`, or here with
/// `wave-factory doctor`. The guide: https://github.com/georgwinter89-cloud/wave-factory
///
/// Exit codes: 0 good, 1 red or refused by a check, 2 wrong use or a broken setup, 128 and more stopped by a signal.
/// `shell` and `slot` end as their command does.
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
    Doctor {
        /// The plugin's folder: also check that its version is that of this program
        #[arg(long, value_name = "DIR")]
        plugin: Option<PathBuf>,
    },
    /// Show as JSON what is missing in .claude/settings.local.json so that the agents of a wave need not ask
    Permissions {
        /// Add it to the file, after the owner's yes; what stands there stays
        #[arg(long)]
        add: bool,
        /// Also what a wave needs while nobody is there and your permission mode asks about every command without a rule:
        /// setsid, kill, reds rerun and device hold. Know that they run any command: this allows everything, git push too
        #[arg(long)]
        unattended: bool,
    },
    /// Check wave-factory.toml, or print all of it
    Config {
        /// Print it with every default filled in and absolute paths
        #[arg(long)]
        json: bool,
    },
    /// Check a wave file and print the arguments for the workflow
    Plan {
        /// The wave file, usually in factory/waves/
        file: PathBuf,
    },
    /// Take up a wave whose run stopped: write the script that goes on with the answers it already has
    Resume {
        /// The wave's name, such as 001-parser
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
    /// Check that the notes in factory/ have the form in which a program can show them
    Notes,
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
    /// What all projects on this computer share: one memory limit and one queue; alone it shows who uses them
    Machine {
        #[command(subcommand)]
        command: Option<MachineCommands>,
    },
    /// Run a line as Claude Code would, but within the shared memory limit; CLAUDE_CODE_SHELL_PREFIX leads here
    Shell {
        /// The whole line, as one word
        #[arg(allow_hyphen_values = true)]
        line: OsString,
    },
    /// Run a command in a session of its own, and stop all of it when the time is over; prints nothing itself
    #[cfg(target_os = "macos")]
    Detach {
        /// After this many minutes the command and what it started are stopped
        #[arg(long)]
        minutes: f64,
        #[arg(required = true, last = true)]
        command: Vec<String>,
    },
    /// Return when the process is gone or the time is over (exit 124)
    #[cfg(target_os = "macos")]
    Await {
        pid: u32,
        #[arg(long)]
        seconds: f64,
    },
    /// Wait for a free slot, then run a compiler or a test program; cargo calls it for each of them
    Slot {
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        program: Vec<OsString>,
    },
}

#[derive(Subcommand)]
enum MachineCommands {
    /// Change the settings for this computer, after the owner's yes; what is not named stays
    Set {
        /// The memory limit for all protected projects together; 0 = 70 percent of the computer's memory
        #[arg(long, value_name = "N")]
        memory_gb: Option<u64>,
        /// How many compilers and test programs run at once; 0 = the number of cores
        #[arg(long, value_name = "N")]
        slots: Option<usize>,
        /// How much memory has to be free before another one starts
        #[arg(long, value_name = "N")]
        reserve_gb: Option<u64>,
    },
    /// Put a project's commands under the limit, after the owner's yes: one line in its .claude/settings.local.json
    Protect { folder: PathBuf },
    /// Take that back; its commands run free from now on
    #[command(group(ArgGroup::new("which").required(true).args(["folder", "all"])))]
    Unprotect {
        folder: Option<PathBuf>,
        /// Every protected project: before you remove Wave Factory or its state folder
        #[arg(long)]
        all: bool,
    },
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
    let words: Vec<OsString> = std::env::args_os().collect();
    let done = machine::called_as_link(&words).unwrap_or_else(|| run(Cli::parse().command));
    let code = done.unwrap_or_else(|fail| {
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
        Commands::Doctor { plugin } => doctor::doctor(plugin.as_deref()),
        Commands::Permissions { add, unattended } => {
            permissions::command(&Project::here()?, add, unattended)
        }
        Commands::Config { json } => {
            let p = Project::here()?;
            if json {
                out::plain(serde_json::to_string_pretty(&p.full_config()).expect("plain data"));
            } else {
                // Read only by the scan, which would be the first to say that an expression is broken.
                p.config.patterns()?;
                let file = p.here.join(config::FILE);
                out::say(format!("{} is good", file.display()));
            }
            Ok(0)
        }
        Commands::Plan { file } => {
            let p = Project::here()?;
            // Only a list of what the owner can protect: a plan is good without it.
            if let Err(e) = machine::remember(&p.root) {
                out::note(e.to_string());
            }
            wavefile::plan(&p, &file)
        }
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
        Commands::Precheck => {
            let p = Project::here()?;
            machine::enter(&p.root);
            check(precheck::precheck(&p))
        }
        Commands::Gate { part, wave } => {
            let part = match part {
                GatePart::A => Some(Part::A),
                GatePart::B => Some(Part::B),
                GatePart::All => None,
            };
            let p = Project::here()?;
            machine::enter(&p.root);
            check(gate::gate(&p, part, &wave))
        }
        Commands::Reds { command } => {
            let p = Project::here()?;
            match command {
                None | Some(RedsCommands::List) => reds::list(&p),
                Some(RedsCommands::Rerun { command }) => {
                    machine::enter(&p.root);
                    reds::rerun(&p, &command)
                }
                Some(RedsCommands::Overdue) => reds::overdue(&p),
                Some(RedsCommands::Check) => reds::check(&p),
            }
        }
        Commands::Notes => shapes::command(&Project::here()?),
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
            machine::enter(&p.root);
            match command {
                ReleaseCommands::Dry { version } => check(release::dry(&p, &version)),
                ReleaseCommands::Publish {
                    version,
                    owner_said,
                } => release::publish(&p, &version, &owner_said),
            }
        }
        Commands::Machine { command } => {
            let said = match command {
                None => return machine::print(),
                Some(MachineCommands::Set {
                    memory_gb: None,
                    slots: None,
                    reserve_gb: None,
                }) => {
                    return Err(broken(
                        "nothing to set: give --memory-gb, --slots or --reserve-gb",
                    ));
                }
                Some(MachineCommands::Set {
                    memory_gb,
                    slots,
                    reserve_gb,
                }) => machine::set(&machine::Change {
                    memory_gb,
                    slots,
                    reserve_gb,
                }),
                Some(MachineCommands::Protect { folder }) => machine::protect(&folder),
                Some(MachineCommands::Unprotect { folder, all: _ }) => match folder {
                    Some(folder) => machine::unprotect(&folder),
                    // One of the two is there: clap sees to it.
                    None => return machine::unprotect_all(),
                },
            };
            said?.iter().for_each(out::say);
            Ok(0)
        }
        #[cfg(target_os = "macos")]
        Commands::Detach { minutes, command } => crate::jobs::detach(minutes, &command),
        #[cfg(target_os = "macos")]
        Commands::Await { pid, seconds } => crate::jobs::wait(pid, seconds),
        Commands::Shell { line } => machine::shell(&line),
        Commands::Slot { program } => machine::slot(&program),
    }
}
