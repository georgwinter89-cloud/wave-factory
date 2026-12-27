//! `talk`: the messages of a wave that runs. Agents of different lanes ask each other and the desk while they work, and the
//! desk answers. The desk can also let a lane edit a file (`allow`). SPEC.md 3.3 has the commands, docs/formats.md the record.
//!
//! The messages lie in the state folder and never in git (`record`). An agent does not have to look for them: the plugin's
//! hook calls `talk deliver` after each of its tool calls (`deliver`), and `run` finds out there which wave the agent is of.
//! Who sends is told by `WAVE_FACTORY_AGENT`; without it, it is the desk. A checker sends nothing, because it judges alone.

mod agent;
mod allow;
mod deliver;
pub mod record;
mod run;
mod send;
mod show;
mod text;
mod wait;

use crate::desk;
use crate::fail::{Res, broken, refused};
use crate::out;
use crate::project::Project;
use crate::steps::run::WAVE;
use crate::transcripts::labels;
use crate::wavefile::args::Args;
use crate::wavefile::check;
use clap::Subcommand;
use record::{ALL, DESK, Exchange};
use text::Words;

#[derive(clap::Args)]
pub struct Talk {
    /// The wave; without it the one that WAVE_FACTORY_WAVE names
    #[arg(long, global = true)]
    wave: Option<String>,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Ask a lane or the desk; prints the question's number
    Ask {
        /// A lane's id, IN for the integrator, or desk
        #[arg(long)]
        to: String,
        /// Wait so many minutes for the answer, at most 9, and print it; 1 when none came
        #[arg(long, value_name = "MINUTES")]
        wait: Option<f64>,
        #[command(flatten)]
        words: Words,
    },
    /// Answer a question to your lane; the desk may answer each
    // By itself clap names a group first, and whoever types that order is refused.
    #[command(override_usage = "wave-factory talk answer [OPTIONS] <NUMBER> <TEXT|--file <PATH>>")]
    Answer {
        /// The question's number
        number: u64,
        #[command(flatten)]
        words: Words,
    },
    /// Wait for the answer to a question that your lane has asked before, and print it; 1 when none came
    Await {
        /// The question's number
        number: u64,
        /// How long, at most 9
        #[arg(long, value_name = "MINUTES", default_value_t = wait::MOST_MINUTES)]
        minutes: f64,
    },
    /// Say something that wants no answer
    Tell {
        /// A lane's id, IN for the integrator, desk or all
        #[arg(long)]
        to: String,
        #[command(flatten)]
        words: Words,
    },
    /// Let a lane edit files that the plan forgot; the desk's alone
    ///
    /// Only single files that no other lane owns, was allowed or has changed, and none of the desk's own. The lane gets it as a
    /// message. It holds until the wave is over, and no command takes it back.
    Allow(allow::Allow),
    /// Print what the desk has allowed, on each line a lane, a tab and a file
    Allowed {
        /// Only for this lane
        #[arg(long)]
        to: Option<String>,
    },
    /// Show the messages in order
    Show {
        /// Only questions without an answer
        #[arg(long)]
        open: bool,
        /// Only what concerns this lane, or the desk
        #[arg(long)]
        to: Option<String>,
    },
    /// Wait until there is something for the desk, and print it once; the desk's alone
    Wait {
        /// A question to a lane is for the desk, too, when nobody has answered it for so many minutes
        #[arg(long, value_name = "MINUTES", default_value_t = 3.0)]
        after: f64,
    },
    /// Called by the plugin's hook, with the hook's JSON on standard input
    #[command(hide = true)]
    Deliver,
}

