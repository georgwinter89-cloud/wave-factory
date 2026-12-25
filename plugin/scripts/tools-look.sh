# shellcheck shell=bash
# The part of tools.sh that looks: it finds out what is there and what is missing, and changes nothing.
# tools.sh and tools-packages.sh use what it sets: lines, todos and needed for the output, and the *_fix for the installing.
# shellcheck disable=SC2034

# ---- What the output is made of

# A word (ok, missing, old, note), the name of the tool, and what was found.
line() {
  lines+="$1 $2: $3"$'\n'
  case $1 in missing | old) needed=1 ;; esac
}

# Who does it (here, you), for which tool, and the command.
todo() { todos+="  $1 $2: $3"$'\n'; }

# ---- What holds for the whole run

prepare() {
  showing=''
  version=$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$folder/../.claude-plugin/plugin.json" | head -n 1)
  # It becomes a part of a command.
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.+-]+)?$ ]] ||
    broken "the plugin's version cannot be read from $folder/../.claude-plugin/plugin.json. Install the plugin again."
  cargo_home=${CARGO_HOME:-$HOME/.cargo}
  cargo_home=${cargo_home%/}
  bin=${CARGO_INSTALL_ROOT:-$cargo_home}/bin
  # The PATH of the caller may lack cargo's folder, and a Rust that was installed a moment ago lies there.
  caller_path=$PATH
  PATH=$bin:$cargo_home/bin:$PATH
  # Like the folder in which a command runs: what one session or project has chosen does not count here.
  unset RUSTUP_TOOLCHAIN
}

there() { type -P "$1" >/dev/null; }

for_caller() { (PATH=$caller_path && type -P "$1"); }

# The word number $1 of what a program says first about its version; nothing when it does not run. Without RUSTUP_AUTO_INSTALL=0
# some versions of rustup would download a toolchain here.
version_of() {
  local word=$1 said
  shift
  said=$(cd / && RUSTUP_AUTO_INSTALL=0 "$@" 2>/dev/null </dev/null) || return 0
  printf '%s\n' "$said" | awk -v n="$word" 'NR == 1 { gsub(/[^0-9A-Za-z.+~_-]/, "", $n); print $n }'
}

