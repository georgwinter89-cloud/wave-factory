// Runs scripts/tools.sh, which looks for what Wave Factory needs and installs it, on the computers of tools-computer.mjs, and
// the script of the plugin's hook (hook.mjs): node plugin/tests/tools.mjs
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { check, equal, failures } from './harness.mjs'
import { BASH, BESIDE, CARGO_INSTALL, Computer, FETCH, IDENTITY, PROGRAMS, REPOSITORY, RUST, SCRIPTS, SETUP, VERSION, constant, exported, find, last, read, sh, top } from './tools-computer.mjs'
import { hookCases } from './hook.mjs'
import { macCases } from './tools-mac.mjs'
import { pathCases } from './tools-path.mjs'

const cases = {
  'the script and the rest of the repository fit together'() {
    for (const file of fs.readdirSync(SCRIPTS)) {
      const { status, stderr } = spawnSync(BASH, ['-n', path.join(SCRIPTS, file)], { encoding: 'utf8' })
      equal(`${file} is bash`, [status, stderr], [0, ''])
    }
    // Only what is wrong for sure: the versions of shellcheck differ in their advice.
    if (find('shellcheck')) {
      const { status, stdout } = spawnSync('shellcheck', ['--severity=error', ...fs.readdirSync(SCRIPTS).map(f => path.join(SCRIPTS, f))], { encoding: 'utf8' })
      equal('shellcheck finds no error', [status, stdout], [0, ''])
    }
    const git = read('crates/wave-factory/src/doctor.rs').match(/const GIT: \(u32, u32\) = \((\d+), (\d+)\)/)
    equal('the oldest git, doctor.rs being expected', constant('GIT'), git && `${git[1]}.${git[2]}`)
    const workspace = read('Cargo.toml').match(/^\[workspace\.package\]\n((?:(?!\[).*\n)*)/m)[1]
    const of = key => (workspace.match(new RegExp(`^${key} = "([^"]+)"`, 'm')) || [])[1]
    equal('the oldest Rust, Cargo.toml being expected', RUST, of('rust-version'))
    equal('the address of the repository, Cargo.toml being expected', REPOSITORY, of('repository'))
  },

  'nothing there'() {
    // Without getent the login shell stands in /etc/passwd.
    const c = new Computer('nothing', { passwd: '/usr/bin/bash' }).without('getent')
    const got = c.run('check')
    equal('nothing: the lines', got.lines, [
      'ok system: Linux, x86_64',
      'note systemd: it does not run for you, so projects cannot share one memory limit; everything else works',
      'missing git: not installed',
      'missing identity: git has no name and no mail address for commits, so agents cannot commit',
      'missing cc: there is no C linker, and cargo cannot build without one',
      'missing rust: not installed',
      'missing curl: it fetches Rust\'s installer',
      'missing wave-factory: not installed',
      'missing wave-viewer: not installed',
      `missing path: ${c.bin} is not in it`,
      'note claude: not found in the PATH',
      'note gh: not installed, needed for releases alone',
    ])
    equal('nothing: what is to install, in its order', got.todo, [
      '  you git, cc, curl: sudo apt update && sudo apt install git build-essential curl ca-certificates',
      ...IDENTITY,
      `  here rust: ${FETCH("'<temporary folder>/rustup.sh'")}`,
      `  here rust: sh '<temporary folder>/rustup.sh' ${SETUP}`,
      PROGRAMS,
      `  here path: add to ${c.home}/.bashrc: ${exported(c)}`,
    ])
    equal('nothing: exit code, and nothing was changed', [got.status, got.calls, fs.readdirSync(c.home)], [1, [], []])

    const stopped = c.run('install')
    equal('nothing: without curl nothing is fetched', [stopped.status, stopped.calls], [1, []])
    check('nothing: the last line says what is missing', /^stopped: .*curl is missing/.test(last(stopped)), last(stopped))

    // The user has typed their command: now the rest installs itself, in one go.
    c.git().put('cc', '').curl()
    const done = c.run('install')
    equal('nothing: installed', [done.status, done.todo], [0, []])
    const [fetched, started, ...built] = done.calls
    check('nothing: the installer comes over https alone', new RegExp(`^curl --proto =https --tlsv1.2 -sSfL -o .*/tmp\\.[^/]+/rustup.sh https://sh.rustup.rs$`).test(fetched), fetched)
    equal('nothing: the installer runs after it is there, with its options', started, `installer ${SETUP}`)
    equal('nothing: the programs are built outside of the project', built, [CARGO_INSTALL, 'built with 1.95.0 in /'])
    check('nothing: each command is printed before it runs', done.out.indexOf('$ curl --proto') >= 0 && done.out.indexOf('$ curl --proto') < done.out.indexOf('$ sh ') && done.out.indexOf('$ sh ') < done.out.indexOf(`$ ${CARGO_INSTALL}`), done.out)
    equal('nothing: the PATH for the next terminal', c.file('.bashrc'), exported(c) + '\n')
    check('nothing: this session gets full paths', done.lines.includes(`ok wave-factory: ${VERSION}, ${c.bin}/wave-factory`) && done.lines.some(l => l.startsWith('note path: ') && l.includes('Open a new terminal')), done.lines)
    const again = c.run('install')
    equal('nothing: the second time nothing is done', [again.status, again.calls, c.file('.bashrc')], [0, [], exported(c) + '\n'])
  },

  'everything there'() {
    const c = new Computer('everything').complete()
    equal('everything: the lines', c.sees('all is fine', 0, [], []).lines, [
      'ok system: Linux, x86_64', 'ok systemd: it runs for you', 'ok git: 2.45.1', 'ok identity: git has a name and an address for commits',
      `ok cc: ${c.folder}/usr/cc`, 'ok rust: 1.95.0', `ok wave-factory: ${VERSION}, ${c.bin}/wave-factory`, `ok wave-viewer: ${VERSION}, ${c.bin}/wave-viewer`,
      'ok path: the programs are found, or will be', 'note claude: 2.1.0', 'note gh: 2.50.0, needed for releases alone',
    ])
    const got = c.run('install')
    equal('everything: nothing is installed', [got.status, got.calls, c.file('.bashrc')], [0, [], null])
  },

  'an old git, and no identity'() {
    const c = new Computer('old git', { release: 'ID="endeavouros"\nID_LIKE="arch"\n', manager: 'pacman' }).complete().git('2.37.9', false)
    c.sees('old git', 1, ['old git: 2.37.9, needed is 2.38 or newer', 'missing identity: git has no name and no mail address for commits, so agents cannot commit'], [
      '  you git: sudo pacman -Syu --needed git', '     when git is still older than 2.38 after that: https://git-scm.com/downloads/linux', ...IDENTITY,
    ])
    c.git('2.38.0').sees('just new enough', 0, ['ok git: 2.38.0'], [])
    // The first number counts before the second.
    c.git('3.0.1').sees('a new first number', 0, ['ok git: 3.0.1'], [])
    c.git('1.99.0').sees('an old first number', 1, ['old git: 1.99.0, needed is 2.38 or newer'])
    // The settings may hold a name that nobody can ask for yet.
    c.without('git').file('.gitconfig', '[user]\n').sees('settings but no git', 1, ['note identity: whether git has a name and an address for commits shows when git is there'])
    c.env.XDG_CONFIG_HOME = path.join(c.home, 'settings')
    fs.rmSync(path.join(c.home, '.gitconfig'))
    c.sees('no settings and no git', 1, ['missing identity: git has no name and no mail address for commits, so agents cannot commit'])
    c.file('settings/git/config', '[user]\n').sees('settings in XDG_CONFIG_HOME but no git', 1, ['note identity: whether git has a name and an address for commits shows when git is there'])
    const shown = c.git().run('check').out
    check('old git: the address of the user is not shown', !shown.includes('pat@'), shown)
  },

  'Rust from a distribution'() {
    const c = new Computer('packaged').complete().without('rustup', 'rustc', 'cargo').packaged('1.94.0', ['clippy'])
    c.sees('without clippy', 1, [`missing rust: 1.94.0, ${c.folder}/usr/rustc, not from rustup, without clippy`], ['  you rust: sudo apt update && sudo apt install rust-clippy', ...BESIDE])
    const kept = c.run('install')
    equal('packaged: rustup is not put over it unasked', [kept.status, kept.calls], [1, []])
    c.packaged('1.75.0', ['rustfmt', 'clippy']).sees('too old', 1, [`old rust: 1.75.0, ${c.folder}/usr/rustc, not from rustup, without rustfmt, clippy; needed is ${RUST} or newer`], [
      '  you rust: sudo apt update && sudo apt install rustc cargo rustfmt rust-clippy', ...BESIDE,
    ])
    // rustc and cargo are packages of their own there, so one may be alone.
    c.without('cargo').sees('rustc alone', 1, [`old rust: 1.75.0, ${c.folder}/usr/rustc, not from rustup, without cargo, rustfmt, clippy; needed is ${RUST} or newer`])
    c.packaged('1.94.0').without('cargo').sees('a new rustc alone', 1, [`missing rust: 1.94.0, ${c.folder}/usr/rustc, not from rustup, without cargo, rustfmt, clippy`], [
      '  you rust: sudo apt update && sudo apt install cargo rustfmt rust-clippy', ...BESIDE,
    ])
    c.packaged('1.94.0', ['rustfmt', 'clippy']).without('rustc').sees('cargo alone', 1, [`missing rust: ${c.folder}/usr/cargo, not from rustup, without rustc, rustfmt, clippy`], [
      '  you rust: sudo apt update && sudo apt install rustc rustfmt rust-clippy', ...BESIDE,
    ])
    c.packaged('1.75.0', ['rustfmt', 'clippy'])
    // The programs are built with it, so they wait.
    c.programs('0.0.1')
    const stopped = c.run('install')
    equal('packaged: nothing is built with a Rust that is not ready', [stopped.status, stopped.calls], [1, []])
    check('packaged: and it says why', /^stopped: the programs are built with Rust, and Rust is not ready/.test(last(stopped)), last(stopped))
    // By its name rustup goes beside it, and from then on it is the one that counts.
    const beside = c.curl().run('install', 'rustup')
    equal('packaged: rustup by its name', beside.calls.slice(1), [`installer ${SETUP}`])
    equal('packaged: then the rest', [c.run('install').status, c.run('check').lines.find(l => l.includes(' rust:'))], [0, 'ok rust: 1.95.0'])

    // A rustup that is there but comes later in the PATH is not fetched a second time.
    const later = new Computer('rustup later').complete().without('rustup', 'rustc', 'cargo').packaged('1.75.0').curl()
    later.path.push(path.join(later.folder, 'later'))
    fs.mkdirSync(path.join(later.folder, 'later'))
    const unchanged = later.rustup({ stable: '1.95.0' }, 'stable', true, path.join(later.folder, 'later')).run('install', 'rustup')
    equal('rustup later: nothing is done', [unchanged.status, unchanged.calls], [1, []])
    equal('rustup later: and it says why', last(unchanged), `stopped: rustup is there already (${later.folder}/later/rustup), but ${later.folder}/usr/rustc comes before it in the PATH. Remove that one, or put rustup's folder in front.`)

    c.packaged('1.94.0')
    fs.rmSync(path.join(c.bin, 'rustup')), fs.rmSync(path.join(c.bin, 'rustc')), fs.rmSync(path.join(c.bin, 'cargo'))
    c.sees('complete', 0, [`ok rust: 1.94.0, ${c.folder}/usr/rustc, not from rustup`], [])
  },

  'the packages of the distributions'() {
    const byHand = parts => `  you rust: install with the package manager of your distribution: ${parts}`
    // The command for git and a linker, and the one when Rust is too old as well, which has to bring newer packages.
    for (const [release, manager, command, withRust, ...more] of [
      ['ID=debian\n', 'apt', 'sudo apt update && sudo apt install git build-essential', 'sudo apt update && sudo apt install git build-essential rustc cargo rustfmt rust-clippy'],
      ['ID=linuxmint\nID_LIKE="ubuntu debian"\n', 'apt', 'sudo apt update && sudo apt install git build-essential', 'sudo apt update && sudo apt install git build-essential rustc cargo rustfmt rust-clippy'],
      ['ID=fedora\n', 'dnf', 'sudo dnf install git gcc', 'sudo dnf install git gcc rust cargo rustfmt clippy'],
      ['ID="rocky"\nID_LIKE="rhel centos fedora"\n', 'dnf', 'sudo dnf install git gcc', 'sudo dnf install git gcc rust cargo rustfmt clippy'],
      ['ID=arch\n', 'pacman', 'sudo pacman -S --needed git gcc', 'sudo pacman -Syu --needed git gcc rust'],
      ['ID="opensuse-tumbleweed"\nID_LIKE="opensuse suse"\n', 'zypper', 'sudo zypper install git gcc', 'sudo zypper install git gcc rust cargo', byHand('rustfmt, clippy')],
      ['ID=alpine\n', 'apk', 'sudo apk add git build-base', 'sudo apk add --upgrade git build-base rust cargo rustfmt rust-clippy'],
    ]) {
      const c = new Computer(release.split('\n')[0].replaceAll('"', ''), { release, manager }).complete().without('git', 'cc')
      c.sees('one command for all', 1, ['missing git: not installed'], [`  you git, cc: ${command}`, ...IDENTITY])
      c.without('rustup', 'rustc', 'cargo').packaged('1.75.0')
      c.sees("Rust's packages stand in it too", 1, ['missing git: not installed'], [`  you git, cc, rust: ${withRust}`, ...more, ...BESIDE, ...IDENTITY])
    }
    const fresh = name => new Computer(name).complete().without('cc')
    fresh('doas').without('sudo').sees('doas instead of sudo', 1, [], ['  you cc: doas apt update && doas apt install build-essential'])
    fresh('su').without('sudo', 'doas').sees('neither of them', 1, [], ["  you cc: su -c 'apt update && apt install build-essential'"])
    fresh('is root').put('id', 'echo 0').sees('root already', 1, [], ['  you cc: apt update && apt install build-essential'])
    // An unknown one, one whose system stays as it is, and one that only calls itself so.
    for (const [name, release, manager, ostree] of [['unknown', 'ID=mine\n', 'apt'], ['steam', 'ID=steamos\nID_LIKE=arch\n', 'pacman'],
      ['microos', 'ID="opensuse-microos"\nID_LIKE="suse opensuse"\n', 'zypper'], ['silverblue', 'ID=fedora\n', 'dnf', true], ['no apt', 'ID=debian\n', null], ['hostile', 'ID=$(touch hurt)\nID_LIKE=`touch hurt`\n', null]]) {
      const c = new Computer(name, { release, manager, ostree }).complete().without('git', 'cc')
      c.sees('what is needed, without a command', 1, [], ['  you git, cc: install with the package manager of your distribution: git, a C compiler (cc)', ...IDENTITY])
      check(`${name}: nothing of the file is run`, !fs.existsSync(path.join(c.folder, 'project/hurt')))
    }
  },

  'rustup'() {
    const without = (name, ...rustup) => new Computer(name).complete().without('rustup', 'rustc', 'cargo').rustup(...rustup)
    const step = { default: 'rustup default stable', update: 'rustup update stable', parts: 'rustup component add rustfmt clippy' }
    const here = (...steps) => steps.map(s => `  here rust: ${step[s]}`)

    const none = without('no toolchain', {}, null)
    none.sees('no toolchain', 1, ['missing rust: rustup is there, but it has no toolchain to run'], here('default', 'update', 'parts'))
    equal('no toolchain: installed', [none.run('install').calls, none.run('check').status], [Object.values(step), 0])

    const parts = without('no parts', { stable: '1.95.0' }, 'stable', false)
    parts.sees('without its parts', 1, ['missing rust: 1.95.0, without rustfmt, clippy'], here('parts'))
    equal('no parts: installed', [parts.run('install').calls, parts.run('check').status], [[step.parts], 0])

    const old = without('old stable', { stable: '1.80.1' })
    old.sees('old', 1, [`old rust: 1.80.1; needed is ${RUST} or newer`], here('update'))
    fs.writeFileSync(path.join(old.folder, 'state/no-network'), '')
    const failed = old.programs('0.0.1').run('install')
    equal('old stable: a failure is the end', [failed.status, failed.calls], [1, [step.update]])
    check('old stable: with its message, and what to do', failed.err.includes('error: could not download') && /^stopped: rustup failed\. .*run this again/.test(last(failed)), [failed.err, last(failed)])
    fs.rmSync(path.join(old.folder, 'state/no-network'))
    equal('old stable: installed', [old.run('install').calls[0], old.run('check').status], [step.update, 0])

    // A default that the user has chosen stays, and the programs are built with stable.
    const pinned = without('old default', { '1.80': '1.80.0', stable: '1.95.0' }, '1.80').programs('0.0.1')
    pinned.sees('stable is new enough', 1, ['ok rust: 1.95.0 as the toolchain stable; your default stays 1.80.0'], [`  here wave-factory, wave-viewer: rustup run stable ${CARGO_INSTALL}`])
    const built = pinned.run('install')
    equal('old default: built with stable', [built.status, built.calls.filter(l => l.startsWith('built'))], [0, ['built with 1.95.0 in /']])
    equal('old default: the default is the same', fs.readFileSync(path.join(pinned.folder, 'state/default'), 'utf8'), '1.80\n')

    // A default that does not run is still the user's choice: it is named, never replaced.
    const LATER = '     or, when it is a toolchain of your own, bring its folder back; or take stable for every project: rustup default stable'
    // rustup says the whole name.
    const LONG = 'nightly-2026-11-01-x86_64-unknown-linux-gnu'
    const gone = without('default gone', {}, 'nightly-2026-11-01').programs('0.0.1')
    gone.sees('the default does not run', 1, [`missing rust: your default toolchain ${LONG} does not run`], [`  you rust: rustup toolchain install ${LONG}`, LATER, ...here('update'), PROGRAMS])
    const beside = gone.run('install')
    equal('default gone: stable builds the programs, and the default stays', [beside.calls, fs.readFileSync(path.join(gone.folder, 'state/default'), 'utf8')],
      [[step.update, `rustup run stable ${CARGO_INSTALL}`, CARGO_INSTALL, 'built with 1.95.0 in /'], 'nightly-2026-11-01\n'])
    gone.sees('what is left is for the user', 1, [`missing rust: your default toolchain ${LONG} does not run; stable does, and is 1.95.0`, `ok wave-factory: ${VERSION}, ${gone.bin}/wave-factory`], [`  you rust: rustup toolchain install ${LONG}`, LATER])
    const lost = without('stable gone', {}, 'stable')
    lost.sees('stable is the default and does not run', 1, ['missing rust: rustup is there, but its default toolchain stable-x86_64-unknown-linux-gnu does not run'], here('update', 'parts'))
    equal('stable gone: installed', [lost.run('install').calls, lost.run('check').status], [[step.update, step.parts], 0])

    // The choice of a project or of a session is not asked, and looking downloads no toolchain.
    const project = new Computer('a project').complete()
    fs.writeFileSync(path.join(project.folder, 'project/rust-toolchain.toml'), '')
    project.env.RUSTUP_TOOLCHAIN = 'nightly-2020-01-01'
    project.sees('its own Rust', 0, ['ok rust: 1.95.0'], [])
  },

  'the installer of Rust'() {
    const fresh = name => new Computer(name).complete().without('rustup', 'rustc', 'cargo')
    const wget = fresh('wget').wget()
    wget.sees('wget will do', 1, ['ok curl: not installed, but wget is'])
    const got = wget.run('install')
    check('wget: the same installer, and no redirect that could leave https', got.status === 0 && /^wget --max-redirect=0 -O .*\/rustup.sh https:\/\/sh\.rustup\.rs$/.test(got.calls[0]) && got.calls[1] === `installer ${SETUP}`, got)

    const simple = fresh('a simple wget').wget(false)
    simple.sees('one that cannot keep to https does not count', 1, ["missing curl: it fetches Rust's installer"])
    equal('a simple wget: curl is among the packages', simple.run('check').todo[0], '  you curl: sudo apt update && sudo apt install curl ca-certificates')
    const refused = simple.run('install')
    check('a simple wget: it is not started', refused.status === 1 && !refused.calls.length && /^stopped: .*curl is missing/.test(last(refused)), refused)

    const page = fresh('a page').curl('echo "<html>please log in</html>" >"$2"').run('install')
    check('a page: something else than a script is not started', page.status === 1 && page.calls.length === 1 && /^stopped: .* is not Rust's installer/.test(last(page)), page)
    const failing = fresh('a failing installer').curl(`printf '#!/bin/sh\\nexit 3\\n' >"$2"`).run('install')
    check('a failing installer: it is the end', failing.status === 1 && failing.calls.length === 1 && /^stopped: Rust's installer failed\./.test(last(failing)), failing)
    const full = fresh('no room').curl().put('mktemp', 'exit 1').run('install')
    check('no room: without a temporary folder nothing is fetched', full.status === 1 && !full.calls.some(l => /^(curl|installer)/.test(l)) && /^stopped: no temporary folder can be made in /.test(last(full)), full)
    const cut = fresh('no network').curl('echo "echo hurt" >"$2"; echo "curl: (6) Could not resolve host" >&2; exit 6').run('install')
    check('no network: what came of it is not started', cut.status === 1 && cut.calls.length === 1 && cut.err.includes('Could not resolve host') && /^stopped: .*could not be fetched/.test(last(cut)), cut)
  },

  'programs of another version'() {
    for (const [name, version] of [['older', '0.0.9'], ['newer', '99.0.0']]) {
      const c = new Computer(name).complete().programs(version)
      c.sees('not the plugin\'s', 1, [`old wave-viewer: ${c.bin}/wave-viewer is ${version}, and the plugin is ${VERSION}`], [PROGRAMS])
      equal(`${name}: replaced`, [c.run('install', 'wave-viewer').calls[0], c.run('check').status], [CARGO_INSTALL, 0])
    }
    const linker = new Computer('no linker').complete().programs('0.0.9').without('cc').run('install')
    check('no linker: nothing is built, and it says who can help', linker.status === 1 && !linker.calls.length && /^stopped: .*C linker/.test(last(linker)), linker)

    // What cargo says when there is no such tag.
    const tag = new Computer('no release').complete().without('cargo').programs('0.0.9')
    tag.put('cargo', `case $1 in install) echo "error: failed to find tag \\\`v${VERSION}\\\`" >&2; exit 101 ;; *) echo 'cargo 1.95.0' ;; esac`)
    const got = tag.run('install')
    equal('no release: tried once, with this version alone', [got.status, got.calls], [1, [CARGO_INSTALL]])
    check('no release: cargo\'s words and ours', got.out.includes('failed to find tag') && last(got).includes(`version ${VERSION} of Wave Factory has no release yet`) && tag.file('.bashrc') === null, got.out)
    tag.put('cargo', `case $1 in install) echo "fatal: couldn't find remote ref refs/tags/v${VERSION}" >&2; exit 101 ;; *) echo 'cargo 1.95.0' ;; esac`)
    check('no release: the same in the words of git', last(tag.run('install')).includes(`version ${VERSION} of Wave Factory has no release yet`))
    tag.put('cargo', 'case $1 in install) echo "error: could not compile" >&2; exit 101 ;; *) echo "cargo 1.95.0" ;; esac')
    check('no release: another failure is not called that', /^stopped: cargo could not install the programs/.test(last(tag.run('install'))))

    // Another copy in front would hide the new one for ever.
    const front = new Computer('in front').complete()
    front.path.unshift(path.join(front.folder, 'other'))
    front.programs('0.0.9', path.join(front.folder, 'other'))
    front.sees('a copy in front', 1, [`ok wave-factory: ${VERSION}, ${front.bin}/wave-factory`, `old path: another wave-factory and wave-viewer comes before the one in ${front.bin}`],
      ['wave-factory', 'wave-viewer'].map(p => `  you path: mv ${sh(`${front.folder}/other/${p}`)} ${sh(`${front.folder}/other/${p}.old`)}`))
    // Elsewhere is fine as long as it is the right one.
    const elsewhere = new Computer('elsewhere').complete().programs(VERSION, path.join(top, "elsewhere it's $HOME/other"))
    fs.rmSync(elsewhere.bin, { recursive: true })
    elsewhere.path[0] = path.join(elsewhere.folder, 'other')
    elsewhere.sees('another folder', 0, [`ok wave-factory: ${VERSION}, ${elsewhere.folder}/other/wave-factory`, 'ok path: the programs are found, or will be'], [])
  },

  ...pathCases,
  ...hookCases,

  ...macCases,

  'wrong use'() {
    const c = new Computer('use').complete().programs('0.0.9')
    for (const args of [[], ['chek'], ['check', 'git'], ['install', 'git'], ['install', 'path', '--force']]) {
      const got = c.run(...args)
      check(`use: "${args.join(' ')}" is refused, with what there is, and nothing is done`, got.status === 2 && !got.calls.length && !got.out && /wave-factory|takes nothing/.test(got.err), got)
    }
    equal('use: the help', [c.run('--help').status, c.run('--help').out.split('\n')[0]], [0, 'usage: bash tools.sh check'])
    const other = c.put('uname', 'echo FreeBSD').run('check')
    equal('use: another system', [other.status, other.out, other.err], [2, '', 'tools: Wave Factory runs on Linux and macOS only, and this is FreeBSD.\n'])

    // The version becomes a part of a command, so it has to look like one.
    const odd = new Computer('odd version').complete()
    fs.cpSync(SCRIPTS, path.join(odd.folder, 'plugin/scripts'), { recursive: true })
    fs.mkdirSync(path.join(odd.folder, 'plugin/.claude-plugin'))
    odd.script = path.join(odd.folder, 'plugin/scripts/tools.sh')
    const manifest = version => fs.writeFileSync(path.join(odd.folder, 'plugin/.claude-plugin/plugin.json'), JSON.stringify({ name: 'x', version }))
    manifest('1.0.0 --path /tmp')
    const got = odd.run('install')
    check('odd version: refused', got.status === 2 && !got.calls.length && got.err.includes('version cannot be read'), got)
    manifest('7.8.9-rc.1')
    check('odd version: the tag is the plugin\'s version', odd.run('check').todo[0].includes(' --tag v7.8.9-rc.1 '))
  },
}

try {
  for (const name of Object.keys(cases)) cases[name]()
} finally {
  fs.rmSync(top, { recursive: true, force: true })
}

const failed = failures()
console.log(failed ? `tools: ${failed} failed` : 'tools: green')
process.exit(failed ? 1 : 0)
