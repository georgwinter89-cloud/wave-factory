// The computers that tools.mjs runs scripts/tools.sh on. None of them exists: each has a home, a PATH and stand-ins of its own
// in a temporary folder with a space, a quote and a dollar sign in its name. The PATH holds the tools the script may use and
// nothing else, so a call of another one fails. No network, and nothing of the user.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { check, equal } from './harness.mjs'

const root = fileURLToPath(new URL('../../', import.meta.url))
export const read = file => fs.readFileSync(path.join(root, file), 'utf8')
export const SCRIPTS = path.join(root, 'plugin/scripts')
export const TOOLS = path.join(SCRIPTS, 'tools.sh')
const text = read('plugin/scripts/tools.sh')
export const constant = name => text.match(new RegExp(`^${name}=(.+)$`, 'm'))[1]
export const VERSION = JSON.parse(read('plugin/.claude-plugin/plugin.json')).version
export const REPOSITORY = constant('REPOSITORY')
export const RUST = constant('RUST')

export const find = name => process.env.PATH.split(':').map(f => path.join(f, name)).find(f => fs.existsSync(f))
export const real = name => find(name) || check(`${name} is on this computer`, false)
export const BASH = process.platform === 'darwin' ? '/bin/bash' : real('bash')
export const top = fs.mkdtempSync(path.join(os.tmpdir(), 'wave-factory tools '))
export const sh = word => `'${word.replaceAll("'", `'\\''`)}'`

// ---- What the script says and calls

export const CARGO_INSTALL = `cargo install --locked --git ${REPOSITORY} --tag v${VERSION} wave-factory wave-viewer`
export const PROGRAMS = `  here wave-factory, wave-viewer: ${CARGO_INSTALL}`
export const IDENTITY = ['  you identity: git config --global user.name "..."', '  you identity: git config --global user.email "..."']
export const FETCH = to => `curl --proto '=https' --tlsv1.2 -sSfL -o ${to} https://sh.rustup.rs`
export const SETUP = '-y --no-modify-path --profile minimal --component rustfmt --component clippy'
export const BESIDE = [
  `     when Rust is still older than ${RUST} or lacks a part after that, or instead of it, rustup's Rust beside this one:`,
  `  here rustup: bash ${/^[\w./-]+$/.test(TOOLS) ? TOOLS : sh(TOOLS)} install rustup`,
]
export const exported = c => `export PATH=${sh(c.bin)}:"$PATH" # for Wave Factory`
export const last = got => got.out.trimEnd().split('\n').pop()

// ---- A computer

// What the script may use: coreutils, sed, grep, awk, and sh for the installer.
const ALLOWED = ['awk', 'dirname', 'grep', 'head', 'mkdir', 'mktemp', 'readlink', 'rm', 'sed', 'sh', 'tail', 'tee', 'tr']
const ROOTS = ['sudo', 'su', 'doas', 'pkexec']
const says = (name, version) => `echo ${sh(name + ' ' + version)}`

