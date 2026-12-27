import { check, equal } from './harness.mjs'
import { BESIDE, CARGO_INSTALL, Computer, FETCH, IDENTITY, PROGRAMS, SETUP, exported, last, sh } from './tools-computer.mjs'

const mac = (name, options) => new Computer(name, { mac: true, shell: '/bin/zsh', manager: null, ...options })
const MEMORY = 'note memory: projects cannot share one memory limit on macOS; everything else works'

export const macCases = {
  'a Mac without anything'() {
    const c = mac('mac nothing').curl()
    const got = c.run('check')
    equal('mac nothing: the first lines say macOS, its version and the memory limit', got.lines.slice(0, 2), ['ok system: macOS 15.4.1, arm64', MEMORY])
    check('mac nothing: no line for systemd', !got.out.includes('systemd'), got.out)
    equal('mac nothing: the lines that say what is missing', got.lines.filter(l => /^(missing|old) (git|cc|rust|curl)/.test(l)), [
      'missing git: not installed',
      'missing cc: there is no C linker, and cargo cannot build without one',
      'missing rust: not installed',
    ])
    equal('mac nothing: what is to install, in its order', got.todo, [
      '  you git, cc: xcode-select --install',
      ...IDENTITY,
      `  here rust: ${FETCH("'<temporary folder>/rustup.sh'")}`,
      `  here rust: sh '<temporary folder>/rustup.sh' ${SETUP}`,
      PROGRAMS,
      `  here path: add to ${c.home}/.zshrc: ${exported(c)}`,
    ])
    equal('mac nothing: looking changed nothing', [got.status, got.calls], [1, []])
  },

  'a Mac with the command line tools, Homebrew and an old git and Rust'() {
    const c = mac('mac brew').curl().tools(true).git('2.30.0').put('cc', '').put('brew', 'exit 1').packaged('1.70.0')
    const got = c.run('check')
    check('mac brew: git is old', got.lines.includes('old git: 2.30.0, needed is 2.38 or newer'), got.lines)
    check('mac brew: cc is ok', got.lines.some(l => l.startsWith('ok cc: ')), got.lines)
    equal('mac brew: packages come from Homebrew, without sudo, and nothing for cc', got.todo.slice(0, 3), [
      `  you git, rust: ${sh(c.folder + '/usr/brew')} install git rust`,
      BESIDE[0],
      BESIDE[1],
    ])
    check('mac brew: nothing there is for xcode-select', !got.out.includes('xcode-select'), got.out)
    equal('mac brew: looking changed nothing', got.calls, [])
  },

  'a Mac without Homebrew'() {
    const c = mac('mac plain').curl().tools(true).git('2.30.0').put('cc', '').rustup().programs()
    const got = c.run('check')
    equal('mac plain: an old git is for Homebrew', got.todo.slice(0, 1), ['  you git: install Homebrew (https://brew.sh) and then `brew install`: git'])
  },

  'a Mac whose Apple stubs would open a dialog'() {
    const c = mac('mac stubs').curl()
    c.path.push('/usr/bin')
    const got = c.run('check')
    equal('mac stubs: git and cc are missing until the command line tools are there', got.lines.filter(l => /^missing (git|cc)/.test(l)).map(l => l.split(':')[0]), ['missing git', 'missing cc'])
    check('mac stubs: and the one command for both is named', got.todo[0] === '  you git, cc: xcode-select --install', got.todo)
  },

  'a Mac that is complete'() {
    const c = mac('mac complete').curl().tools(true).complete()
    const got = c.run('check')
    equal('mac complete: nothing is needed', [got.status, got.todo, got.calls], [0, [], []])
    const brew = mac('mac homebrew').curl().tools(true).git().put('cc', '').rustup()
    const folder = brew.folder + '/opt/homebrew/bin'
    brew.path.unshift(folder)
    brew.programs(undefined, folder)
    const found = brew.run('check')
    equal('mac homebrew: programs of the right version from Homebrew are ok, wherever it puts them', [found.status, found.todo, found.lines.filter(l => /^ok wave-/.test(l)).length], [0, [], 2])
  },

  'the login shell of a Mac comes from the user database'() {
    const c = mac('mac bash', { shell: '/bin/bash' }).curl().tools(true).git().put('cc', '')
    check('mac bash: its start file is .bash_profile', c.run('check').todo.at(-1).startsWith(`  here path: add to ${c.home}/.bash_profile: `), c.run('check').todo)
    c.file('.profile', '')
    check('mac bash: without a .bash_profile but with a .profile, that one', c.run('check').todo.at(-1).startsWith(`  here path: add to ${c.home}/.profile: `), c.run('check').todo)
    c.run('install', 'path')
    equal('mac bash: install writes the line into the file that bash reads', [c.file('.profile'), c.file('.bash_profile')], [exported(c) + '\n', null])
  },
}
