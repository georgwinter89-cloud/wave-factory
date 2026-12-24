//! Wellenblick: a wave of parallel agents as a circuit board, live or replayed, served on 127.0.0.1 only.

mod agents;
mod bash;
mod changes;
mod classify;
mod computer;
mod context;
mod demo;
mod documents;
mod factory;
mod fields;
mod gates;
mod git;
mod gitlog;
mod guard;
mod live;
mod locks;
mod long;
mod machine;
mod model;
mod notes;
mod page;
mod peer;
mod plan;
mod project;
mod python;
mod redact;
mod report;
mod rules;
mod runs;
mod say;
mod scripts;
mod secrets;
mod settings;
mod shell;
mod source;
mod sse;
mod testfile;
mod testlog;
mod tokens;
mod transcript;
mod waits;
mod web;

#[cfg(test)]
mod tests;

use computer::Computer;
use notes::Places;
use project::Project;
use redact::Redactor;
use rules::Rules;
use say::Arg;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wave_factory::transcripts::{discover, json, labels, launch, lines, tail};
use web::{DeviceInfo, Info, Stage};

const USAGE: &str = "\
Shows a wave of parallel agents live as a circuit board, and replays past ones.

usage: wellenblick [--project DIR] [--port N] [--run wf_ID] [--lang en|de] [--claude-dir DIR]
       wellenblick --demo [--port N] [--lang en|de]
       wellenblick --help | --version

  --project DIR     the project to show (default: the current folder)
  --port N          the port on 127.0.0.1 (default 8790; 0 takes a free one)
  --run wf_ID       follow this run instead of the newest wave
  --lang en|de      the page's language (default: the browser's)
  --claude-dir DIR  Claude Code's folder (default: $CLAUDE_CONFIG_DIR or ~/.claude)
  --demo            play an invented wave; needs no project";

struct Args {
    project: PathBuf,
    port: u16,
    run: Option<String>,
    lang: String,
    claude: Option<PathBuf>,
    demo: bool,
}

