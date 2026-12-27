//! `talk allow` and `talk allowed`: while a wave runs, the desk lets a lane edit a file that the plan forgot. SPEC.md 3.3 has
//! what it refuses. All files of a command are looked at before the one line is written that allows them.

mod changed;
mod path;

use super::agent::length;
use super::record::{DESK, Draft, Exchange, Kind, Record};
use super::{show, text};
use crate::desk::is_desk_file;
use crate::fail::{Fail, Res, broken, refused};
use crate::out;
use crate::project::Project;
use crate::wavefile::args::{Args, LaneArgs};
use std::path::{Path, PathBuf};

/// So long is the list of one leave's files at most, counted as the hook counts. A message that does not fit into what the
/// hook says at once would never come, and none behind it.
pub(super) const MOST_LISTED: usize = 1500;

#[derive(clap::Args)]
pub struct Allow {
    /// The lane's id
    #[arg(long, value_name = "LANE")]
    to: String,
    /// The number of the lane's question that this answers
    #[arg(long, value_name = "QUESTION")]
    re: Option<u64>,
    /// The reason, as one word; the lane reads it
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    why: Option<String>,
    /// Single files, from the root of the repository; one that is not there yet is fine
    #[arg(required = true, value_name = "FILE")]
    files: Vec<String>,
}

impl Allow {
    pub fn run(self, p: &Project, args: &Args, exchange: &Exchange) -> Res<u8> {
        let lane = the_lane(args, &self.to)?;
        if let Some(n) = self.re {
            of_the_lane(&exchange.read()?, n, lane)?;
        }
        let why = self.why.map(|why| text::sendable(p, &why)).transpose()?;
        // Before any message that names a file.
        text::tells_nothing(p, "a path", &self.files.join("\n"))?;

        let mut files: Vec<PathBuf> = Vec::new();
        for given in &self.files {
            let file = path::plain(given).map_err(nothing)?;
            by_the_plan(args, lane, &file)?;
            path::is_single(p, args, lane, &file)?;
            if !files.contains(&file) {
                files.push(file);
            }
        }
        for other in args.lanes.iter().filter(|other| other.id != lane.id) {
            changed::not_by(p, args, other, &files)?;
        }

        let names: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
        if !fits(&names) {
            return Err(nothing(format!(
                "the files of one command have at most {MOST_LISTED} characters together, or the message would not \
                 reach the lane: take several commands"
            )));
        }
        let draft = Draft {
            kind: Kind::Allow,
            from: DESK,
            to: &lane.id,
            re: self.re,
            text: why.as_deref().unwrap_or_default(),
            files: &names,
        };
        // Under the record's lock: another `allow` can have come in between.
        let n = exchange.append_if(&draft, |record| not_yet(record, lane, &names))?;
        let answer = self
            .re
            .map_or(String::new(), |re| format!("; this answers question {re}"));
        out::say(format!(
            "message {n}: lane {} may edit {} from now on, until the wave is over{answer}",
            lane.id,
            listed(&names)
        ));
        Ok(0)
    }
}

/// `talk allowed`: a lane, a tab and a path on each line, for agents and programs.
pub fn allowed(exchange: &Exchange, to: Option<&str>) -> Res<u8> {
    let record = exchange.read()?;
    show::name_broken(exchange, &record);
    for (lane, file) in leaves(&record).filter(|(lane, _)| to.is_none_or(|to| to == *lane)) {
        out::plain(format!("{lane}\t{file}"));
    }
    Ok(0)
}

/// Each file that was allowed, with its lane, in their order.
fn leaves(record: &Record) -> impl Iterator<Item = (&str, &str)> {
    record.messages.iter().flat_map(|m| {
        let files = m.files.iter();
        files.map(|file| (m.to.as_str(), file.as_str()))
    })
}

/// The files as every text names them.
pub fn listed(files: &[String]) -> String {
    let marked: Vec<String> = files.iter().map(|file| format!("`{file}`")).collect();
    marked.join(", ")
}

fn fits(files: &[String]) -> bool {
    length(&listed(files)) <= MOST_LISTED
}

/// Whether a leave can hold these files, also one that stands in the record.
pub fn are_sound(files: &[String]) -> bool {
    let is_plain = |file: &String| path::plain(file).is_ok_and(|p| p.to_str() == Some(file));
    !files.is_empty() && files.iter().all(is_plain) && fits(files)
}

/// A command that is wrong in itself.
fn nothing(why: String) -> Fail {
    broken(format!("{why}. Nothing was allowed"))
}

/// A file that the lane does not get.
fn no(file: &Path, why: &str) -> Fail {
    refused(format!("`{}`: {why}. Nothing was allowed", file.display()))
}

fn the_lane<'a>(args: &'a Args, to: &str) -> Res<&'a LaneArgs> {
    if args.integrator.as_ref().is_some_and(|joins| joins.id == to) {
        return Err(nothing(format!(
            "--to {to}: the integrator may edit every file but the desk's already"
        )));
    }
    args.lanes.iter().find(|l| l.id == to).ok_or_else(|| {
        nothing(format!(
            "--to {to:?}: the wave {} has the lanes {}",
            args.wave,
            out::known(args.lanes.iter().map(|l| l.id.as_str()))
        ))
    })
}

fn of_the_lane(record: &Record, n: u64, lane: &LaneArgs) -> Res<()> {
    let asker = record.asked(n)?.sender();
    if asker == lane.id {
        return Ok(());
    }
    Err(refused(format!(
        "--re {n}: question {n} is from {}, not from lane {}. Nothing was allowed",
        show::named(&asker),
        lane.id
    )))
}

/// What the plan says against it.
fn by_the_plan(args: &Args, lane: &LaneArgs, file: &Path) -> Res<()> {
    let id = &lane.id;
    if is_desk_file(file) {
        return Err(no(
            file,
            "it is one of the desk's files, which no agent of a wave changes, whoever allows it",
        ));
    }
    if file.file_name().is_some_and(|name| name == "Cargo.lock") {
        let why = "every lane commits what cargo writes there and needs no leave";
        return Err(no(file, why));
    }
    if lane.owns(file) || lane.shares(file) {
        let why = format!("lane {id} has it by the plan and needs no leave");
        return Err(no(file, &why));
    }
    match args.lanes.iter().find(|other| other.owns(file)) {
        Some(owner) => Err(no(file, &format!("lane {} owns it", owner.id))),
        None => Ok(()),
    }
}

/// What an earlier leave says against it.
fn not_yet(record: &Record, lane: &LaneArgs, files: &[String]) -> Res<()> {
    let is_wanted = |(_, file): &(&str, &str)| files.iter().any(|f| f == file);
    let Some((to, file)) = leaves(record).find(is_wanted) else {
        return Ok(());
    };
    let more = if to == lane.id {
        " before and needs no other leave"
    } else {
        ""
    };
    Err(no(
        file.as_ref(),
        &format!("lane {to} was allowed it{more}"),
    ))
}