// rustup, and under their names the rustc and cargo that it hands on to a toolchain. The state folder has one file for each
// toolchain with its version, one for its parts, and one with the name of the default.
const RUSTUP = state => `
S=${sh(state)}
need() {
  T=\${RUSTUP_TOOLCHAIN:-$([ -e "$S/default" ] && echo "$(<"$S/default")")}
  [ ! -e rust-toolchain.toml ] || T=pinned
  if [ -z "$T" ] || [ ! -e "$S/is-$T" ]; then
    [ "\${RUSTUP_AUTO_INSTALL:-1}" = 0 ] || echo "a download of the toolchain $T" >>"$LOG"
    echo 'error: rustup could not choose a version of rustc to run' >&2; exit 1
  fi
}
part() { need; [ -e "$S/parts-$T" ] || { echo "error: not installed for the toolchain '$T'" >&2; exit 1; }; }
case \${0##*/}:$* in
  rustup:--version) echo 'rustup 1.29.3' ;;
  rustup:default) [ -e "$S/default" ] || { echo 'error: no default toolchain is configured' >&2; exit 1; }; echo "$(<"$S/default")-x86_64-unknown-linux-gnu (default)" ;;
  'rustup:default stable') echo stable >"$S/default"; [ -e "$S/is-stable" ] || echo 1.95.0 >"$S/is-stable" ;;
  'rustup:update stable') [ ! -e "$S/no-network" ] || { echo 'error: could not download' >&2; exit 1; }; echo 1.95.0 >"$S/is-stable" ;;
  'rustup:component add rustfmt clippy') need; : >"$S/parts-$T" ;;
  'rustup:run '*) export RUSTUP_TOOLCHAIN=$2; need; P=\${0%/*}/$3; shift 3; exec "$P" "$@" ;;
  rustc:--version) need; echo "rustc $(<"$S/is-$T") (abc 2026-01-01)" ;;
  cargo:--version) need; echo "cargo $(<"$S/is-$T") (abc 2026-01-01)" ;;
  'cargo:fmt --version') part; echo 'rustfmt 1.8.0-stable' ;;
  'cargo:clippy --version') part; echo 'clippy 0.1.95' ;;
  'cargo:install '*) need; echo "built with $(<"$S/is-$T") in $PWD" >>"$LOG"; ${INSTALL} ;;
  *) echo "the stand-in does not know \${0##*/} $*" >&2; exit 9 ;;
esac`

// What `cargo install` leaves behind: both programs, of the version of the tag.
const INSTALL = `
  B=\${CARGO_INSTALL_ROOT:-\${CARGO_HOME:-$HOME/.cargo}}/bin; mkdir -p "$B"
  while [ "$1" != --tag ]; do shift; done
  for P in wave-factory wave-viewer; do
    printf '#!%s\\necho "%s %s"\\n' ${sh(BASH)} "$P" "\${2#v}" >"$B/$P"; ${sh(real('chmod'))} +x "$B/$P"
  done`

export class Computer {
  constructor(name, { release = 'ID=ubuntu\nID_LIKE=debian\n', shell = '/usr/bin/bash', passwd = '/bin/not-in-getent', manager = 'apt', ostree = false, mac = false } = {}) {
    this.name = name
    this.folder = path.join(top, `${name} it's $HOME`)
    for (const f of ['home', 'usr', 'tmp', 'project', 'state']) fs.mkdirSync(path.join(this.folder, f), { recursive: true })
    this.home = path.join(this.folder, 'home')
    this.bin = path.join(this.home, '.cargo/bin')
    this.log = path.join(this.folder, 'log')
    this.path = [path.join(this.folder, 'usr')]
    this.env = {}
    for (const tool of ALLOWED) fs.symlinkSync(real(tool), path.join(this.folder, 'usr', tool))
    fs.writeFileSync(path.join(this.folder, 'os-release'), release)
    // The files of the system that the script asks for, and nothing else, are answered from here.
    this.put('cat', `case $1 in /etc/os-release) exec ${sh(real('cat'))} ${sh(path.join(this.folder, 'os-release'))} ;; /etc/passwd) echo 'you:x:1000:1000::/:${passwd}' ;; /run/ostree-booted) exit ${ostree ? 0 : 1} ;; *) exec ${sh(real('cat'))} "$@" ;; esac`)
    if (mac) {
      this.put('id', '[ "$1" = -un ] && echo you || echo 501')
      this.put('uname', '[ "$1" = -s ] && echo Darwin || echo arm64')
      this.put('sw_vers', 'echo 15.4.1')
      this.put('dscl', `[ "$*" = ". -read /Users/you UserShell" ] && echo 'UserShell: ${shell}'`)
      this.tools(false)
    } else {
      this.put('getent', `[ "$1" = passwd ] && echo "you:x:$2:1000::/:${shell}"`)
      this.put('id', 'echo 1000')
      this.put('uname', '[ "$1" = -s ] && echo Linux || echo x86_64')
    }
    for (const name of ROOTS) this.put(name, 'exit 1')
    if (manager) this.put(manager, 'exit 1')
  }

