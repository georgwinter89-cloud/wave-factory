//! `init`: sets up a project. It only adds: a file that exists stays as it is, byte by byte.

mod areas;
mod explanations;
mod templates;

use crate::config::{Config, FILE};
use crate::desk;
use crate::fail::{OrBroken, Res, broken, refused};
use crate::files;
use crate::git;
use crate::machine;
use crate::names::plain_name;
use crate::out;
use crate::project::{self, Lane, OWN_FILES, Project};
use crate::shell::quote;
use crate::workspaces;
use crate::worktree;
use areas::Cargo;
pub use explanations::outdated;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use templates::{TEMPLATES, Values};

pub fn init(name: Option<&str>) -> Res<u8> {
    desk::not_an_agent("wave-factory init")?;
    let folder = std::env::current_dir().or_broken(|| "cannot read the current folder".into())?;
    let place = place(&folder)?;
    let root = &place.root;
    let cargo = areas::find(root, place.is_new)?;
    let files = render(&values(&place, name, &cargo)?)?;
    // Everything that can be wrong is known by now: from here on things are made.
    if place.is_new {
        git::read(root, &["init", "--quiet", "--initial-branch=main"])?;
        out::say(format!("made a git repository in {}", root.display()));
    }
    let mut present = Vec::new();
    for (path, text) in files {
        if write_new(&root.join(path), &text)? {
            out::say(format!("wrote {path}"));
        } else {
            present.push((path, text));
        }
    }
    files::make_folder(&root.join("factory/waves"))?;
    // Asked first: the lines below hold on this computer alone, and a clone needs a .gitignore.
    let untidy = match &workspaces::all(root)?[..] {
        [folder] => workspaces::untidy(root, folder)?,
        // `areas` has said it for several.
        _ => Vec::new(),
    };
    for line in OWN_FILES {
        git::exclude(root, line)?;
    }
    // Claude Code writes it, and what `permissions` proposes for it holds on this computer alone.
    git::exclude(root, &format!("/{}", machine::SETTINGS))?;
    let p = Project::find(root)?;
    p.make_state()?;
    say_present(root, &present)?;
    untidy.into_iter().for_each(out::say);
    // Claude Code passes over a folder that is not there when it reads the settings.
    let worktrees = p.worktrees();
    let was_there = worktrees.is_dir();
    worktree::make_folder(&p)?;
    if !was_there && worktrees.is_dir() {
        out::say(format!(
            "made the folder for worktrees: {}",
            worktrees.display()
        ));
    }
    out::say(format!(
        "the agents of a wave work while nobody sits there to answer, so Claude Code has to know what they may do without \
         a question, and what stays one each time. `wave-factory permissions` shows what is missing for that in {} of this \
         project, and `wave-factory permissions --add` adds it, after the owner's yes",
        machine::SETTINGS
    ));
    // The project is set up by now: what is wrong with this computer's settings must not look as if it were not.
    if let Err(e) = machine::remember(&p.root).and_then(|()| machine::propose(&p.root)) {
        out::say(format!("the shared memory limit cannot be offered: {e}"));
    }
    out::say(
        "next: read wave-factory.toml and AGENTS.md, fill them in, and commit all of it before the first wave",
    );
    Ok(0)
}

/// The files to write, by their path in the project. The config is read back first: one that the program refuses
/// would stop every later command.
fn render(values: &Values) -> Res<Vec<(&'static str, String)>> {
    let mut files = Vec::new();
    // The steps stand in double quotes there.
    let in_config = Values {
        cargo: areas::between_quotes(&values.cargo),
        ..values.clone()
    };
    for (path, text) in TEMPLATES {
        let values = if *path == FILE { &in_config } else { values };
        let text = templates::render(text, values)
            .map_err(|e| broken(format!("the template of {path}: {e}")))?;
        if *path == FILE {
            Config::parse(&text)
                .or_broken(|| format!("{FILE}, as init would write it for this project"))?;
        }
        files.push((*path, text));
    }
    Ok(files)
}

struct Place {
    /// Canonical.
    root: PathBuf,
    /// There is no git repository yet.
    is_new: bool,
}

/// Where the project's main checkout is or will be. Only a folder with no repository at or above it may get one: git
/// also fails in a repository it cannot read, and a second one inside it would hide that.
fn place(folder: &Path) -> Res<Place> {
    let folder = folder
        .canonicalize()
        .or_broken(|| format!("cannot open {}", folder.display()))?;
    let has_git = |f: &Path| f.join(".git").symlink_metadata().is_ok();
    if !folder.ancestors().any(has_git) {
        let home = std::env::var_os("HOME").and_then(|h| Path::new(&h).canonicalize().ok());
        if folder.parent().is_none() || Some(&folder) == home.as_ref() {
            return Err(broken(format!(
                "{} is no folder for a project: make one, go there, and run `wave-factory init` again",
                folder.display()
            )));
        }
        return Ok(Place {
            root: folder,
            is_new: true,
        });
    }
    let top = git::top(&folder)?
        .canonicalize()
        .or_broken(|| "cannot open the root of the checkout".into())?;
    if top != folder {
        return Err(broken(format!(
            "run `wave-factory init` at the root of the checkout, {}; a project of its own here needs `git init` first",
            top.display()
        )));
    }
    if Lane::of(&top)?.is_some() || project::main_checkout(&top)? != top {
        return Err(refused(
            "this is a worktree: run `wave-factory init` in the main checkout",
        ));
    }
    Ok(Place {
        root: top,
        is_new: false,
    })
}

