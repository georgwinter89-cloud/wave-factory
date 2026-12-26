//! Where a release goes: the address git pushes to, and the repository on GitHub that belongs to it.

use crate::fail::{Res, refused};
use crate::git;
use crate::project::Project;
use std::process::{Command, Stdio};

pub struct Remote {
    pub name: String,
    /// Like the name it may hold a login: only the `shown` forms are for people.
    pub address: String,
    /// `host/owner/name`. gh is told: with several remotes it would choose one itself, and not always this one.
    pub repo: String,
}

impl Remote {
    /// Main's remote, or `origin`.
    pub fn of(p: &Project) -> Res<Remote> {
        let key = format!("branch.{}.remote", p.config.project.main);
        let name = git::answer(&p.root, &["config", "--get", &key])?.unwrap_or("origin".into());
        // The name can itself be an address, login and all.
        let shown = without_login(&name);
        let ask = ["remote", "get-url", "--push", "--all", &name];
        let addresses = git::read(&p.root, &ask).map_err(|_| {
            refused(format!(
                "the repository has no remote {shown}, so there is nowhere to publish"
            ))
        })?;
        let all: Vec<&str> = addresses.lines().collect();
        let [address] = all[..] else {
            let list: Vec<String> = all.iter().map(|a| without_login(a)).collect();
            return Err(refused(format!(
                "git pushes {shown} to {} addresses ({}): a release goes to one, or it could end half published",
                all.len(),
                list.join(", ")
            )));
        };
        let repo = repo_of(address, real_host).ok_or_else(|| {
            refused(format!(
                "{shown} pushes to {}, which is no address with a host, an owner and a name: `gh` could not be told \
                 where the release belongs",
                without_login(address)
            ))
        })?;
        Ok(Remote {
            name,
            address: address.into(),
            repo,
        })
    }

    pub fn name_shown(&self) -> String {
        without_login(&self.name)
    }

    pub fn shown(&self) -> String {
        without_login(&self.address)
    }
}

/// The address without the name and token some people keep in it: it is printed.
pub fn without_login(url: &str) -> String {
    match url.split_once("://") {
        Some((scheme, rest)) => {
            let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
            let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
            format!("{scheme}://{host}{path}")
        }
        None => url.into(),
    }
}

/// `host/owner/name` of an address in one of git's forms, None for a folder or anything else. `by_ssh` gives the host
/// that a name stands for in ssh.
fn repo_of(address: &str, by_ssh: impl Fn(&str) -> String) -> Option<String> {
    let (ssh, host, path) = match address.split_once("://") {
        Some((scheme @ ("https" | "http" | "ssh"), rest)) => {
            let (host, path) = rest.split_once('/')?;
            (scheme == "ssh", host, path)
        }
        Some(_) => return None,
        None => {
            let (host, path) = address.split_once(':')?;
            (true, host, path)
        }
    };
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    if host.is_empty() || host.starts_with('-') || host.contains('/') {
        return None;
    }
    let path = path.trim_matches('/');
    let (owner, name) = path
        .strip_suffix(".git")
        .unwrap_or(path)
        .split_once('/')
        .filter(|(owner, name)| !owner.is_empty() && !name.is_empty() && !name.contains('/'))?;
    let host = if ssh { by_ssh(host) } else { host.into() };
    Some(format!("{host}/{owner}/{name}"))
}

/// The host behind a name from ~/.ssh/config: people with two accounts write such names into their addresses.
fn real_host(name: &str) -> String {
    let asked = Command::new("ssh")
        .args(["-G", name])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let text = asked.map_or(String::new(), |out| {
        String::from_utf8_lossy(&out.stdout).into_owned()
    });
    match text.lines().find_map(|l| l.strip_prefix("hostname ")) {
        // GitHub's second door, for networks that close port 22.
        Some("ssh.github.com") => "github.com".into(),
        Some(host) => host.into(),
        None => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_shown_without_its_login() {
        for (url, shown) in [
            (
                "https://alice:word@example.com/a/b@c.git",
                "https://example.com/a/b@c.git",
            ),
            ("https://example.com/a.git", "https://example.com/a.git"),
            ("git@example.com:a/b.git", "git@example.com:a/b.git"),
            ("/home/alice/remote.git", "/home/alice/remote.git"),
        ] {
            assert_eq!(without_login(url), shown);
        }
    }

    #[test]
    fn the_repository_is_read_from_every_form_of_address() {
        let of = |address: &str| repo_of(address, |host| host.replace("work", "example.com"));
        for address in [
            "https://example.com/alice/parser.git",
            "https://alice:word@example.com:8443/alice/parser/",
            "ssh://git@example.com:22/alice/parser.git",
            "git@example.com:alice/parser.git",
            "work:/alice/parser",
        ] {
            assert_eq!(
                of(address).as_deref(),
                Some("example.com/alice/parser"),
                "{address}"
            );
        }
        for address in [
            "/home/alice/parser.git",
            "../parser.git",
            "./a:b/c",
            "file:///home/alice/parser.git",
            "https://example.com/parser.git",
            "https://example.com/a/b/c",
            "-oProxyCommand=x:alice/parser",
        ] {
            assert_eq!(of(address), None, "{address}");
        }
    }
}