  tools(installed) {
    return this.put('xcode-select', `[ "$1" = -p ] && [ -n '${installed ? 1 : ''}' ] && echo /Library/Developer/CommandLineTools || exit 2`)
  }

  // A program that writes down its call and does what the text says. $LOG is the list of the calls.
  put(name, body, folder = path.join(this.folder, 'usr')) {
    fs.mkdirSync(folder, { recursive: true })
    const file = path.join(folder, name)
    fs.rmSync(file, { force: true })
    fs.writeFileSync(file, `#!${BASH}\nLOG=${sh(this.log)}\necho "\${0##*/} $*" >>"$LOG"\n${body}\n`, { mode: 0o755 })
    return this
  }
  without(...names) {
    for (const name of names) fs.rmSync(path.join(this.folder, 'usr', name))
    return this
  }
  git(version = '2.45.1', identity = true) {
    return this.put('git', `case $1 in --version) echo 'git version ${version}' ;; var) [ -e in-project ] && [ -n '${identity ? 1 : ''}' ] && echo 'Pat Doe <pat@example.org> 1 +0000' || exit 128 ;; esac`)
  }
  curl(what) {
    return this.put('curl', `
[ "$1" != --version ] || { echo 'curl 8.9.0 (x)'; exit 0; }
while [ "$1" != -o ]; do shift; done
${what || this.installer('"$2"')}`)
  }
  // GNU's wget, or one like busybox's, which does not know the option.
  wget(redirect = true) {
    return this.put('wget', `
[ "$1" != --help ] || { echo ' -q, --quiet'; ${redirect ? "echo '     --max-redirect=NUM  maximum redirections'; " : ''}exit 0; }
${redirect ? '' : 'echo "wget: unrecognized option: max-redirect=0" >&2; exit 1'}
while [ "$1" != -O ]; do shift; done
${this.installer('"$2"')}`)
  }
  // Rust's installer as a file: it puts rustup into cargo's folder.
  installer(to) {
    const rustup = path.join(this.folder, 'rustup')
    this.put('rustup', RUSTUP(path.join(this.folder, 'state')), this.folder)
    const lines = [
      '#!/bin/sh', `echo "installer $*" >>${sh(this.log)}`, `B="$HOME/.cargo/bin"; ${sh(real('mkdir'))} -p "$B"`,
      `${sh(real('cp'))} ${sh(rustup)} "$B/rustup"; for n in rustc cargo; do ${sh(real('ln'))} -s rustup "$B/$n"; done`,
      `for f in is-stable parts-stable default; do echo 1.95.0 >${sh(path.join(this.folder, 'state'))}/$f; done; echo stable >${sh(path.join(this.folder, 'state/default'))}`,
    ]
    fs.writeFileSync(path.join(this.folder, 'installer'), lines.join('\n') + '\n')
    return `exec ${sh(real('cp'))} ${sh(path.join(this.folder, 'installer'))} ${to}`
  }
  rustup(toolchains = { stable: '1.95.0' }, chosen = 'stable', parts = true, folder = path.join(this.folder, 'usr')) {
    const state = f => path.join(this.folder, 'state', f)
    for (const f of fs.readdirSync(state(''))) fs.rmSync(state(f))
    this.put('rustup', RUSTUP(state('')), folder)
    for (const name of ['rustc', 'cargo']) fs.symlinkSync('rustup', path.join(folder, name))
    if (chosen) fs.writeFileSync(state('default'), chosen + '\n')
    for (const [name, version] of Object.entries(toolchains)) {
      fs.writeFileSync(state('is-' + name), version + '\n')
      if (parts) fs.writeFileSync(state('parts-' + name), '')
    }
    return this
  }
  // Rust as a distribution has it, without rustup.
  packaged(version, lacks = []) {
    this.put('rustc', says('rustc', version))
    return this.put('cargo', `case $1 in
      --version) ${says('cargo', version)} ;;
      fmt) ${lacks.includes('rustfmt') ? 'exit 101' : 'echo rustfmt 1.8.0'} ;;
      clippy) ${lacks.includes('clippy') ? 'exit 101' : 'echo clippy 0.1.95'} ;;
      install) ${INSTALL} ;;
    esac`)
  }
  programs(version = VERSION, folder = this.bin) {
    for (const name of ['wave-factory', 'wave-viewer']) this.put(name, says(name, version), folder)
    return this
  }
  // Everything that is needed, with cargo's folder in the PATH.
  complete() {
    this.path.unshift(this.bin)
    return this.git().put('cc', '').put('systemctl', 'echo degraded; exit 1').rustup().programs()
      .put('claude', "echo '2.1.0 (Claude Code)'").put('gh', "echo 'gh version 2.50.0 (2026)'")
  }

