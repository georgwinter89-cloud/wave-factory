// Runs scripts/tools.sh, which looks for what Wave Factory needs and installs it, on the computers of tools-computer.mjs:
// node plugin/tests/tools.mjs
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { check, equal, failures } from './harness.mjs'
import { BASH, Computer, REPOSITORY, RUST, SCRIPTS, TOOLS, VERSION, constant, read, real, sh, top } from './tools-computer.mjs'

const CARGO_INSTALL = `cargo install --locked --git ${REPOSITORY} --tag v${VERSION} wave-factory wave-viewer`
const PROGRAMS = `  here wave-factory, wave-viewer: ${CARGO_INSTALL}`
const IDENTITY = ['  you identity: git config --global user.name "..."', '  you identity: git config --global user.email "..."']
const FETCH = to => `curl --proto '=https' --tlsv1.2 -sSfL -o ${to} https://sh.rustup.rs`
const SETUP = '-y --profile minimal --component rustfmt --component clippy'
const BESIDE = [
  `     when Rust is still older than ${RUST} or lacks a part after that, or instead of it, rustup's Rust beside this one:`,
  `  here rustup: bash ${/^[\w./-]+$/.test(TOOLS) ? TOOLS : sh(TOOLS)} install rustup`,
]
const exported = c => `export PATH=${sh(c.bin)}:"$PATH" # for Wave Factory`
const last = got => got.out.trimEnd().split('\n').pop()