# Whether version $1 is $2 or newer. One of another form is let pass, as in `wave-factory doctor`.
new_enough() {
  [[ $1 =~ ^([0-9]{1,6})\.([0-9]{1,6}) ]] || return 0
  local major=$((10#${BASH_REMATCH[1]})) minor=$((10#${BASH_REMATCH[2]}))
  ((major > ${2%.*} || (major == ${2%.*} && minor >= ${2#*.})))
}

look() {
  # What the user installs with the package manager, and whether something there has to become newer.
  lines='' todos='' needed='' wanted='' upgrade='' git_old='' identity_fix=''
  look_system
  look_git
  if there cc; then
    line ok cc "$(type -P cc)"
  else
    line missing cc 'there is no C linker, and cargo cannot build without one'
    wanted+=' cc'
  fi
  look_rust
  look_programs
  look_path
  local found
  found=$(version_of 1 claude --version)
  line note claude "${found:-not found in the PATH}"
  found=$(version_of 3 gh --version)
  line note gh "${found:-not installed}, needed for releases alone"
}

look_system() {
  line ok system "Linux, $(uname -m)"
  # `degraded` is a systemd that runs, and the exit code does not tell it from none at all.
  case $(systemctl --user is-system-running 2>/dev/null) in
    running | degraded | starting | initializing | maintenance) line ok systemd 'it runs for you' ;;
    *) line note systemd 'it does not run for you, so projects cannot share one memory limit; everything else works' ;;
  esac
}

look_git() {
  local found
  if there git; then
    found=$(version_of 3 git --version)
    if [ -n "$found" ] && new_enough "$found" "$GIT"; then
      line ok git "$found"
    else
      line old git "${found:-it does not say its version}, needed is $GIT or newer"
      wanted+=' git'
      upgrade=1 git_old=1
    fi
    # In the folder of the call. What git answers is the user's address, so it is not shown.
    if git var GIT_COMMITTER_IDENT >/dev/null 2>&1 </dev/null; then
      line ok identity 'git has a name and an address for commits'
      return
    fi
  else
    line missing git 'not installed'
    wanted+=' git'
    # Whoever has settings for git may have a name in them. Without any there is none for sure.
    if [ -e "$HOME/.gitconfig" ] || [ -e "${XDG_CONFIG_HOME:-$HOME/.config}/git/config" ]; then
      line note identity 'whether git has a name and an address for commits shows when git is there'
      return
    fi
  fi
  line missing identity 'git has no name and no mail address for commits, so agents cannot commit'
  identity_fix=1
}

# rust_fix is empty, or how Rust gets ready: `installer`, `rustup` with rust_steps, or `packages`.
look_rust() {
  local found stable part lacks='' rustc rustup
  rust_fix='' rust_steps='' toolchain=''
  rustc=$(type -P rustc)
  rustup=$(type -P rustup)
  if [ -z "$rustc$rustup" ] && ! there cargo; then
    rust_fix=installer
    line missing rust 'not installed'
    if there curl; then
      line ok curl "$(version_of 2 curl --version)"
    elif there wget; then
      line ok curl 'not installed, but wget is'
    else
      line missing curl "it fetches Rust's installer"
      wanted+=' curl'
    fi
    return
  fi
  found=$(version_of 2 rustc --version)
  [ -n "$found" ] || lacks+=' rustc'
  [ -n "$(version_of 2 cargo --version)" ] || lacks+=' cargo'
  [ -n "$(version_of 1 cargo fmt --version)" ] || lacks+=' rustfmt'
  [ -n "$(version_of 1 cargo clippy --version)" ] || lacks+=' clippy'

  # rustup's rustc is rustup itself under another name. Its folder tells nothing: distributions have rustup, too.
  if [ -n "$rustup" ] && { [ -z "$rustc" ] || [ "$rustc" -ef "$rustup" ]; }; then
    if [ -z "$found" ]; then
      rust_fix=rustup rust_steps='default update parts'
      line missing rust 'rustup is there, but it has no toolchain to run'
      return
    fi
    if ! new_enough "$found" "$RUST"; then
      stable=$(version_of 2 rustup run stable rustc --version)
      if [ -n "$stable" ] && new_enough "$stable" "$RUST"; then
        toolchain=stable
        found="$stable as the toolchain stable; your default stays $found"
      else
        rust_steps+=' update'
      fi
    fi
    [ -z "$lacks" ] || rust_steps+=' parts'
    [ -z "$rust_steps" ] || rust_fix=rustup
  else
    if ! new_enough "$found" "$RUST"; then
      wanted+=' rustc cargo rustfmt clippy'
      upgrade=1 rust_fix=packages
    elif [ -n "$lacks" ]; then
      wanted+=$lacks rust_fix=packages
    fi
    found="${found:+$found, }${rustc:-$(type -P cargo)}, not from rustup"
  fi
  part=${lacks:+", without$(printf '%s' "$lacks" | sed 's/\([a-z]\) /\1, /g')"}
  if ! new_enough "$found" "$RUST"; then
    line old rust "$found$part; needed is $RUST or newer"
  elif [ -n "$lacks" ]; then
    line missing rust "$found$part"
  else
    line ok rust "$found"
  fi
}

# Each program has exactly the version of the plugin. The line names its full path: a session that began before the
# programs were there does not find them without.
look_programs() {
  local program at found
  programs_fix=''
  for program in wave-factory wave-viewer; do
    at=$(for_caller "$program")
    found=''
    [ -z "$at" ] || found=$(version_of 2 "$at" --version)
    if [ "$found" != "$version" ] && [ -x "$bin/$program" ]; then
      # A copy that comes first in the PATH is not what an installation would replace.
      at=$bin/$program
      found=$(version_of 2 "$at" --version)
    fi
    if [ "$found" = "$version" ]; then
      line ok "$program" "$found, $at"
      continue
    fi
    programs_fix=1
    if [ -z "$at" ]; then
      line missing "$program" 'not installed'
    else
      line old "$program" "$at is ${found:-of an unknown version}, and the plugin is $version"
    fi
  done
}

# path_fix is empty, or `file`: then path_line has to go into start_file.
look_path() {
  local program at off='' front='' shell uid
  path_fix=''
  case :$caller_path: in
    *":$bin:"* | *":$bin/:"*) ;;
    *) off=1 ;;
  esac
  for program in wave-factory wave-viewer; do
    at=$(for_caller "$program")
    if [ -n "$at" ] && [ "$(version_of 2 "$at" --version)" = "$version" ]; then continue; fi
    [ -z "$off" ] || path_fix=file
    if [ -z "$off" ] && [ -n "$at" ] && [ -x "$bin/$program" ] && ! [ "$at" -ef "$bin/$program" ]; then front+=" $program"; fi
  done
  # The agents need cargo as well, and a new rustup lies in the same folder.
  if [ -n "$off" ] && [ -x "$bin/cargo" ] && ! [ "$(for_caller cargo)" -ef "$bin/cargo" ]; then path_fix=file; fi

  if [ -n "$front" ]; then
    line old path "another$(printf '%s' "$front" | sed 's/\([a-z]\) /\1 and /') comes before the one in $bin"
    for program in $front; do
      at=$(for_caller "$program")
      todo you path "$(command_line mv "$at" "$at.old")"
    done
    return
  fi
  if [ -z "$path_fix" ]; then
    line ok path 'the programs are found, or will be'
    return
  fi

  # The login shell comes from the user database: inside of Claude Code, SHELL may name another one.
  uid=$(id -u)
  shell=$({ getent passwd "$uid" || cat /etc/passwd; } 2>/dev/null | awk -F: -v uid="$uid" '$3 == uid { print $7; exit }')
  shell=${shell:-${SHELL:-}}
  shell=${shell##*/}
  # SC2016: PATH is for the shell that reads the line one day.
  # shellcheck disable=SC2016
  path_line="export PATH=$(quote "$bin"):"'"$PATH" # for Wave Factory'
  case $shell in
    bash)
      start_file=$HOME/.bashrc
      has_line "$start_file"
      ;;
    zsh)
      start_file=${ZDOTDIR:-$HOME}/.zshrc
      has_line "$start_file" "${ZDOTDIR:-$HOME}/.zshenv" "$HOME/.zshenv"
      ;;
    fish)
      start_file=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/wave-factory.fish
      # In fish a quote and a backslash inside of quotes have a backslash before them.
      # shellcheck disable=SC2016
      path_line="set -gx PATH '$(printf '%s' "$bin" | sed "s/[\\\\']/\\\\&/g")'"' $PATH # for Wave Factory'
      has_line "${XDG_CONFIG_HOME:-$HOME/.config}"/fish/config.fish "${XDG_CONFIG_HOME:-$HOME/.config}"/fish/conf.d/*.fish
      ;;
    *)
      path_fix=''
      line missing path "$bin is not in it"
      todo you path "add this line to the start file of your shell${shell:+ $shell}: $path_line"
      return
      ;;
  esac
  if [ -n "$has_line" ]; then
    path_fix=''
    line note path "your start file has $bin, but this session does not. Open a new terminal and start Claude Code there; until then use the full paths above"
    return
  fi
  line missing path "$bin is not in it"
  if ! in_home "$start_file"; then
    path_fix=''
    todo you path "$start_file lies outside of your home, so this is for you: printf '%s\\n' $(quote "$path_line") >> $(quote "$start_file")"
  fi
}

# Sets has_line when one of the files puts the folder into the PATH already: by this script's line, by the user's own, or by
# rustup's, which reads the file env (env.fish) in cargo's folder.
has_line() {
  local below=${bin#"$HOME"/} live
  has_line=''
  live=$(grep -hsv '^[[:space:]]*#' "$@")
  # SC2016, SC2088: these are the words as they stand in the file.
  # shellcheck disable=SC2016,SC2088
  if printf '%s\n' "$live" | grep -F -e "$path_line" -e "$bin" -e '$HOME/'"$below" -e '${HOME}/'"$below" -e "~/$below" | grep -Eq 'PATH|path'; then
    has_line=1
  elif [ "$bin" = "$cargo_home/bin" ] && [ -e "$cargo_home/env" ] &&
    printf '%s\n' "$live" | grep -Fq -e "$cargo_home/env" -e '$HOME/'"${cargo_home#"$HOME"/}/env"; then
    has_line=1
  fi
}

# Whether a file lies in the home when all links are followed. What is not there yet lies where its folder does.
in_home() {
  local at=$1 real
  while ! real=$(readlink -f "$at") || [ -z "$real" ]; do at=$(dirname "$at"); done
  case $real/ in "$(readlink -f "$HOME")"/*) ;; *) return 1 ;; esac
}
