#!/usr/bin/env bash
# Looks for what Wave Factory needs on this computer, and installs what can be installed without root.
# The skill `setup` runs it before the program `wave-factory` exists, so it needs nothing but bash, coreutils, sed, grep and
# awk. tools-look.sh finds out what there is, tools-packages.sh knows the distributions and Homebrew.
set -u
# What other programs say has one language then. Nothing of it is ever run.
export LC_ALL=C

# The oldest git and Rust that do, held to doctor.rs and Cargo.toml by plugin/tests/tools.mjs.
GIT=2.38
RUST=1.94
REPOSITORY=https://github.com/georgwinter89-cloud/wave-factory
INSTALLER=https://sh.rustup.rs

usage() {
  cat <<'END'
usage: bash tools.sh check
       bash tools.sh install [rust] [rustup] [wave-factory] [wave-viewer] [path]

check    looks at what is there and changes nothing. It ends with 0 when nothing is needed, with 1 when something is.
         Below `to install`, `here` is what `install` does, and `you` what you do yourself, in a terminal of your own.
install  does what is marked with `here`, or only the parts you name, and checks again. It never asks for root rights.
         The two programs always come together. `rustup` puts rustup's Rust beside the one of your distribution, and only
         when you name it.
END
}

broken() {
  printf 'tools: %s\n' "$*" >&2
  exit 2
}

kernel=$(uname -s)
case $kernel in
  Linux | Darwin) ;;
  *) broken "Wave Factory runs on Linux and macOS only, and this is $kernel." ;;
esac
[ -n "${HOME:-}" ] || broken 'HOME is not set, so there is no place to install to.'
folder=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || broken 'cannot find the folder of this script'
# shellcheck source=plugin/scripts/tools-look.sh
. "$folder/tools-look.sh"
# shellcheck source=plugin/scripts/tools-packages.sh
. "$folder/tools-packages.sh"

# A text as one word of a command, for sh, bash and zsh.
quote() {
  local text=$1 quoted=\'
  if [[ $text =~ ^[A-Za-z0-9_./:,@%+-]+$ ]]; then
    printf '%s' "$text"
    return
  fi
  while [[ $text == *\'* ]]; do
    quoted+="${text%%\'*}'\\''"
    text=${text#*\'}
  done
  printf "%s%s'" "$quoted" "$text"
}

command_line() {
  local word text=''
  for word; do text+=" $(quote "$word")"; done
  printf '%s' "${text# }"
}

# One command of the part $1. For `check` it is only named, `install` prints and runs it. It runs in the root folder: the
# rust-toolchain.toml or .cargo/config.toml of a project must not decide how the programs are built.
run() {
  local part=$1
  shift
  if [ -n "$showing" ]; then
    todo here "$part" "$(command_line "$@")"
    return
  fi
  printf '\n$ %s\n' "$(command_line "$@")"
  (cd / && exec "$@" </dev/null)
}

# The end of an install that cannot go on: what is there now, and the reason last, where nobody overlooks it.
stop() {
  printf '\n'
  check
  printf '\nstopped: %s\n' "$*"
  exit 1
}

tmp=''
trap '[ -z "$tmp" ] || rm -rf "$tmp"' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

fresh_folder() {
  [ -z "$tmp" ] || return 0
  tmp=$(mktemp -d) || stop "no temporary folder can be made in ${TMPDIR:-/tmp}. Free some space there, or set TMPDIR to a folder you may write in."
}

# ---- The parts, in their order. `check` goes through them too, to name the commands.

# rustup by its official installer: over https alone, and into a file first, so that a download that breaks off never runs. It
# leaves the start files alone: the part `path` adds the one line that `check` has named.
fetch_rustup() {
  local to='<temporary folder>'
  if [ -z "$showing" ]; then
    fresh_folder
    to=$tmp
  fi
  to+=/rustup.sh
  if ! there curl && wget_does; then
    # wget has no option that keeps a redirection on https, so it follows none.
    run rust wget --max-redirect=0 -O "$to" "$INSTALLER"
  elif there curl || [ -n "$showing" ]; then
    run rust curl --proto '=https' --tlsv1.2 -sSfL -o "$to" "$INSTALLER"
  else
    stop "Rust's installer is fetched with curl, and curl is missing. Install it first, then run this again."
  fi || stop "Rust's installer could not be fetched from $INSTALLER. Look at the message above and at your network, then run this again."
  if [ -z "$showing" ] && [ "$(head -c 2 "$to")" != '#!' ]; then
    stop "what came from $INSTALLER is not Rust's installer, so it was not started. Something in your network may have answered instead."
  fi
  run rust sh "$to" -y --no-modify-path --profile minimal --component rustfmt --component clippy ||
    stop "Rust's installer failed. Its message is above; https://rustup.rs tells other ways. Then run this again."
  hash -r
}

do_rust() {
  local step
  case $rust_fix in
    installer) fetch_rustup ;;
    rustup)
      for step in $rust_steps; do
        case $step in
          default) run rust rustup default stable ;;
          update) run rust rustup update stable ;;
          parts) run rust rustup component add rustfmt clippy ;;
        esac || stop "rustup failed. Its message is above. After an error of the network, run this again."
      done
      ;;
  esac
}

