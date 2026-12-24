// Loads the page's scripts without a browser, as the page does: one after the other into one global scope.
import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'

export const WEB = fileURLToPath(new URL('../../web', import.meta.url))
export const read = (name) => readFileSync(join(WEB, name), 'utf8')
export const scripts = readdirSync(WEB).filter((f) => f.endsWith('.js'))

// The scripts that need no page.
const PARTS = [
  'util.js', 'lang/en.js', 'lang/en-notes.js', 'lang/de.js', 'lang/de-notes.js', 'words.js', 'layout.js', 'racks.js', 'stations.js', 'routes.js', 'skeleton.js',
  'draw.js', 'people.js', 'context.js', 'computer.js', 'parts.js', 'slots.js', 'machines.js', 'balls.js', 'state.js', 'ticker.js',
  'diff.js',
]

export function load() {
  const context = vm.createContext({ performance, console })
  vm.runInContext(PARTS.map(read).join('\n') + '\n;globalThis.WB = WB', context)
  context.WB.view = { scale: 1, focus: null }
  context.WB.viewRect = null
  return context.WB
}

// About as wide as the page's font draws it.
const width = (text, font) => String(text).length * parseFloat(font.match(/([\d.]+)px/)[1]) * 0.56

// A canvas that writes down its texts, and each rectangle as [colour, x, y, width, height].
export function canvas() {
  const texts = [], rects = []
  const gradient = { addColorStop() {} }
  const own = {
    font: '10px x', textAlign: 'left',
    measureText: (t) => ({ width: width(t, own.font) }),
    fillText: (t, x, y) => texts.push({ t, x, y, w: width(t, own.font), align: own.textAlign }),
    fillRect: (...r) => rects.push([own.fillStyle, ...r]),
    createLinearGradient: () => gradient, createRadialGradient: () => gradient,
  }
  const ctx = new Proxy(own, {
    get: (o, k) => (k in o ? o[k] : () => {}),
    set(o, k, v) {
      assert.ok(v !== undefined && !Number.isNaN(v), `${String(k)} is set to ${v}`)
      o[k] = v
      return true
    },
  })
  return { ctx, texts, rects }
}

// What the Rust test wrote for this run: `keys.json`, `demo.json`, and the server's answers about the demo's notes: `notes.json`,
// and `saved.json` after a click.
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
    context: 312000, context_at: [[1100 + agents.length, 100000], [1500, 360000], [1700, 80000], [1900, 312000]], compacted: [1600],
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
    lanes: ids.map((id) => ({ id, title: 'Work of ' + id, after: after[id] || '' })), tokens: 1, live, context_full: 369000,
  }
  return { run, agents }
}

export const project = (devices = 1, full = true) => ({
  demo: false, lang: '', project: 'notes', gate_b: full, release: full, notes: [],
  devices: Array.from({ length: devices }, (_, i) => ({ name: 'device' + i, note: 'on the shelf' })),
})

// The demo's project. The fixture holds the wave alone, so the programs of its config are those that it runs and nobody noticed.
export function demoProject(demo) {
  const noticed = (demo.noticed || []).map((n) => n.name.toLowerCase())
  const ran = new Set(demo.events.filter((e) => e.target.startsWith('m:app-')).map((e) => e.target.slice(6)))
  const programs = [...ran].filter((name) => !noticed.includes(name.toLowerCase())).map((name) => ({ name, note: '' }))
  return { ...project(0), devices: [{ name: 'pi', note: '' }], programs }
}

// `n` programs of a config.
export const programs = (n) => Array.from({ length: n }, (_, i) => ({ name: 'Program ' + i, note: 'draws pictures' }))

// The computer as the server tells of it: this project builds, another one builds and waits.
const GB = 2 ** 30
export const computer = (over = {}) => ({
  limit: 32 * GB, used: 17 * GB, used_by: [{ project: 'notes', bytes: 11 * GB }, { project: 'paper boat', bytes: 6 * GB }],
  killed: 0, total: 46 * GB, available: 20 * GB, slots: 20,
  holding: [
    { project: 'notes', who: 'build', what: 'notes_core', since: 1000, mine: true },
    { project: 'paper boat', who: 'fix QA', what: 'hull', since: 2000, mine: false },
  ],
  waiting: [{ project: 'paper boat', who: '', what: 'sails', since: 3000, mine: false }],
  ...over,
})