fn main() {
    let args = parse(std::env::args().skip(1)).unwrap_or_else(|e| match e {
        Stop::Help => {
            println!("{USAGE}");
            std::process::exit(0)
        }
        Stop::Version => {
            println!("wellenblick {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0)
        }
        Stop::Wrong(e) => fail(&format!("{e}\nwellenblick --help lists the options")),
    });
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build();
    let served = rt
        .map_err(|e| e.to_string())
        .and_then(|rt| rt.block_on(serve(&args)));
    if let Err(e) = served {
        fail(&e);
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("wellenblick: {msg}");
    std::process::exit(2)
}

enum Stop {
    Help,
    Version,
    Wrong(String),
}

fn parse(args: impl Iterator<Item = String>) -> Result<Args, Stop> {
    let mut a = Args {
        project: ".".into(),
        port: 8790,
        run: None,
        lang: String::new(),
        claude: None,
        demo: false,
    };
    let mut args = args;
    let mut of_project = None;
    while let Some(name) = args.next() {
        let wrong = |what: &str| Stop::Wrong(format!("{name} {what}"));
        match name.as_str() {
            "-h" | "--help" => return Err(Stop::Help),
            "-V" | "--version" => return Err(Stop::Version),
            "--demo" => {
                a.demo = true;
                continue;
            }
            "--project" | "--port" | "--run" | "--lang" | "--claude-dir" => {}
            _ => return Err(Stop::Wrong(format!("unknown option {name}"))),
        }
        let v = args.next().ok_or_else(|| wrong("needs a value"))?;
        match name.as_str() {
            "--project" => a.project = v.into(),
            "--claude-dir" => a.claude = Some(v.into()),
            "--port" => a.port = v.parse().map_err(|_| wrong("needs a number up to 65535"))?,
            "--run" if discover::valid_run(&v) => a.run = Some(v),
            "--run" => return Err(wrong("needs a run id such as wf_0a1b2c3d-4e5")),
            _ if matches!(v.as_str(), "en" | "de") => a.lang = v,
            _ => return Err(wrong("knows en and de")),
        }
        if matches!(name.as_str(), "--project" | "--run" | "--claude-dir") {
            of_project = Some(name);
        }
    }
    if let Some(name) = of_project.filter(|_| a.demo) {
        return Err(Stop::Wrong(format!(
            "--demo shows no project, so {name} does not go with it"
        )));
    }
    Ok(a)
}

async fn serve(args: &Args) -> Result<(), String> {
    let (stage, info) = if args.demo {
        demo_stage(args)
    } else {
        project_stage(args)?
    };
    let wanted = SocketAddr::from((Ipv4Addr::LOCALHOST, args.port));
    let listener = tokio::net::TcpListener::bind(wanted).await.map_err(|e| {
        format!(
            "cannot listen on {wanted}: {e}. Choose another port with --port, or 0 for a free one"
        )
    })?;
    let addr = listener.local_addr().map_err(|e| e.to_string())?;
    println!("wellenblick: http://{addr}/");
    // Who is on the other end of a connection decides whether it may change anything.
    let service =
        web::router(stage, info, addr.port()).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .await
        .map_err(|e| e.to_string())
}

fn info(args: &Args, p: &Project, rules: &Rules, notes: Vec<say::Say>) -> Info {
    let device = |d: &project::Device| DeviceInfo {
        name: d.name.clone(),
        note: rules.red.line(&d.note, 80),
    };
    Info {
        demo: args.demo,
        lang: args.lang.clone(),
        project: rules.red.line(&p.name, 60),
        devices: p.devices.iter().map(device).collect(),
        gate_b: !p.gate_b.is_empty(),
        release: p.release,
        notes,
    }
}

fn demo_stage(args: &Args) -> (Stage, Info) {
    let ctx = demo::ctx();
    let info = info(args, &ctx.project, &ctx.rules, Vec::new());
    let wave = Box::new(demo::wave(ctx.computer.clone()));
    let ctx = Arc::new(ctx);
    (Stage::Demo { ctx, wave }, info)
}

fn project_stage(args: &Args) -> Result<(Stage, Info), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is not set")?;
    let state_home = wave_factory::project::state_home().map_err(|e| e.to_string())?;
    let claude = discover::claude_dir(args.claude.as_deref())?;
    let project = Project::find(&args.project, &state_home)?;
    let (rules, notes) = setup(&project, &home);
    let info = info(args, &project, &rules, notes);
    let here = Arc::new(computer::Here {
        places: Places::of(&project),
    });
    // The settings page offers every project that was shown once. An agent leaves no trace of it.
    if !here.is_an_agents()
        && project.checkout.join(".git").exists()
        && let Err(e) = wave_factory::machine::remember(&project.checkout)
    {
        eprintln!("wellenblick: cannot remember this project for the settings page: {e}");
    }
    let ctx = Arc::new(runs::Ctx::new(project, rules, claude, home, here));
    if let Some(id) = &args.run
        && !ctx.runs().iter().any(|r| &r.id == id && ctx.is_ours(r))
    {
        return Err(format!(
            "{id} is no wave of the project in {}",
            ctx.project.root.display()
        ));
    }
    let live = live::start(ctx.clone(), args.run.clone());
    Ok((Stage::Project { ctx, live }, info))
}

/// The project's rules and every note about its setup.
fn setup(p: &Project, home: &Path) -> (Rules, Vec<say::Say>) {
    let (red, bad) = Redactor::new(p, home);
    let mut notes = p.notes.clone();
    for value in notes.iter_mut().flat_map(|n| n.args.values_mut()) {
        if let Arg::Text(t) = value {
            *t = red.line(t, 160);
        }
    }
    notes.extend(bad);
    (Rules::new(p, red), notes)
}