do_rustup() {
  local at
  if at=$(type -P rustup); then
    # Beside a Rust in front of it, a second rustup would not be found either.
    [ "$rust_fix" != packages ] || stop "rustup is there already ($at), but $(type -P rustc cargo | head -n 1) comes before it in the PATH. Remove that one, or put rustup's folder in front."
    return 0
  fi
  fetch_rustup
}

do_programs() {
  [ -n "$programs_fix" ] || return 0
  local with=() names='wave-factory, wave-viewer'
  # A default toolchain that is too old stays the user's default.
  [ -z "$toolchain" ] || with=(rustup run "$toolchain")
  with+=(cargo install --locked --git "$REPOSITORY" --tag "v$version" wave-factory wave-viewer)
  if [ -n "$showing" ]; then
    run "$names" "${with[@]}"
    return
  fi
  [ -z "$rust_fix" ] || stop "the programs are built with Rust, and Rust is not ready. See the lines above for it, then run this again."
  have_cc || stop "the programs are built with a C linker, and it is missing. Type the command marked with \`you\` above in a terminal of your own, then run this again."
  fresh_folder
  run "$names" "${with[@]}" 2>&1 | tee "$tmp/cargo.log"
  if [ "${PIPESTATUS[0]}" != 0 ]; then
    # What cargo says about a tag that is not there, and what git says when cargo fetches with it.
    if grep -Eq "failed to find tag|find remote ref refs/tags/" "$tmp/cargo.log"; then
      stop "version $version of Wave Factory has no release yet: $REPOSITORY has no tag v$version. No other version was installed, because plugin and programs must be of the same one. Try again after the release, or update the plugin."
    fi
    stop "cargo could not install the programs. Its message is above. After an error of the network, run this again."
  fi
  hash -r
}

do_path() {
  local step
  if [ "$path_fix" = you ] && [ -n "$showing" ]; then
    while IFS= read -r step; do todo you path "$step"; done <<<"${path_todo%$'\n'}"
  fi
  [ "$path_fix" = file ] || return 0
  if [ -n "$showing" ]; then
    todo here path "add to $start_file: $path_line"
    return
  fi
  printf '\nadding to %s: %s\n' "$start_file" "$path_line"
  {
    mkdir -p "$(dirname "$start_file")" &&
      # The last line may have no end yet, and what is added must not become a part of it.
      if [ -s "$start_file" ] && [ -n "$(tail -c 1 "$start_file")" ]; then printf '\n' >>"$start_file"; fi &&
      printf '%s\n' "$path_line" >>"$start_file"
  } || stop "$start_file cannot be written. Add this line to your shell's start file yourself: $path_line"
}

# ---- The commands

check() {
  look
  by_you
  showing=1
  do_rust
  do_programs
  do_path
  showing=''
  printf '%s' "$lines"
  [ -z "$todos" ] || printf '\nto install\n%s' "$todos"
  [ -z "$needed" ]
}

install() {
  local part wanted_parts=" $* "
  for part; do
    case $part in
      rust | rustup | wave-factory | wave-viewer | path) ;;
      *) broken "\`install\` has no part \"$part\". It has rust, rustup, wave-factory, wave-viewer and path. What \`check\` marks with \`you\` you install yourself, in a terminal of your own." ;;
    esac
  done
  [ $# != 0 ] || wanted_parts=' rust wave-factory path '
  # Each part changes what the next one finds, so each looks anew.
  case $wanted_parts in *' rustup '*) look; do_rustup ;; esac
  case $wanted_parts in *' rust '*) look; do_rust ;; esac
  case $wanted_parts in *' wave-'*) look; do_programs ;; esac
  case $wanted_parts in *' path '*) look; do_path ;; esac
  printf '\n'
  check
}

command=${1:-}
[ $# = 0 ] || shift
case $command in
  check)
    [ $# = 0 ] || broken '`check` takes nothing behind it.'
    prepare
    check
    ;;
  install)
    prepare
    install "$@"
    ;;
  -h | --help | help) usage ;;
  *)
    usage >&2
    exit 2
    ;;
esac