const cases = {
  'the script and the rest of the repository fit together'() {
    for (const file of fs.readdirSync(SCRIPTS)) {
      const { status, stderr } = spawnSync(BASH, ['-n', path.join(SCRIPTS, file)], { encoding: 'utf8' })
      equal(`${file} is bash`, [status, stderr], [0, ''])
    }
    // Only what is wrong for sure: the versions of shellcheck differ in their advice.
    if (process.env.PATH.split(':').some(f => fs.existsSync(path.join(f, 'shellcheck')))) {
      const { status, stdout } = spawnSync('shellcheck', ['--severity=error', ...fs.readdirSync(SCRIPTS).map(f => path.join(SCRIPTS, f))], { encoding: 'utf8' })
      equal('shellcheck finds no error', [status, stdout], [0, ''])
    }
    const git = read('crates/wave-factory/src/doctor.rs').match(/const GIT: \(u32, u32\) = \((\d+), (\d+)\)/)
    equal('the oldest git, doctor.rs being expected', constant('GIT'), git && `${git[1]}.${git[2]}`)
    const workspace = read('Cargo.toml').match(/^\[workspace\.package\]\n((?:(?!\[).*\n)*)/m)[1]
    const of = key => (workspace.match(new RegExp(`^${key} = "([^"]+)"`, 'm')) || [])[1]
    // Without a rust-version in Cargo.toml there is only the script's number.
    equal('the oldest Rust, Cargo.toml being expected', RUST, of('rust-version') || RUST)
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
    check('nothing: the installer comes over https alone', new RegExp(`^curl --proto =https --tlsv1.2 -sSfL -o .*/tmp/[^/]+/rustup.sh https://sh.rustup.rs$`).test(fetched), fetched)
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
    const c = new Computer('old git', { release: 'ID="cachyos"\nID_LIKE="arch"\n', manager: 'pacman' }).complete().git('2.37.9', false)
    c.sees('old git', 1, ['old git: 2.37.9, needed is 2.38 or newer', 'missing identity: git has no name and no mail address for commits, so agents cannot commit'], [
      '  you git: sudo pacman -Syu --needed git', '     when git is still older than 2.38 after that: https://git-scm.com/downloads/linux', ...IDENTITY,
    ])
    c.git('2.38.0').sees('just new enough', 0, ['ok git: 2.38.0'], [])
    // The settings may hold a name that nobody can ask for yet.
    c.without('git').file('.gitconfig', '[user]\n').sees('settings but no git', 1, ['note identity: whether git has a name and an address for commits shows when git is there'])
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
    // The programs are built with it, so they wait.
    c.programs('0.0.1')
    const stopped = c.run('install')
    equal('packaged: nothing is built with a Rust that is not ready', [stopped.status, stopped.calls], [1, []])
    check('packaged: and it says why', /^stopped: the programs are built with Rust, and Rust is not ready/.test(last(stopped)), last(stopped))
    // By its name rustup goes beside it, and from then on it is the one that counts.
    const beside = c.curl().run('install', 'rustup')
    equal('packaged: rustup by its name', beside.calls.slice(1), [`installer ${SETUP}`])
    equal('packaged: then the rest', [c.run('install').status, c.run('check').lines.find(l => l.includes(' rust:'))], [0, 'ok rust: 1.95.0'])

    c.packaged('1.94.0')
    fs.rmSync(path.join(c.bin, 'rustup')), fs.rmSync(path.join(c.bin, 'rustc')), fs.rmSync(path.join(c.bin, 'cargo'))
    c.sees('complete', 0, [`ok rust: 1.94.0, ${c.folder}/usr/rustc, not from rustup`], [])
  },

  'the packages of the distributions'() {
    for (const [release, manager, command, rust] of [
      ['ID=debian\n', 'apt', 'sudo apt update && sudo apt install git build-essential', 'rustc cargo rustfmt rust-clippy'],
      ['ID=linuxmint\nID_LIKE="ubuntu debian"\n', 'apt', 'sudo apt update && sudo apt install git build-essential', 'rustc cargo rustfmt rust-clippy'],
      ['ID=fedora\n', 'dnf', 'sudo dnf install git gcc', 'rust cargo rustfmt clippy'],
      ['ID="rocky"\nID_LIKE="rhel centos fedora"\n', 'dnf', 'sudo dnf install git gcc', 'rust cargo rustfmt clippy'],
      ['ID=arch\n', 'pacman', 'sudo pacman -S --needed git gcc', 'rust'],
      ['ID="opensuse-tumbleweed"\nID_LIKE="opensuse suse"\n', 'zypper', 'sudo zypper install git gcc', 'rust cargo'],
      ['ID=alpine\n', 'apk', 'sudo apk add git build-base', 'rust cargo rustfmt rust-clippy'],
    ]) {
      const id = release.split('\n')[0]
      const c = new Computer(id.replaceAll('"', ''), { release, manager }).complete().without('git', 'cc')
      c.sees('one command for all', 1, ['missing git: not installed'], [`  you git, cc: ${command}`, ...IDENTITY])
      c.without('rustup', 'rustc', 'cargo').packaged('1.75.0')
      const todo = c.run('check').todo[0].replace('-Syu', '-S').replace(' --upgrade', '')
      equal(`${id}: Rust's packages stand in it too`, todo, `  you git, cc, rust: ${command} ${rust}`)
    }
    const fresh = name => new Computer(name).complete().without('cc')
    fresh('doas').without('sudo').sees('doas instead of sudo', 1, [], ['  you cc: doas apt update && doas apt install build-essential'])
    fresh('su').without('sudo', 'doas').sees('neither of them', 1, [], ["  you cc: su -c 'apt update && apt install build-essential'"])
    fresh('is root').put('id', 'echo 0').sees('root already', 1, [], ['  you cc: apt update && apt install build-essential'])
    // An unknown one, one whose system stays as it is, and one that only calls itself so.
    for (const [name, release, manager] of [['unknown', 'ID=mine\n', 'apt'], ['steam', 'ID=steamos\nID_LIKE=arch\n', 'pacman'], ['no apt', 'ID=debian\n', null], ['hostile', 'ID=$(touch hurt)\nID_LIKE=`touch hurt`\n', null]]) {
      const c = new Computer(name, { release, manager }).complete().without('git', 'cc')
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

    // The choice of a project or of a session is not asked, and looking downloads no toolchain.
    const project = new Computer('a project').complete()
    fs.writeFileSync(path.join(project.folder, 'project/rust-toolchain.toml'), '')
    project.env.RUSTUP_TOOLCHAIN = 'nightly-2020-01-01'
    project.sees('its own Rust', 0, ['ok rust: 1.95.0'], [])
  },

  'the installer of Rust'() {
    const fresh = name => new Computer(name).complete().without('rustup', 'rustc', 'cargo')
    const wget = fresh('wget')
    wget.put('wget', `while [ "$1" != -O ]; do shift; done; ${wget.installer('"$2"')}`)
    wget.sees('wget will do', 1, ['ok curl: not installed, but wget is'])
    const got = wget.run('install')
    check('wget: the same installer, and no redirect that could leave https', got.status === 0 && /^wget --max-redirect=0 -O .*\/rustup.sh https:\/\/sh\.rustup\.rs$/.test(got.calls[0]) && got.calls[1] === `installer ${SETUP}`, got)

    const page = fresh('a page').curl('echo "<html>please log in</html>" >"$2"').run('install')
    check('a page: something else than a script is not started', page.status === 1 && page.calls.length === 1 && /^stopped: .* is not Rust's installer/.test(last(page)), page)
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

  'the PATH'() {
    // All is installed, but the PATH does not have cargo's folder.
    const hidden = (name, shell) => {
      const c = new Computer(name, { shell }).complete()
      c.path.shift()
      return c
    }
    // What the shell itself finds with that start file, when it is on this computer.
    const finds = (c, shell, file) => {
      if (!process.env.PATH.split(':').some(f => fs.existsSync(path.join(f, shell)))) return
      const { stdout } = spawnSync(real(shell), ['-c', `. ${shell === 'fish' ? `"${path.join(c.home, file).replaceAll('$', '\\$')}"` : sh(path.join(c.home, file))}; command -v wave-factory`], { env: { HOME: c.home, PATH: '/usr/bin:/bin' }, encoding: 'utf8' })
      equal(`${c.name}: ${shell} finds the program then`, stdout.trim(), path.join(c.bin, 'wave-factory'))
    }
    const fishLine = c => `set -gx PATH '${c.bin.replaceAll("'", "\\'")}' $PATH # for Wave Factory`
    for (const [shell, file, line] of [['bash', '.bashrc', exported], ['zsh', '.zshrc', exported], ['fish', '.config/fish/conf.d/wave-factory.fish', fishLine]]) {
      const c = hidden(shell, `/usr/bin/${shell}`)
      // The last line has no end, and the bytes before are no text.
      const before = Buffer.concat([Buffer.from('# mine\r\n'), Buffer.from([0xff, 0xfe]), Buffer.from('\nalias a=b')])
      c.file(file, before)
      const got = c.sees('not in the PATH', 1, [`missing path: ${c.bin} is not in it`, `ok wave-factory: ${VERSION}, ${c.bin}/wave-factory`], [`  here path: add to ${c.home}/${file}: ${line(c)}`])
      const after = Buffer.concat([before, Buffer.from(`\n${line(c)}\n`)])
      for (const time of ['once', 'twice']) {
        const { status } = c.run('install')
        check(`${shell}: ${time}: every other byte is kept, and the line stands there once`, status === 0 && after.equals(fs.readFileSync(path.join(c.home, file))), c.file(file))
      }
      check(`${shell}: then it is a note`, got.status === 1 && c.run('check').lines.some(l => l.startsWith('note path: ')))
      fs.writeFileSync(path.join(c.home, file), `${line(c)}\n`)
      finds(c, shell, file)
    }

    const zdotdir = hidden('zdotdir', '/bin/zsh')
    zdotdir.env.ZDOTDIR = path.join(zdotdir.home, 'zsh')
    zdotdir.run('install', 'path')
    equal('zdotdir: the file lies there', [zdotdir.file('zsh/.zshrc'), zdotdir.file('.zshrc')], [exported(zdotdir) + '\n', null])

    // What is there already, by rustup or by the user. A comment, or a program of that folder, is not it.
    for (const [name, shell, file, content, there] of [
      ['by rustup', 'bash', '.bashrc', '. "$HOME/.cargo/env"\n', true],
      ['by rustup in zshenv', 'zsh', '.zshenv', '. "$HOME/.cargo/env"\n', true],
      ['by rustup for fish', 'fish', '.config/fish/conf.d/rustup.fish', 'source "$HOME/.cargo/env.fish"\n', true],
      ['by the user', 'bash', '.bashrc', 'export PATH="$HOME/.cargo/bin:$PATH"\n', true],
      ['by the user for fish', 'fish', '.config/fish/config.fish', 'fish_add_path ~/.cargo/bin\n', true],
      ['in a comment', 'bash', '.bashrc', '  # export PATH="$HOME/.cargo/bin:$PATH"\n', false],
      ['an alias', 'bash', '.bashrc', 'alias w=~/.cargo/bin/wave-factory\n', false],
    ]) {
      const c = hidden(name, `/usr/bin/${shell}`).file(file, content).file('.cargo/env', '')
      equal(`${name}: ${there ? 'is enough' : 'is not enough'}`, c.run('check').status, there ? 0 : 1)
      c.run('install')
      equal(`${name}: the file after an install`, c.file(file), there ? content : `${content}${exported(c)}\n`)
    }
    const gone = hidden('rustup is gone', '/usr/bin/bash').file('.bashrc', '. "$HOME/.cargo/env"\n')
    equal('rustup is gone: its line without its file does nothing', gone.run('check').status, 1)

    const other = hidden('another shell', '/bin/ash')
    other.sees('its line is for the user', 1, [`missing path: ${other.bin} is not in it`], [`  you path: add this line to the start file of your shell ash: ${exported(other)}`])
    equal('another shell: nothing is written', [other.run('install').status, fs.readdirSync(other.home)], [1, ['.cargo']])

    // A start file may be a link: inside of the home it is followed, outside of it the user decides.
    const inside = hidden('a link inside', '/usr/bin/bash').file('dotfiles/bashrc', '# mine\n')
    fs.symlinkSync('dotfiles/bashrc', path.join(inside.home, '.bashrc'))
    inside.run('install')
    check('a link inside: the file behind it has the line, the link stays', fs.lstatSync(path.join(inside.home, '.bashrc')).isSymbolicLink() && inside.file('dotfiles/bashrc') === `# mine\n${exported(inside)}\n`)
    const outside = hidden('a link outside', '/usr/bin/bash')
    const shared = path.join(outside.folder, 'shared')
    fs.writeFileSync(shared, '# of all\n')
    fs.symlinkSync(shared, path.join(outside.home, '.bashrc'))
    const [todo] = outside.sees('it is for the user', 1, [`missing path: ${outside.bin} is not in it`]).todo
    equal('a link outside: nothing is written', [outside.run('install').status, fs.readFileSync(shared, 'utf8')], [1, '# of all\n'])
    spawnSync(BASH, ['-c', todo.slice(todo.indexOf('printf '))])
    equal('a link outside: the command for the user does it', [fs.readFileSync(shared, 'utf8'), outside.run('check').status], [`# of all\n${exported(outside)}\n`, 0])
  },

  'cargo\'s folder in another place'() {
    const c = new Computer('moved').complete()
    fs.renameSync(path.join(c.home, '.cargo'), path.join(c.home, 'rust'))
    c.path.shift()
    c.env.CARGO_HOME = path.join(c.home, 'rust')
    c.sees('CARGO_HOME', 1, [`ok wave-factory: ${VERSION}, ${c.home}/rust/bin/wave-factory`, `missing path: ${c.home}/rust/bin is not in it`])
    c.env.CARGO_INSTALL_ROOT = path.join(c.home, 'mine')
    c.sees('CARGO_INSTALL_ROOT', 1, ['missing wave-factory: not installed', `missing path: ${c.home}/mine/bin is not in it`])
    equal('moved: found where cargo puts them', c.run('install').status, 0)
  },

  'wrong use'() {
    const c = new Computer('use').complete().programs('0.0.9')
    for (const args of [[], ['chek'], ['check', 'git'], ['install', 'git'], ['install', 'path', '--force']]) {
      const got = c.run(...args)
      check(`use: "${args.join(' ')}" is refused, with what there is, and nothing is done`, got.status === 2 && !got.calls.length && !got.out && /wave-factory|takes nothing/.test(got.err), got)
    }
    equal('use: the help', [c.run('--help').status, c.run('--help').out.split('\n')[0]], [0, 'usage: bash tools.sh check'])
    const mac = c.put('uname', 'echo Darwin').run('check')
    equal('use: another system', [mac.status, mac.out, mac.err], [2, '', 'tools: Wave Factory runs on Linux only, and this is Darwin.\n'])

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