/// What the templates are filled with: an existing config decides, then --name, then the repository.
fn values(place: &Place, name: Option<&str>, cargo: &Cargo) -> Res<Values> {
    let root = &place.root;
    let file = root.join(FILE);
    let (areas, cargo) = (cargo.areas.clone(), cargo.command.clone());
    if file.exists() {
        let config = Config::load(&file)?;
        if name.is_some_and(|n| n != config.project.name) {
            return Err(refused(format!(
                "{FILE} is there already and names the project {:?}",
                config.project.name
            )));
        }
        return Ok(Values {
            name: config.project.name,
            main: config.project.main,
            worktrees: config.wave.worktrees,
            areas,
            cargo,
        });
    }
    let folder = root.file_name().map(|n| n.to_string_lossy().into_owned());
    let folder = folder.unwrap_or_default();
    let name = name.map_or_else(|| name_from(&folder), str::to_string);
    let values = Values {
        worktrees: format!("../{name}-wt"),
        main: if place.is_new {
            "main".into()
        } else {
            main_branch(root)?
        },
        name,
        areas,
        cargo,
    };
    // Asked by itself, because only here the way out is known.
    let probe = format!("[project]\nname = {}\n", areas::quoted(&values.name));
    Config::parse(&probe).map_err(|e| broken(format!("{e}\ngive a name with --name")))?;
    Ok(values)
}

/// The project's name, after its folder.
fn name_from(folder: &str) -> String {
    let name = plain_name(folder);
    if !name.is_empty() && name != folder {
        out::say(format!(
            "the project is called {name}, after its folder; `--name` gives it another name"
        ));
    }
    name
}

/// The branch that waves are merged into.
fn main_branch(root: &Path) -> Res<String> {
    if let Some(main) = main_of_origin(root)? {
        if !git::branch_exists(root, &main)? {
            out::say(format!(
                "the main branch is set to {main:?}, as origin has it, and there is none here yet: run `git branch {} {}` before \
                 the first wave",
                // Whoever made that repository chose the name, and git allows `;` and `$` in it.
                quote(&main),
                quote(&format!("origin/{main}"))
            ));
        }
        return Ok(main);
    }
    let usual = ["main", "master"];
    for usual in usual {
        if git::branch_exists(root, usual)? {
            return Ok(usual.into());
        }
    }
    let main = git::branch(root)?
        .ok_or_else(|| broken("no branch is checked out: switch to the main branch first"))?;
    // Before the first commit no branch exists, and the usual name is no guess.
    if !usual.contains(&&*main) {
        out::say(format!(
            "the main branch is set to {main:?}, the one checked out; change main in {FILE} if that is wrong"
        ));
    }
    Ok(main)
}

/// The main branch of the repository that this one was cloned from, None when git does not know it.
fn main_of_origin(root: &Path) -> Res<Option<String>> {
    let origin = "refs/remotes/origin/";
    let head = format!("{origin}HEAD");
    let Some(full) = git::answer(root, &["symbolic-ref", "--quiet", &head])? else {
        return Ok(None);
    };
    // The name stays when the branch was renamed there and is gone.
    let is_there = git::commit(root, &full)?.is_some();
    let main = full.strip_prefix(origin).filter(|_| is_there);
    Ok(main.map(str::to_string))
}

/// Writes the file unless something is there; false when it is.
fn write_new(path: &Path, text: &str) -> Res<bool> {
    let doing = || format!("cannot write {}", path.display());
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).or_broken(doing)?;
    }
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
    {
        Ok(mut file) => file
            .write_all(text.as_bytes())
            .or_broken(doing)
            .map(|()| true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e).or_broken(doing),
    }
}

/// What a wave needs of the template AGENTS.md; the rest introduces a new project.
const SECTIONS: [&str; 3] = ["Hard rules", "Commands", "Where things stand"];

/// What the owner has to do by hand about the files that were there.
fn say_present(root: &Path, present: &[(&str, String)]) -> Res<()> {
    for (path, template) in present {
        let text =
            std::fs::read_to_string(root.join(path)).or_broken(|| format!("cannot read {path}"))?;
        let mut by_hand = None;
        out::say(match *path {
            "CLAUDE.md" if !text.contains("AGENTS.md") => {
                "CLAUDE.md was there and stays as it is; add this line by hand: @AGENTS.md".into()
            }
            "AGENTS.md" if !text.contains("factory/BUILD-RULES.md") => {
                by_hand = Some(templates::sections(template, &SECTIONS));
                "AGENTS.md was there and stays as it is. The agents of a wave read their rules there, so add by hand \
                 what it does not say yet of these sections:"
                    .into()
            }
            _ => match explanations::renewed(path, &text, template) {
                None => format!("{path} was there and stays as it is"),
                Some(new) => {
                    by_hand = Some(format!("\n{}\n", new.trim_end()));
                    format!(
                        "{path} was there and stays as it is. Its explanations are not those of this version. Unless \
                         somebody changed them on purpose, put these in their place by hand:"
                    )
                }
            },
        });
        if let Some(by_hand) = by_hand {
            out::plain(by_hand);
        }
    }
    Ok(())
}
