// Draws every part onto a canvas that only writes down what it is told.
import assert from 'node:assert/strict'
import test from 'node:test'
import { computer, fixture, load, project, wave } from './common.mjs'

const WB = load()

// About as wide as the page's font draws it.
const width = (text, font) => String(text).length * parseFloat(font.match(/([\d.]+)px/)[1]) * 0.56

function canvas() {
  const texts = []
  const gradient = { addColorStop() {} }
  const own = {
    font: '10px x', textAlign: 'left',
    measureText: (t) => ({ width: width(t, own.font) }),
    fillText: (t, x, y) => texts.push({ t, x, y, w: width(t, own.font), align: own.textAlign }),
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
  return { ctx, texts }
}

function drawAll(b, live, machine = computer()) {
  const now = performance.now()
  const seen = {}
  const draw = {
    bank: (c, p) => WB.drawBank(c, p, b.banks[p.key], now), machine: (c, p) => WB.drawMachine(c, p, b, now, 0.016),
    rack: (c, p) => WB.drawRack(c, p, b, now, live), station: (c, p) => WB.drawStation(c, p, b, now),
    person: (c, p) => WB.drawOwner(c, p, b, now), desk: (c, p) => WB.drawDesk(c, p, b, now),
    script: (c, p) => WB.drawScript(c, p, b, now), locks: (c, p) => WB.drawLocks(c, p, b), chip: (c, p) => WB.drawChip(c, p, 1, '#ffffff'),
    computer: (c, p) => WB.drawComputer(c, p, machine, now),
  }
  b.count(live)
  for (const p of b.L.parts.values()) {
    if (p.type === 'slot') continue
    const { ctx, texts } = canvas()
    draw[p.type](ctx, p)
    for (const { t, x, y, w, align } of texts) {
      assert.ok(Number.isFinite(x) && Number.isFinite(y), `${p.id} draws "${t}" nowhere`)
      assert.doesNotMatch(t, /undefined|NaN|\{|^[a-z]+\.[a-z_]+/, `${p.id} draws "${t}"`)
      // A machine draws in its own coordinates.
      const box = p.type === 'machine' ? { x: 0, w: p.w / p.k } : p
      const left = align === 'center' ? x - w / 2 : align === 'right' ? x - w : x
      assert.ok(left >= box.x - 1 && left + w <= box.x + box.w + 1, `${p.id}: "${t}" sticks out`)
    }
    seen[p.id] = texts.map((x) => x.t)
  }
  return seen
}

test('every part of every board is drawn, in both languages, and its words stay inside', () => {
  for (const lang of Object.keys(WB.words)) {
    WB.lang = lang
    for (const options of [
      { size: 'small', lanes: 1 }, { size: 'lean', lanes: 2, after: { HT: 'PA' } }, { size: 'full', lanes: 3, own: ['privacy'] },
      { size: 'full', lanes: 10 }, { size: 'full', lanes: 4, live: true, started: false },
    ]) {
      const { run, agents } = wave(options)
      const b = new WB.Board(agents, run, project(3), true)
      b.t = 1500
      drawAll(b, run.live)
    }
    drawAll(new WB.Board([], null, project(0, false)), true)
  }
})

test('the demo is drawn at every moment', () => {
  const demo = fixture('demo.json')
  const b = new WB.Board(demo.agents, demo.run, { ...project(0), devices: [{ name: 'pi', note: '' }] })
  demo.events.forEach((e, i) => {
    b.apply(e, true)
    if (i % 25 === 0) drawAll(b, false)
  })
})

test('a lock nobody can read does not look free', () => {
  WB.lang = 'en'
  const { run, agents } = wave({ size: 'small', lanes: 1, live: true })
  const b = new WB.Board(agents, run, project())
  b.heldLocks = [{ id: 'gate', state: 'unknown', who: '' }, { id: 'dev-device0', state: 'held', who: 'build PA' }]
  const seen = drawAll(b, true).locks
  assert.ok(seen.includes('unknown') && seen.includes('held: build PA') && !seen.includes('free'), seen.join())
})

test('a waiting lane says what it waits for', () => {
  WB.lang = 'en'
  const { run } = wave({ size: 'small', lanes: 2, live: true, started: false, after: { HT: 'PA' } })
  const b = new WB.Board([], { ...run, lenses: [] }, project())
  const seen = drawAll(b, true)
  assert.ok(seen['rack:HT'].includes('starts after PA'))
})
