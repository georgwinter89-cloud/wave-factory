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
  local name
  showing=''
  version=$(sed -n 's/.*"version"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$folder/../.claude-plugin/plugin.json" | head -n 1)
  # It becomes a part of a command.
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.+-]+)?$ ]] ||
    broken "the plugin's version cannot be read from $folder/../.claude-plugin/plugin.json. Install the plugin again."
  # In a PATH, a folder without a full path is another one in each project, and programs of that project would run.
  for name in CARGO_HOME CARGO_INSTALL_ROOT; do
    case ${!name:-/} in
      /*) ;;
      *) broken "$name is \"${!name}\", which is no full path. Set it to one or unset it, then run this again." ;;
    esac
  done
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
  if have_cc; then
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

xcode_ready() { xcode-select -p >/dev/null 2>&1 </dev/null; }

# On a Mac /usr/bin/cc and /usr/bin/git are stubs that open a dialog when Xcode's command line tools are missing.
usable() {
  there "$1" || return 1
  if [ "$kernel" = Darwin ] && [ "$(type -P "$1")" = "/usr/bin/$1" ] && ! xcode_ready; then return 1; fi
  return 0
}

have_cc() { usable cc; }

look_system() {
  local release
  if [ "$kernel" = Darwin ]; then
    release=$(sw_vers -productVersion 2>/dev/null)
    line ok system "macOS${release:+ $release}, $(uname -m)"
    line note memory 'projects cannot share one memory limit on macOS; everything else works'
    return
  fi
  line ok system "Linux, $(uname -m)"
  # `degraded` is a systemd that runs, and the exit code does not tell it from none at all.
  case $(systemctl --user is-system-running 2>/dev/null) in
    running | degraded | starting | initializing | maintenance) line ok systemd 'it runs for you' ;;
    *) line note systemd 'it does not run for you, so projects cannot share one memory limit; everything else works' ;;
  esac
}

look_git() {
  local found
  if usable git; then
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

# Whether wget can fetch Rust's installer without following a redirect that could leave https. busybox's wget cannot.
wget_does() { there wget && wget --help 2>&1 </dev/null | grep -q -e --max-redirect; }

# What the Rust in the PATH does not have, each with a space before it.
rust_lacks() {
  [ -n "$(version_of 2 rustc --version)" ] || printf ' rustc'
  [ -n "$(version_of 2 cargo --version)" ] || printf ' cargo'
  [ -n "$(version_of 1 cargo fmt --version)" ] || printf ' rustfmt'
  [ -n "$(version_of 1 cargo clippy --version)" ] || printf ' clippy'
}

# rust_fix is empty, or how Rust gets ready: `installer`, `rustup` with rust_steps, or `packages`. toolchain is set when the
# programs are built with another toolchain than the default, and rust_gone names a chosen default that does not run.
look_rust() {
  local found said stable lacks old='' rustc rustup
  rust_fix='' rust_steps='' toolchain='' rust_gone=''
  rustc=$(type -P rustc)
  rustup=$(type -P rustup)
  if [ -z "$rustc$rustup" ] && ! there cargo; then
    rust_fix=installer
    line missing rust 'not installed'
    if there curl; then
      line ok curl "$(version_of 2 curl --version)"
    elif wget_does; then
      line ok curl 'not installed, but wget is'
    else
      line missing curl "it fetches Rust's installer"
      wanted+=' curl'
    fi
    return
  fi
  found=$(version_of 2 rustc --version)
  said=$found
  lacks=$(rust_lacks)

  # rustup's rustc is rustup itself under another name. Its folder tells nothing: distributions have rustup, too.
  if [ -n "$rustup" ] && { [ -z "$rustc" ] || [ "$rustc" -ef "$rustup" ]; }; then
    if [ -z "$found" ]; then
      rust_gone=$(version_of 1 rustup default)
      case $rust_gone in
        '')
          rust_fix=rustup rust_steps='default update parts'
          line missing rust 'rustup is there, but it has no toolchain to run'
          return
          ;;
        stable | stable-*)
          rust_fix=rustup rust_steps='update parts'
          line missing rust "rustup is there, but its default toolchain $rust_gone does not run"
          rust_gone=''
          return
          ;;
      esac
    fi
    # The default that the user has chosen stays, also when it is too old or does not run.
    if [ -n "$rust_gone" ] || ! new_enough "$found" "$RUST"; then
      stable=$(version_of 2 rustup run stable rustc --version)
      if [ -n "$stable" ] && new_enough "$stable" "$RUST"; then
        toolchain=stable
        said="$stable as the toolchain stable; your default stays $found"
      else
        rust_steps+=' update'
        old=1
      fi
    fi
    if [ -n "$rust_gone" ]; then
      rust_fix=${rust_steps:+rustup}
      line missing rust "your default toolchain $rust_gone does not run${toolchain:+; stable does, and is $stable}"
      return
    fi
    [ -z "$lacks" ] || rust_steps+=' parts'
    rust_fix=${rust_steps:+rustup}
  else
    if ! new_enough "$found" "$RUST"; then
      wanted+=' rustc cargo rustfmt clippy'
      upgrade=1 old=1 rust_fix=packages
    elif [ -n "$lacks" ]; then
      wanted+=$lacks rust_fix=packages
    fi
    said="${found:+$found, }${rustc:-$(type -P cargo)}, not from rustup"
  fi
  [ -z "$lacks" ] || said+=", without$(printf '%s' "$lacks" | sed 's/\([a-z]\) /\1, /g')"
  if [ -n "$old" ]; then
    line old rust "$said; needed is $RUST or newer"
  elif [ -n "$lacks" ]; then
    line missing rust "$said"
  else
    line ok rust "$said"
  fi
}

# Each program has exactly the version of the plugin. The line names its full path: a session that began before the
# programs were there does not find them without. unfound has those of which the caller's PATH has no copy, or the wrong one.
look_programs() {
  local program at found
  programs_fix='' unfound=''
  for program in wave-factory wave-viewer; do
    at=$(for_caller "$program")
    found=''
    [ -z "$at" ] || found=$(version_of 2 "$at" --version)
    [ "$found" = "$version" ] || unfound+=" $program"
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

in_path() { case :$caller_path: in *":$1:"* | *":$1/:"*) ;; *) return 1 ;; esac; }

# Whether the Rust that the caller finds is new enough and complete.
caller_rust_does() (
  PATH=$caller_path
  [ -z "$(rust_lacks)" ] && new_enough "$(version_of 2 rustc --version)" "$RUST"
)

# path_fix is empty, `file`: then path_line has to go into start_file, or `you`: then path_todo has what the user does, one
# thing in each line.
look_path() {
  local program at first='' front='' moves='' needs_cargo='' folders=() place start_files uid shell
  path_fix='' path_todo=''
  for program in $unfound; do
    at=$(for_caller "$program")
    if ! in_path "$bin"; then
      folders=("$bin")
    elif [ -n "$at" ] && [ -x "$bin/$program" ] && ! [ "$at" -ef "$bin/$program" ]; then
      front+=" $program"
      moves+="$(command_line mv "$at" "$at.old")"$'\n'
    fi
  done
  # The agents need cargo as well. Another one than rustup's will do when it is good enough, and rustup's comes to the front
  # only when that makes it better. What the part `rust` will change counts as done, so that `check` names the line that
  # `install` writes.
  at=$(for_caller cargo)
  if [ "$rust_fix" = installer ]; then
    in_path "$cargo_home/bin" || needs_cargo=1
  elif [ -x "$cargo_home/bin/cargo" ] && ! [ "$at" -ef "$cargo_home/bin/cargo" ] &&
    { [ -z "$at" ] || [ -z "$toolchain$rust_gone" ]; } && ! caller_rust_does; then
    needs_cargo=1
    if in_path "$cargo_home/bin"; then first=$at; fi
  fi
  if [ -n "$needs_cargo" ] && { [ ${#folders[@]} = 0 ] || [ "$bin" != "$cargo_home/bin" ]; }; then
    folders+=("$cargo_home/bin")
  fi

  if [ ${#folders[@]} = 0 ]; then
    if [ -n "$front" ]; then
      path_fix=you path_todo=$moves
      line old path "another$(printf '%s' "$front" | sed 's/\([a-z]\) /\1 and /') comes before the one in $bin"
    else
      line ok path 'the programs are found, or will be'
    fi
    return
  fi

  # The login shell comes from the user database: inside of Claude Code, SHELL may name another one.
  if [ "$kernel" = Darwin ]; then
    shell=$(dscl . -read "/Users/$(id -un)" UserShell 2>/dev/null | awk '{ print $2; exit }')
  else
    uid=$(id -u)
    shell=$({ getent passwd "$uid" || cat /etc/passwd; } 2>/dev/null | awk -F: -v uid="$uid" '$3 == uid { print $7; exit }')
  fi
  shell=${shell:-${SHELL:-}}
  shell=${shell##*/}
  path_line=''
  for place in "${folders[@]}"; do path_line+="$(quote "$place"):"; done
  # SC2016: PATH is for the shell that reads the line one day.
  # shellcheck disable=SC2016
  path_line="export PATH=$path_line"'"$PATH" # for Wave Factory'
  start_file=''
  case $shell in
    bash)
      if [ "$kernel" = Darwin ]; then
        start_file=$HOME/.bash_profile
        [ -e "$start_file" ] || [ ! -e "$HOME/.profile" ] || start_file=$HOME/.profile
        start_files=("$start_file" "$HOME/.bash_profile" "$HOME/.profile" "$HOME/.bashrc")
      else
        start_file=$HOME/.bashrc
        start_files=("$start_file")
      fi
      ;;
    zsh)
      start_file=${ZDOTDIR:-$HOME}/.zshrc
      start_files=("$start_file" "${ZDOTDIR:-$HOME}/.zshenv" "$HOME/.zshenv")
      ;;
    fish)
      start_file=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/wave-factory.fish
      start_files=("${XDG_CONFIG_HOME:-$HOME/.config}"/fish/config.fish "${XDG_CONFIG_HOME:-$HOME/.config}"/fish/conf.d/*.fish)
      path_line=''
      # In fish a quote and a backslash inside of quotes have a backslash before them.
      for place in "${folders[@]}"; do path_line+=" '$(printf '%s' "$place" | sed "s/[\\\\']/\\\\&/g")'"; done
      # shellcheck disable=SC2016
      path_line="set -gx PATH$path_line"' $PATH # for Wave Factory'
      ;;
  esac
  if [ -n "$start_file" ] && has_line "${start_files[@]}"; then
    if [ -n "$first" ]; then
      line note path "your start file puts $cargo_home/bin in front, but in this session $first still comes first. Open a new terminal and start Claude Code there; if it stays so, a later line of your start files changes the PATH again"
    else
      line note path "your start file has ${folders[*]}, but this session does not. Open a new terminal and start Claude Code there; until then use the full paths above"
    fi
    return
  fi
  if [ -n "$first" ]; then
    line old path "another cargo ($first), too old or not complete, comes before the one in $cargo_home/bin"
  else
    for place in "${folders[@]}"; do line missing path "$place is not in it"; done
  fi
  if [ -z "$start_file" ]; then
    path_fix=you path_todo="add this line to the start file of your shell${shell:+ $shell}: $path_line"
  elif in_home "$start_file"; then
    path_fix=file
  else
    path_fix=you path_todo="$start_file lies outside of your home, so this is for you: printf '%s\\n' $(quote "$path_line") >> $(quote "$start_file")"
  fi
}

# Whether one of the files puts every one of look_path's folders into the PATH already: by this script's line, by the user's
# own, or by rustup's, which reads the file env (env.fish) in cargo's folder.
has_line() {
  local place below live
  live=$(grep -hsv '^[[:space:]]*#' "$@")
  if printf '%s\n' "$live" | grep -Fq -e "$path_line"; then return 0; fi
  # The folder is in the PATH, but too far behind: whatever put it there is not enough.
  [ -z "$first" ] || return 1
  # SC2016, SC2088: these are the words as they stand in the file.
  # shellcheck disable=SC2016,SC2088
  for place in "${folders[@]}"; do
    below=${place#"$HOME"/}
    if printf '%s\n' "$live" | grep -F -e "$place" -e '$HOME/'"$below" -e '${HOME}/'"$below" -e "~/$below" | grep -Eq 'PATH|path'; then continue; fi
    if [ "$place" = "$cargo_home/bin" ] && [ -e "$cargo_home/env" ] &&
      printf '%s\n' "$live" | grep -Fq -e "$cargo_home/env" -e '$HOME/'"${cargo_home#"$HOME"/}/env"; then continue; fi
    return 1
  done
}

# Whether a file lies in the home when all links are followed. What is not there yet lies where its folder does.
in_home() {
  local at=$1 real
  while ! real=$(real_path "$at") || [ -z "$real" ]; do at=$(dirname "$at"); done
  case $real/ in "$(real_path "$HOME")"/*) ;; *) return 1 ;; esac
}

# readlink -f, which macOS has only since 12.3. Every folder but the last part must be there.
real_path() {
  local at=$1 dir link=0
  if readlink -f / >/dev/null 2>&1; then
    readlink -f "$at"
    return
  fi
  while [ -L "$at" ] && [ $((link += 1)) -lt 40 ]; do
    case $(readlink "$at") in
      /*) at=$(readlink "$at") ;;
      *) at=$(dirname "$at")/$(readlink "$at") ;;
    esac
  done
  dir=$(cd -P "$(dirname "$at")" 2>/dev/null && pwd -P) || return 1
  printf '%s/%s\n' "${dir%/}" "${at##*/}"
}
