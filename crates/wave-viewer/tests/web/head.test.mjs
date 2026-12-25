// The head of the page stays on one line from 1280 pixels up.
import assert from 'node:assert/strict'
import test from 'node:test'
import { open } from './browser.mjs'
import { fixture, project, read, wave } from './common.mjs'

const css = read('style.css').replace(/\/\*.*?\*\//gs, '')
// How wide a name may be: at first, and after each step. The later rule wins.
const first = +css.match(/#top \{ --name: (\d+)px/)[1]
const caps = [...css.matchAll(/#top\.([\w-]+) \{ --name: (\d+)px/g)].map(([, name, px]) => [name, +px])
// What each step takes away: [step, element, the class that keeps it].
const gone = [...css.matchAll(/#top\.([\w-]+) #([\w-]+)(?::not\(\.([\w-]+)\))?(?=[^{}]*\{ display: none)/g)].map((m) => m.slice(1))
const NAMES = css.match(/([^{}]*)\{ max-width: var\(--name\); overflow: hidden; text-overflow: ellipsis/)[1].match(/[\w-]+/g)
// Those whose own rule caps them; a list needs no dots.
const CAPPED = [...NAMES, ...[...css.matchAll(/#([\w-]+) \{ max-width: var\(--name\); \}/g)].map((m) => m[1])]
const WIDTHS = [1280, 1440, 1600, 1920]

// Gives the head the width that its texts have in the page's font, in a window of `width`. For the demo the sum
// is 28 to 45 pixels more than Chromium needs for the same head.
function layOut(p, width) {
  const top = p.$('top'), has = (id, name) => p.$(id).classList.contains(name)
  const cap = () => caps.reduce((px, [name, to]) => (has('top', name) ? to : px), first)
  const text = (id, px) => {
    const full = p.$(id).textContent.length * px * 0.57
    return CAPPED.includes(id) ? Math.min(cap(), full) : full
  }
  const isGone = (id) => has(id, 'hidden') || gone.some(([step, at, keep]) => at === id && has('top', step) && !(keep && has(id, keep)))
  const button = (id) => (isGone(id) ? 0 : text(id, 13) + 28)
  const pick = () => {
    if (isGone('run-pick')) return 0
    const full = Math.max(0, ...p.$('run-pick').children.map((o) => o.textContent.length * 8 + 40))
    return 6 + (CAPPED.includes('run-pick') ? Math.min(cap(), full) : full)
  }
  const stat = (id, box) => (box && isGone(box) ? 0 : Math.max(64, text(id, 13)) + 16)
  const wide = width > 1500 ? 19 : 14
  p.get('window').innerWidth = width
  top.clientWidth = width
  Object.defineProperty(top, 'scrollWidth', {
    configurable: true,
    get: () => Math.max(width, 28 + 3 * 18 + 67
      + 18 + 8 + (isGone('words') ? 0 : 'Wave Factory Viewer'.length * wide * 0.63 + 8) + text('project', 12)
      + button('mode-live') + button('mode-replay') + pick() + button('mode-settings') + button('demo-mark')
      + stat('st-name') + stat('st-phase') + stat('st-time') + stat('st-agents') + stat('st-tokens', 'in-tokens') + stat('st-conn', 'in-link')),
  })
  p.frames(1, 500)
  return { fits: top.scrollWidth <= width, steps: top.className.split(' ').filter(Boolean), isGone }
}

const demo = fixture('demo.json')
const demoServer = (url) => ({ '/api/info': { ...project(), project: 'inkwell', demo: true }, '/api/runs': [demo.run] }[url] || (url.startsWith('/api/replay') ? demo : undefined))
const LONG = { project: 'the-little-program-that-turns-notes-into-pages', wave: '012-everything-that-was-left-over-from-the-spring' }
// A long wave in the replay, with every phase at work at once.
const longServer = (live) => (url) => {
  const { run, agents } = wave({ size: 'full', lanes: 3, live })
  Object.assign(run, { wave: LONG.wave, tokens: 123456789 })
  for (const a of agents) Object.assign(a, { start: 1000, end: 900000, state: 'running' })
  if (url.startsWith('/api/replay')) return { run: { ...run, end: 900000 }, agents, events: [], from: 1000, to: 900000, skipped: 0, notes: [] }
  return { '/api/info': { ...project(), project: LONG.project }, '/api/runs': [run] }[url]
}

test('the style and the page agree from where on the head is one line', async () => {
  const p = await open(demoServer)
  const [, from, rules] = css.match(/@media \(min-width: (\d+)px\) \{((?:[^{}]*\{[^{}]*\})*)/)
  assert.equal(+from, p.get('ONE_LINE'))
  // As precise as the rule for narrower windows, or that one would win.
  assert.match(rules, /header#top, #top \.stats \{ flex-wrap: nowrap; \}/)
  // Nothing in it shrinks or breaks, so that the page can measure whether it fits.
  assert.match(rules, /#top > \*, #top > \* > \* \{ flex: none; white-space: nowrap; \}/)
  // Every step of the page does something in the style.
  const known = new Set([...caps.map(([name]) => name), ...gone.map(([name]) => name)])
  assert.deepEqual([...p.get('GIVES_UP')].filter((s) => !known.has(s)), [])
  assert.deepEqual([...NAMES].sort(), ['project', 'st-name', 'st-phase'])
})

test('the demo needs no more than the room there is', async () => {
  for (const lang of ['en', 'de']) {
    const p = await open(demoServer, { stored: lang })
    p.get('setPlaying(false);seek(A.replay.data.run.start + 52 * 60000)')
    for (const width of WIDTHS) {
      const { fits, steps } = layOut(p, width)
      assert.ok(fits, `${lang} ${width}`)
      assert.deepEqual(steps, [], `${lang} ${width} gives something up`)
    }
    assert.equal(p.$('project').attrs.title, 'inkwell')
  }
})

test('long names are cut, their whole text is the title, and the rest goes in one order', async () => {
  for (const lang of ['en', 'de']) {
    const p = await open(longServer(), { hash: '#replay=wf_1', stored: lang })
    p.get('setPlaying(false);seek(500000)')
    let before = Infinity
    for (const width of WIDTHS) {
      const { fits, steps, isGone } = layOut(p, width)
      assert.ok(fits, `${lang} ${width}: ${steps}`)
      assert.deepEqual(steps, [...p.get('GIVES_UP')].slice(0, steps.length), `${lang} ${width}`)
      assert.ok(steps.length > 0 && steps.length <= before, `${lang} ${width}: a wider window gives up no more`)
      before = steps.length
      for (const id of ['mode-live', 'mode-replay', 'run-pick', 'mode-settings']) assert.equal(isGone(id), false, `${id} stays`)
    }
    assert.equal(p.$('project').attrs.title, LONG.project)
    assert.equal(p.$('st-name').attrs.title, LONG.wave)
    assert.ok(p.$('st-phase').attrs.title.includes(p.get("WV.t('phase.integrate')")))
    assert.ok(p.$('run-pick').attrs.title.startsWith(LONG.wave))
  }
})

test('another wave or another language begins the steps anew', async () => {
  // Everything was given up: that stays as long as the wave and the words are the same.
  const anew = (p, change) => {
    layOut(p, 1920)
    p.get("$('top').classList.add(...GIVES_UP); fitted.steps = GIVES_UP.length")
    assert.equal(layOut(p, 1920).steps.length, p.get('GIVES_UP.length'))
    change()
    return layOut(p, 1920).steps
  }
  const p = await open(longServer(), { hash: '#replay=wf_1' })
  p.get('setPlaying(false);seek(500000)')
  assert.deepEqual(anew(p, () => p.get("A.board.run.wave = '001'")), [])
  // Without a wave no name tells the language.
  const idle = await open((url) => (url === '/api/info' ? project() : undefined))
  assert.deepEqual(anew(idle, () => idle.$('lang-de').onclick()), [])
})

test('a lost connection stays in the head, and what grows never makes it jump back', async () => {
  const p = await open(longServer(true), { stored: 'de' })
  const { run, agents } = longServer(true)('/api/replay')
  p.streams[0].onopen()
  p.streams[0].say('snapshot', { run: { ...run, live: true, start: Date.now() - 5e6 }, agents, events: [], locks: [], skipped: 0, notes: [], machine: null })
  assert.ok(layOut(p, 1280).isGone('in-link'))
  const steps = p.$('top').className
  p.get('A.board.run.tokens = 1')
  p.frames(1, 500)
  assert.equal(p.$('top').className, steps)
  p.streams[0].onerror()
  const lost = layOut(p, 1280)
  assert.equal(lost.isGone('in-link'), false)
  assert.ok(lost.fits, lost.steps.join())
  // A wider window begins anew.
  assert.ok(layOut(p, 1920).steps.length < lost.steps.length)
})