  file(name, content) {
    const file = path.join(this.home, name)
    if (content === undefined) return fs.existsSync(file) ? fs.readFileSync(file, 'utf8') : null
    fs.mkdirSync(path.dirname(file), { recursive: true })
    fs.writeFileSync(file, content)
    return this
  }
  run(...args) {
    const before = fs.existsSync(this.log) ? fs.readFileSync(this.log, 'utf8').length : 0
    const cwd = path.join(this.folder, 'project')
    fs.writeFileSync(path.join(cwd, 'in-project'), '')
    const env = { HOME: this.home, PATH: this.path.join(':'), TMPDIR: path.join(this.folder, 'tmp'), SHELL: '/bin/not-the-login-shell', LANG: 'de_DE.UTF-8', ...this.env }
    const { status, stdout, stderr } = spawnSync(BASH, [this.script || TOOLS, ...args], { cwd, env, encoding: 'utf8', timeout: 60000 })
    const log = (fs.existsSync(this.log) ? fs.readFileSync(this.log, 'utf8') : '').slice(before).split('\n').filter(Boolean)
    // What only looks: a version, the options of wget, the default of rustup, an identity, the state of systemd, the user's shell, a file of the system.
    const calls = log.filter(l => !/( --version|^git var GIT_COMMITTER_IDENT|^wget --help|^rustup default|^systemctl --user is-system-running|^(sw_vers|dscl|xcode-select -p)( .*)?|^(id|uname|getent|cat)( .*)?)$/.test(l))
    check(`${this.name}: ${args.join(' ')}: nothing asked for root rights`, !log.some(l => ROOTS.includes(l.split(' ')[0])), log)
    equal(`${this.name}: ${args.join(' ')}: no temporary folder is left`, fs.readdirSync(path.join(this.folder, 'tmp')), [])
    check(`${this.name}: ${args.join(' ')}: the script calls nothing that is not there`, !/command not found|unbound variable|syntax error/.test(stderr), stderr)
    const [lines, todo = ''] = stdout.split('\nto install\n')
    return { status, out: stdout, err: stderr, calls, lines: lines.split('\n').filter(Boolean), todo: todo.split('\n\n')[0].split('\n').filter(Boolean) }
  }
  // `check`, of which this test looks at some lines alone.
  sees(what, status, lines, todo) {
    const got = this.run('check')
    equal(`${this.name}: ${what}: exit code`, got.status, status)
    equal(`${this.name}: ${what}: the lines`, lines.map(l => got.lines.find(g => g.split(':')[0].split(' ')[1] === l.split(':')[0].split(' ')[1])), lines)
    if (todo) equal(`${this.name}: ${what}: what is to install`, got.todo, todo)
    equal(`${this.name}: ${what}: looking changed nothing`, got.calls, [])
    return got
  }
}
