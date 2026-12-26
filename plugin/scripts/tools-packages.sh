# shellcheck shell=bash
# The part of tools.sh that names what the user installs with the package manager, because that asks for a password.
# Nothing here is run: the commands are for the user to type.

by_you() {
  local tool name package names='' packages='' plain='' xcode=''
  find_manager
  for tool in $wanted; do
    case $kernel:$tool in
      Darwin:cc | Darwin:git)
        if ! xcode_ready; then
          xcode+=", $tool"
          continue
        fi
        ;;
    esac
    package=$(package_of "$tool")
    if [ -z "$package" ]; then
      plain+=", ${tool/#cc/a C compiler (cc)}"
    else
      case " $packages " in *" $package "*) ;; *) packages+=" $package" ;; esac
    fi
    case $tool in git | cc | curl) name=$tool ;; *) name=rust ;; esac
    case "$names," in *" $name,"*) ;; *) names+=", $name" ;; esac
  done
  names=${names#, }
  [ -z "$packages" ] || todo you "$names" "$(as_root "$packages")"
  # Where only some have a known package, the others are parts of Rust.
  [ -z "$packages" ] || names=rust
  if [ -z "$plain" ]; then
    :
  elif [ "$kernel" = Darwin ]; then
    todo you "$names" "install Homebrew (https://brew.sh) and then \`brew install\`: ${plain#, }"
  else
    todo you "$names" "install with the package manager of your distribution: ${plain#, }"
  fi
  [ -z "$xcode" ] || todo you "${xcode#, }" 'xcode-select --install'
  [ -z "$git_old" ] || [ "$kernel" = Darwin ] || todos+="     when git is still older than $GIT after that: https://git-scm.com/downloads/linux"$'\n'
  if [ "$rust_fix" = packages ]; then
    todos+="     when Rust is still older than $RUST or lacks a part after that, or instead of it, rustup's Rust beside this one:"$'\n'
    todo here rustup "$(command_line bash "$folder/tools.sh" install rustup)"
  fi
  if [ -n "$rust_gone" ]; then
    todo you rust "rustup toolchain install $rust_gone"
    todos+="     or, when it is a toolchain of your own, bring its folder back; or take stable for every project: rustup default stable"$'\n'
  fi
  if [ -n "$identity_fix" ]; then
    todo you identity 'git config --global user.name "..."'
    todo you identity 'git config --global user.email "..."'
  fi
}

# manager is empty when the distribution is not known, or is one whose system is not changed by its package manager.
find_manager() {
  local release id
  manager=''
  if [ "$kernel" = Darwin ]; then
    brew_command=$(type -P brew)
    [ -n "$brew_command" ] || brew_command=$(ls /opt/homebrew/bin/brew /usr/local/bin/brew 2>/dev/null | head -n 1)
    [ -z "$brew_command" ] || manager=brew
    return
  fi
  release=$(cat /etc/os-release 2>/dev/null || cat /usr/lib/os-release 2>/dev/null)
  # The distribution itself first, then those it is made from.
  for id in $(printf '%s\n' "$release" | sed -n 's/^ID=//p; s/^ID_LIKE=//p' | tr -d "\"'" | tr -c 'a-z0-9._\n-' ' '); do
    case $id in
      steamos | *microos*) return ;;
      debian | ubuntu) manager=apt ;;
      fedora | rhel | centos) manager=dnf ;;
      arch) manager=pacman ;;
      opensuse* | suse | sles) manager=zypper ;;
      alpine) manager=apk ;;
      *) continue ;;
    esac
    break
  done
  # By `cat`, like the files above, so that the tests can answer for the system.
  if cat /run/ostree-booted >/dev/null 2>&1 || ! there "${manager:-none}"; then manager=''; fi
}

# The package that brings a tool, or nothing when it is not known.
package_of() {
  case $manager:$1 in
    :*) ;;
    brew:cc) ;;
    brew:rustc | brew:cargo | brew:rustfmt | brew:clippy) echo rust ;;
    *:git) echo git ;;
    apt:curl) echo curl ca-certificates ;;
    *:curl) echo curl ;;
    # gcc alone does not bring what it needs to link there.
    apt:cc) echo build-essential ;;
    apk:cc) echo build-base ;;
    *:cc) echo gcc ;;
    pacman:*) echo rust ;;
    apt:rustc) echo rustc ;;
    *:rustc) echo rust ;;
    *:cargo) echo cargo ;;
    zypper:*) ;;
    *:rustfmt) echo rustfmt ;;
    dnf:clippy) echo clippy ;;
    *:clippy) echo rust-clippy ;;
  esac
}

# One command that installs all the packages. What gives root rights is only looked for, never started.
as_root() {
  local packages=${1# } root='' command
  if [ "$manager" = brew ]; then
    printf '%s install %s' "$(quote "$brew_command")" "$packages"
    return
  fi
  if [ "$(id -u)" != 0 ]; then
    if there sudo; then root='sudo '; elif there doas; then root='doas '; fi
  fi
  case $manager in
    apt) command="${root}apt update && ${root}apt install $packages" ;;
    dnf) command="${root}dnf install $packages" ;;
    # On Arch one package alone must not become newer than the rest of the system.
    pacman) command="${root}pacman -S${upgrade:+yu} --needed $packages" ;;
    zypper) command="${root}zypper install $packages" ;;
    apk) command="${root}apk add${upgrade:+ --upgrade} $packages" ;;
  esac
  if [ -z "$root" ] && [ "$(id -u)" != 0 ]; then command="su -c '$command'"; fi
  printf '%s' "$command"
}
