// The computer beside the locks, and the bar of an agent's context.
import assert from 'node:assert/strict'
import test from 'node:test'
import { computer, load, project, wave } from './common.mjs'
import { settle } from './browser.mjs'
import { serve } from './served.mjs'

test('the panel names who builds and who waits, also in other projects', async () => {
  const p = await serve({ live: true })
  p.get("setFocus({ type: 'part', id: 'computer' })")
  const text = p.text('panel')
  for (const w of ['17 GB of 32 GB', '20 GB of 46 GB', '2 of 20 taken', 'Builder PA · notes', 'fix QA · paper boat', 'hull', 'by hand · paper boat', 'sails']) assert.ok(text.includes(w), w + ' in ' + text)
  assert.ok(!text.includes('memory limit ended'))
  p.streams[0].say('machine', computer({ killed: 2, waiting: [], holding: [] }))
  p.frames(10)
  assert.match(p.text('panel'), /The memory limit ended 2 programs\. Their code is not the reason\./)
  assert.match(p.text('panel'), /nobody builds.*nobody waits/)
  p.streams[0].say('machine', computer({ used: null, limit: null, available: null, slots: null }))
  p.frames(10)
  assert.ok(!/undefined|NaN|null/.test(p.text('panel')))
})

test('the part is there only while the computer can be read', async () => {
  const p = await serve({ live: true })
  const there = () => p.get("A.board.L.parts.has('computer')")
  assert.equal(there(), true)
  p.get("setFocus({ type: 'part', id: 'computer' })")
  p.streams[0].say('machine', null)
  p.frames(10)
  assert.deepEqual([there(), p.get('A.focus.type')], [false, 'board'])
  p.streams[0].say('machine', computer())
  assert.equal(there(), true)
  // A replay shows the past, of which nobody knows it; the demo's computer is invented like the rest of it.
  assert.equal((await serve()).get("A.board.L.parts.has('computer')"), false)
  const demo = await serve({ demo: true })
  demo.streams[0].say('snapshot', { machine: computer() })
  await settle()
  assert.deepEqual([demo.get("A.board.L.parts.has('computer')"), demo.get('A.mode')], [true, 'replay'])
})

test('the context follows the time in a replay, down again after a summing up', () => {
  const WB = load()
  WB.lang = 'en'
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const board = new WB.Board(agents, run, project(), false)
  const [a] = agents
  const at = (t) => { board.t = t; const c = WB.contextOf(a, board, false); return c && [c.tokens, c.times] }
  assert.deepEqual([at(1050), at(1200), at(1550), at(1750), at(5000)], [null, [100000, 0], [360000, 0], [80000, 1], [312000, 1]])
  board.t = 1200
  assert.equal(WB.contextText(WB.contextOf(a, board, false), 369000), '100,000 of about 369,000 tokens')
  board.t = 5000
  assert.equal(WB.contextText(WB.contextOf(a, board, false), null), '312,000 tokens, summed up 1×')
  assert.equal(WB.contextOf({ ...a, context: null, context_at: [] }, board, false), null)
  assert.equal(WB.contextOf({ start: 1, end: 2 }, board, true), null, 'a server that does not tell of it')
})

test('the bar in the slot is as long as the context is full, and none without a limit', () => {
  const WB = load()
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const bar = (full, t, h = 60) => {
    const board = new WB.Board(agents, { ...run, context_full: full }, project(), false)
    board.t = t
    const out = []
    const ctx = { set fillStyle(c) { this.color = c }, fillRect(x, y, w) { out.push([this.color, Math.round(w)]) } }
    WB.drawContext(ctx, { x: 0, y: 0, w: 210, h }, agents[0], board, false)
    return out.map(([color, w]) => [color, w])
  }
  assert.deepEqual(bar(400000, 1200), [['#143026', 200], ['#3f8f74', 50]])
  assert.deepEqual(bar(400000, 1550)[1], ['#ffb347', 180], 'nearly full has another colour')
  assert.deepEqual(bar(300000, 1550)[1], ['#ffb347', 200], 'never longer than its slot')
  assert.deepEqual([bar(null, 1550), bar(400000, 1050), bar(400000, 1550, 12)], [[], [], []])
})

test('the context’s page draws the curve up to the moment shown', async () => {
  const p = await serve()
  const page = async (t) => {
    p.get('seek')(t)
    p.get("setFocus({ type: 'agent', id: 'a0' })")
    await p.click(p.find(p.$('panel'), { text: 'Context' }))
    const [curve] = p.all(p.$('panel'), { cls: 'curve' })
    return [p.text('panel'), curve && curve.dataset.points.split(' ').length]
  }
  const [end, all] = await page(5000)
  assert.match(end, /312,000tokens in the context85 %filled1×summed up/)
  assert.equal(all, 4)
  const [early, two] = await page(1550)
  assert.match(early, /98 %filled0×summed up/)
  assert.match(early, /nearly full/)
  assert.equal(two, 2)
  assert.match((await page(1050))[0], /Nothing is known about this agent’s context/)
  await p.click(p.find(p.$('panel'), { text: 'Steps' }))
  assert.match(p.text('panel'), /Context–/)
})