pub fn run(talk: Talk) -> Res<u8> {
    // Before anything asks for a project: the hook runs in every session, wherever that is.
    if let Commands::Deliver = talk.command {
        return Ok(deliver::deliver());
    }
    if let Commands::Wait { .. } = talk.command {
        desk::not_an_agent("wave-factory talk wait")?;
    }
    if let Commands::Allow(_) = talk.command {
        desk::not_an_agent("wave-factory talk allow")?;
    }
    let p = Project::here()?;
    let args = stored(&p, talk.wave)?;
    let exchange = Exchange::of(&p.results(), &args.wave);
    match talk.command {
        Commands::Ask { to, wait, words } => {
            let patience = |minutes| wait::for_an_answer("--wait", minutes);
            let wait = wait.map(patience).transpose()?;
            let from = Sender::here(&args)?;
            let to = receiver(&args, &to, false)?;
            send::ask(&exchange, &from, &to, &words.checked(&p)?, wait)
        }
        Commands::Answer { number, words } => {
            let from = Sender::here(&args)?;
            send::answer(&exchange, &from, number, &words.checked(&p)?)
        }
        Commands::Await { number, minutes } => {
            let patience = wait::for_an_answer("--minutes", minutes)?;
            let by = Sender::here(&args)?;
            wait::for_an_earlier(&exchange, &by, number, patience)
        }
        Commands::Tell { to, words } => {
            let from = Sender::here(&args)?;
            let to = receiver(&args, &to, true)?;
            send::tell(&exchange, &from, &to, &words.checked(&p)?)
        }
        Commands::Allow(allow) => allow.run(&p, &args, &exchange),
        Commands::Allowed { to } => {
            let to = to.map(|to| receiver(&args, &to, false)).transpose()?;
            allow::allowed(&exchange, to.as_deref())
        }
        Commands::Show { open, to } => {
            let to = to.map(|to| receiver(&args, &to, false)).transpose()?;
            show::show(&exchange, &args.wave, open, to.as_deref())
        }
        Commands::Wait { after } => wait::for_the_desk(&exchange, &args.wave, after),
        Commands::Deliver => unreachable!("it has returned above"),
    }
}

/// The plan of the wave that is talked in.
fn stored(p: &Project, named: Option<String>) -> Res<Args> {
    let set = || std::env::var(WAVE).ok().filter(|wave| !wave.is_empty());
    let wave = named.or_else(set).ok_or_else(|| {
        broken(format!(
            "no wave is named: give --wave <wave>, or set {WAVE}"
        ))
    })?;
    check::wave_name(&wave).map_err(broken)?;
    Args::stored(&p.results(), &wave)?.ok_or_else(|| {
        broken(format!(
            "the wave {wave} was never planned here: `wave-factory plan` stores which lanes it has"
        ))
    })
}

/// The ids that a message can go to, but for `all`.
fn ids(args: &Args) -> impl Iterator<Item = &str> {
    args.places()
        .into_iter()
        .map(|place| place.id)
        .chain([DESK])
}

/// The one a message goes to, or whose messages are shown.
fn receiver(args: &Args, to: &str, may_be_all: bool) -> Res<String> {
    if ids(args).any(|id| id == to) || (may_be_all && to == ALL) {
        return Ok(to.into());
    }
    let known = ids(args).chain(may_be_all.then_some(ALL));
    Err(broken(format!(
        "--to {to:?}: the wave {} has {}",
        args.wave,
        out::known(known)
    )))
}

/// Who sends a message.
struct Sender {
    /// `desk`, or the agent's label.
    label: String,
    /// `desk`, or the id of its lane.
    lane: String,
}

impl Sender {
    fn here(args: &Args) -> Res<Sender> {
        let Some(label) = desk::agent() else {
            return Ok(Sender {
                label: DESK.into(),
                lane: DESK.into(),
            });
        };
        let set = desk::AGENT;
        let known = labels::parse(&label).ok_or_else(|| {
            refused(format!(
                "{set} is {label:?}, which is no agent of a wave: nobody would know who sent this"
            ))
        })?;
        if !labels::is_writer(known.role) {
            return Err(refused(format!(
                "{set} says this is the agent {label:?}: only builders, fixers and the integrator send messages and \
                 wait for answers. \
                 Whoever looks at their work judges alone, so put it into your report"
            )));
        }
        if !ids(args).any(|id| id == known.id) {
            return Err(broken(format!(
                "{set} says this is the agent {label:?}, but the wave {} has {}",
                args.wave,
                out::known(ids(args))
            )));
        }
        Ok(Sender {
            label: labels::base(&label).into(),
            lane: known.id,
        })
    }
}
