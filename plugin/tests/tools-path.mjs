// The cases of tools.mjs about the PATH: the programs and cargo are installed, but the shell does not find them, or finds others.
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { check, equal } from './harness.mjs'
import { BASH, Computer, VERSION, exported, find, last, sh, top } from './tools-computer.mjs'

export const pathCases = {
  'the PATH'() {
    // All is installed, but the PATH does not have cargo's folder.
    const hidden = (name, shell) => {
      const c = new Computer(name, { shell }).complete()
      c.path.shift()
      return c
    }
    // What the shell itself finds with that start file, when it is on this computer.
    const finds = (c, shell, file) => {
      if (!find(shell)) return
      const { stdout } = spawnSync(find(shell), ['-c', `. ${shell === 'fish' ? `"${path.join(c.home, file).replaceAll('$', '\\$')}"` : sh(path.join(c.home, file))}; command -v wave-factory`], { env: { HOME: c.home, PATH: '/usr/bin:/bin' }, encoding: 'utf8' })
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

    // XDG_CONFIG_HOME moves fish's settings.
    const xdg = hidden('xdg', '/usr/bin/fish')
    xdg.env.XDG_CONFIG_HOME = path.join(xdg.home, 'settings')
    xdg.run('install', 'path')
    equal('xdg: the file lies there', [xdg.file('settings/fish/conf.d/wave-factory.fish'), xdg.file('.config/fish/conf.d/wave-factory.fish')], [fishLine(xdg) + '\n', null])
    xdg.run('install', 'path')
    equal('xdg: the line is found there again', [xdg.file('settings/fish/conf.d/wave-factory.fish'), xdg.run('check').status], [fishLine(xdg) + '\n', 0])
    const own = hidden('xdg by the user', '/usr/bin/fish').file('settings/fish/config.fish', 'fish_add_path ~/.cargo/bin\n')
    own.env.XDG_CONFIG_HOME = path.join(own.home, 'settings')
    equal('xdg by the user: is enough', [own.run('install').status, own.file('settings/fish/conf.d/wave-factory.fish')], [0, null])

    const closed = hidden('a closed file', '/usr/bin/bash').file('.bashrc', '# mine\n')
    fs.chmodSync(path.join(closed.home, '.bashrc'), 0o444)
    // Nothing is closed for root.
    if (process.getuid() !== 0) {
      const got = closed.run('install')
      equal('a closed file: it says which line is missing where', [got.status, closed.file('.bashrc'), last(got)],
        [1, '# mine\n', `stopped: ${closed.home}/.bashrc cannot be written. Add this line to your shell's start file yourself: ${exported(closed)}`])
    }

    const other = hidden('another shell', '/bin/ash')
    other.sees('its line is for the user', 1, [`missing path: ${other.bin} is not in it`], [`  you path: add this line to the start file of your shell ash: ${exported(other)}`])
    equal('another shell: nothing is written', [other.run('install').status, fs.readdirSync(other.home)], [1, ['.cargo']])

    // Whoever does it, the PATH comes last: its folder is empty before.
    const bare = new Computer('bare', { shell: '/bin/ash' })
    const order = bare.run('check').todo
    equal('bare: the order of what is to install', order.map(l => l.trim().split(':')[0]),
      ['you git, cc, curl', 'you identity', 'you identity', 'here rust', 'here rust', 'here wave-factory, wave-viewer', 'you path'])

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

    // Such a folder is another one in each project: nothing of it runs, and no start file gets it.
    for (const name of ['CARGO_HOME', 'CARGO_INSTALL_ROOT']) {
      const c = new Computer(`${name} without a full path`).complete().file('.bashrc', '# mine\n')
      c.put('sed', 'exit 1', path.join(c.folder, 'project/tools/bin'))
      c.env[name] = 'tools'
      for (const command of ['check', 'install']) {
        const got = c.run(command)
        equal(`${c.name}: ${command}`, [got.status, got.out, got.calls, c.file('.bashrc'), got.err],
          [2, '', [], '# mine\n', `tools: ${name} is "tools", which is no full path. Set it to one or unset it, then run this again.\n`])
      }
    }
  },

  'the cargo that the agents run'() {
    // rustup lies in cargo's folder, and the distribution's Rust in one that comes first.
    const behind = (name, version, lacks, stable = '1.95.0', hasParts = true) => {
      const c = new Computer(name).complete().without('rustup', 'rustc', 'cargo').rustup({ stable }, 'stable', hasParts, path.join(top, `${name} it's $HOME/home/.cargo/bin`))
      c.packaged(version, lacks)
      c.path.reverse()
      return c.file('.bashrc', 'export PATH="$PATH:$HOME/.cargo/bin"\n')
    }
    for (const [name, version, lacks] of [['too old', '1.75.0', []], ['not complete', '1.95.0', ['clippy']]]) {
      const c = behind(name, version, lacks)
      c.sees("it hides rustup's", 1, ['ok rust: 1.95.0', `old path: another cargo (${c.folder}/usr/cargo), too old or not complete, comes before the one in ${c.bin}`], [`  here path: add to ${c.home}/.bashrc: ${exported(c)}`])
      const text = `export PATH="$PATH:$HOME/.cargo/bin"\n${exported(c)}\n`
      for (const time of ['once', 'twice']) equal(`${name}: ${time}: the user's own line stays, and ours stands there once`, [c.run('install').status, c.file('.bashrc')], [0, text])
      check(`${name}: this session still has the other one`, c.run('check').lines.some(l => l.startsWith('note path: ') && l.includes(`${c.folder}/usr/cargo still comes first`)))
      c.path.reverse()
      c.sees('in a new session', 0, ['ok path: the programs are found, or will be'], [])
    }
    // One yes is given to what `check` names, so `install` writes that line and no other.
    const kept = c => {
      const before = c.file('.bashrc') || ''
      const [named] = c.run('check').todo.filter(l => l.includes(' path: '))
      const prefix = `  here path: add to ${c.home}/.bashrc: `
      c.run('install')
      equal(`${c.name}: the line that check names is the one that install writes`, [named?.startsWith(prefix), c.file('.bashrc')], [true, `${before}${named?.slice(prefix.length)}\n`])
    }
    kept(behind('without parts', '1.75.0', [], '1.95.0', false))
    kept(behind('an older stable', '1.75.0', [], '1.80.0'))
    const root = new Computer('two folders named').git().put('cc', '').curl()
    root.env.CARGO_INSTALL_ROOT = path.join(root.home, 'mine')
    kept(root)
    const elsewhere = new Computer('no Rust').complete().without('rustup', 'rustc', 'cargo').curl()
    elsewhere.programs(VERSION, path.join(elsewhere.folder, 'other'))
    elsewhere.path[0] = path.join(elsewhere.folder, 'other')
    kept(elsewhere)
    // Rust's installer puts cargo into a folder that is in the PATH already.
    const known = new Computer('no Rust, but its folder').complete().without('rustup', 'rustc', 'cargo').curl()
    equal('no Rust, but its folder: no line is needed', [known.run('check').todo.filter(l => l.includes(' path: ')), known.run('install').status, known.file('.bashrc')], [[], 0, null])

    behind('good enough', '1.94.0', []).sees('it may stay in front', 0, ['ok path: the programs are found, or will be'], [])

    // The programs are found, but there is no cargo without the PATH.
    const c = new Computer('no cargo').complete().without('rustup', 'rustc', 'cargo')
    c.rustup({ stable: '1.95.0' }, 'stable', true, c.bin).programs(VERSION, path.join(c.folder, 'other'))
    c.path[0] = path.join(c.folder, 'other')
    c.sees('the programs alone are not enough', 1, [`ok wave-factory: ${VERSION}, ${c.folder}/other/wave-factory`, `missing path: ${c.bin} is not in it`], [`  here path: add to ${c.home}/.bashrc: ${exported(c)}`])

    // With CARGO_INSTALL_ROOT the programs lie in another folder than cargo, and both are needed.
    const two = new Computer('two folders').git().put('cc', '').curl()
    two.env.CARGO_INSTALL_ROOT = path.join(two.home, 'mine')
    const mine = path.join(two.home, 'mine/bin')
    equal('two folders: one line for both', [two.run('install').status, two.file('.bashrc')], [0, `export PATH=${sh(mine)}:${sh(two.bin)}:"$PATH" # for Wave Factory\n`])
    two.file('.bashrc', `export PATH=${sh(mine)}:"$PATH"\n`)
    equal('two folders: one of them is not enough', two.run('check').status, 1)
  },
}
