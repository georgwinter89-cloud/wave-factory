//! Wave Factory Viewer: a wave of parallel agents as a circuit board, live or replayed, served on 127.0.0.1 only.

mod agents;
mod bash;
mod changes;
mod classify;
mod computer;
mod context;
mod ctx;
mod demo;
mod documents;
mod factory;
mod fields;
mod gates;
mod git;
mod gitfiles;
mod gitlog;
mod guard;
mod kept;
mod live;
mod locks;
mod long;
mod machine;
mod messages;
mod model;
mod notes;
mod page;
mod peer;
mod plan;
mod programs;
mod project;
mod python;
mod quotes;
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
mod standing;
mod testfile;
mod testlog;
mod tokens;
mod transcript;
mod waits;
mod web;
mod wrappers;

#[cfg(test)]
mod tests;

use ctx::Ctx;
use notes::Places;
use project::Project;
use standing::{Standing, setup};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use wave_factory::transcripts::{discover, json, labels, launch, lines, tail};
use web::Stage;

const USAGE: &str = "\
Shows a wave of parallel agents live as a circuit board, and replays past ones.

usage: wave-viewer [--project DIR] [--port N] [--run wf_ID] [--lang en|de] [--claude-dir DIR]
       wave-viewer --demo [--port N] [--lang en|de]
       wave-viewer --programs [--project DIR] [--run wf_ID] [--claude-dir DIR]
       wave-viewer --help | --version

  --project DIR     the project to show (default: the current folder)
  --port N          the port on 127.0.0.1 (default 8790; 0 takes a free one)
  --run wf_ID       follow this run instead of the newest wave
  --lang en|de      the page's language (default: your last choice there, else the browser's)
  --claude-dir DIR  Claude Code's folder (default: $CLAUDE_CONFIG_DIR or ~/.claude)
  --demo            play an invented wave; needs no project and no Claude Code
  --programs        list as JSON which programs the newest wave (or --run) called again and again that
                    wave-factory.toml does not name, and end";

struct Args {
    project: PathBuf,
    port: u16,
    run: Option<String>,
    lang: String,
    claude: Option<PathBuf>,
    demo: bool,
    /// Only print which programs a wave used.
    programs: bool,
}

fn main() {
    let args = parse(std::env::args().skip(1)).unwrap_or_else(|e| match e {
        Stop::Help => {
            println!("{USAGE}");
            std::process::exit(0)
        }
        Stop::Version => {
            println!("wave-viewer {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0)
        }
        Stop::Wrong(e) => fail(&format!("{e}\nwave-viewer --help lists the options")),
    });
    if args.programs {
        match context(&args).and_then(|(ctx, ..)| programs::report(&ctx, args.run.as_deref())) {
            Ok(list) => println!("{list}"),
            Err(e) => fail(&e),
        }
        return;
    }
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
    eprintln!("wave-viewer: {msg}");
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
        programs: false,
    };
    let mut args = args;
    let mut given = Vec::new();
    while let Some(name) = args.next() {
        let wrong = |what: &str| Stop::Wrong(format!("{name} {what}"));
        match name.as_str() {
            "-h" | "--help" => return Err(Stop::Help),
            "-V" | "--version" => return Err(Stop::Version),
            "--demo" => {
                a.demo = true;
                continue;
            }
            "--programs" => {
                a.programs = true;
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
        given.push(name);
    }
    let is_given = |names: &[&str]| given.iter().find(|g| names.contains(&g.as_str()));
    let wrong = |why: String| Err(Stop::Wrong(why));
    if a.programs && a.demo {
        return wrong("--demo shows no project, so --programs does not go with it".into());
    }
    if a.demo
        && let Some(name) = is_given(&["--project", "--run", "--claude-dir"])
    {
        return wrong(format!(
            "--demo shows no project, so {name} does not go with it"
        ));
    }
    if a.programs
        && let Some(name) = is_given(&["--port", "--lang"])
    {
        return wrong(format!(
            "--programs opens no page, so {name} does not go with it"
        ));
    }
    Ok(a)
}

async fn serve(args: &Args) -> Result<(), String> {
    let (stage, standing) = if args.demo {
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
    println!("wave-viewer: http://{addr}/");
    // Who is on the other end of a connection decides whether it may change anything.
    let service = web::router(stage, standing, addr.port())
        .into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, service)
        .await
        .map_err(|e| e.to_string())
}

fn demo_stage(args: &Args) -> (Stage, Arc<Standing>) {
    let ctx = demo::ctx();
    let wave = Box::new(demo::wave(ctx.computer.clone()));
    let text = Some(demo::CONFIG.into());
    let standing = Standing::new(ctx, text, Vec::new(), &args.lang, true);
    (Stage::Demo(wave), Arc::new(standing))
}

/// The project that the arguments name with the text of its config, and what the page says about its setup. It writes nothing.
fn context(args: &Args) -> Result<(Ctx, Option<String>, Vec<say::Say>), String> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or("HOME is not set")?;
    let state_home = wave_factory::project::state_home().map_err(|e| e.to_string())?;
    let claude = discover::claude_dir(args.claude.as_deref())?;
    let (project, text) = Project::find(&args.project, &state_home)?;
    let (rules, notes) = setup(&project, &home);
    let here = Arc::new(computer::Here {
        places: Places::of(&project),
    });
    let ctx = Ctx::new(project, rules, claude, home, here);
    Ok((ctx, text, notes))
}

fn project_stage(args: &Args) -> Result<(Stage, Arc<Standing>), String> {
    let (ctx, text, notes) = context(args)?;
    let project = &ctx.project;
    // The settings page offers every project that was shown once. An agent leaves no trace of it.
    if !ctx.computer.is_an_agents()
        && project.checkout.join(".git").exists()
        && let Err(e) = wave_factory::machine::remember(&project.checkout)
    {
        eprintln!("wave-viewer: cannot remember this project for the settings page: {e}");
    }
    if let Some(id) = &args.run {
        ctx.wave(id)?;
    }
    let standing = Arc::new(Standing::new(ctx, text, notes, &args.lang, false));
    let live = live::start(standing.clone(), args.run.clone());
    Ok((Stage::Project(live), standing))
}
