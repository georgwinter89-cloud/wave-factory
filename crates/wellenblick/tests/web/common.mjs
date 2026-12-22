// Loads the page's scripts without a browser, as the page does: one after the other into one global scope.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

export const WEB = fileURLToPath(new URL('../../web', import.meta.url))
export const read = (name) => readFileSync(join(WEB, name), 'utf8')
export const scripts = readdirSync(WEB).filter((f) => f.endsWith('.js'))

// The scripts that need no page.
const PARTS = [
  'util.js', 'lang/en.js', 'lang/de.js', 'words.js', 'layout.js', 'racks.js', 'stations.js', 'routes.js', 'skeleton.js',
  'draw.js', 'parts.js', 'slots.js', 'machines.js', 'balls.js', 'state.js', 'ticker.js',
]

export function load() {
  const context = vm.createContext({ performance, console })
  vm.runInContext(PARTS.map(read).join('\n') + '\n;globalThis.WB = WB', context)
  context.WB.view = { scale: 1, focus: null }
  context.WB.viewRect = null
  return context.WB
}

// What the Rust test wrote for this run: `keys.json` and `demo.json`.
export const fixture = (name) => JSON.parse(readFileSync(join(process.env.WELLENBLICK_FIXTURES, name), 'utf8'))

const LENSES = ['correctness', 'safety', 'tests', 'upkeep']
const NAMES = ['PA', 'HT', 'CL', 'DB', 'UI', 'NET', 'LOG', 'CFG', 'AU', 'DOC', 'B2', 'C3']

// An invented wave: `lanes` lanes, every agent its size can start, the project's own lenses.
export function wave({ size, lanes, own = [], live = false, started = true, after = {} }) {
  const lenses = size === 'full' ? [...LENSES, ...own] : ['all']
  const ids = NAMES.slice(0, lanes)
  const agents = []
  const add = (lane, role, phase, lens = '', post = false) => agents.push({
    id: 'a' + agents.length, label: role, role, lens, lane, post, retry: false, phase, model: 'opus',
    start: 1000 + agents.length, end: 2000 + agents.length, state: 'done', outcome: { key: 'out.done', args: {} }, tools: 3,
  })
  for (const id of started ? ids : []) {
    if (size === 'full') add(id, 'scout', 'scout')
    add(id, 'build', 'build')
    for (const l of lenses) add(id, 'check', 'check', l)
    add(id, 'fix', 'fix')
    if (size === 'full') for (const l of lenses) add(id, 'second', 'fix', l)
  }
  if (started && size !== 'small') {
    add('IN', 'scope', 'integrate')
    if (size === 'full') add('IN', 'scout', 'integrate')
    add('IN', 'integrate', 'integrate')
    if (size === 'full') {
      for (const l of LENSES) add('IN', 'check', 'integrate', l)
      add('IN', 'fix', 'integrate')
      for (const l of LENSES) add('IN', 'second', 'integrate', l)
    }
    add('IN', 'branch', 'post')
    const looks = size === 'full' ? ['wiring', 'integration'] : ['post']
    for (const l of looks) add('IN', 'check', 'post', l, true)
    add('IN', 'fix', 'post', '', true)
    if (size === 'full') for (const l of looks) add('IN', 'second', 'post', l, true)
  }
  const run = {
    id: 'wf_1', wave: '001-lists', goal: 'g', size, status: 'completed', start: 1000, end: 5000,
    phases: ['scout', 'build', 'check', 'fix', 'integrate', 'post'], lenses, integrator: size === 'small' ? '' : 'IN',
    lanes: ids.map((id) => ({ id, title: 'Work of ' + id, after: after[id] || '' })), tokens: 1, live,
  }
  return { run, agents }
}

export const project = (devices = 1, full = true) => ({
  demo: false, lang: '', project: 'notes', gate_b: full, release: full, notes: [],
  devices: Array.from({ length: devices }, (_, i) => ({ name: 'device' + i, note: 'on the shelf' })),
})
