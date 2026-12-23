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
  // Also for somebody who has just watched live, when the page still knows today's.
  p.get("setMode('replay')")
  await settle()
  assert.deepEqual([p.get('!!A.machine'), p.get('A.board.run.id'), there()], [true, 'wf_1', false])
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
  // A summing up has its mark and its explanation only once it has happened.
  const marks = () => { const [c] = p.all(p.$('panel'), { cls: 'curve' }); return c.getContext('2d').arcs.filter((color) => color === '#c9a2ff').length }
  assert.deepEqual([marks(), early.includes('Summed up: the agent keeps')], [0, false])
  const [later] = await page(1750)
  assert.deepEqual([marks(), later.includes('Summed up: the agent keeps')], [1, true])
  assert.match((await page(1050))[0], /Nothing is known about this agent’s context/)
  await p.click(p.find(p.$('panel'), { text: 'Steps' }))
  assert.match(p.text('panel'), /Context–/)
})

test('somebody of another project keeps their own name and is no agent of this wave', async () => {
  const p = await serve({ live: true, lang: 'de' })
  const place = (who, mine) => ({ project: mine ? 'notes' : 'paper boat', who, what: 'hull', since: null, mine })
  p.streams[0].say('machine', computer({ holding: [place('build', false), place('desk', false), place('build', true)], waiting: [place(null, false)] }))
  p.get("setFocus({ type: 'part', id: 'computer' })")
  const rows = [...p.all(p.$('panel'), { cls: 'place' })].filter((r) => r.textContent.includes('hull'))
  assert.deepEqual(rows.map((r) => r.textContent.split(' · ')[0]), ['build', 'Leitstand', 'Bauer PA', 'von Hand'])
  assert.deepEqual(rows.map((r) => !!p.find(r, { cls: 'link' })), [false, false, true, false])
})

test('the page says when it saw the limit end a build, and only then', async () => {
  const p = await serve({ live: true })
  p.get("setFocus({ type: 'part', id: 'computer' })")
  p.streams[0].say('snapshot', { run: p.run, agents: p.agents, events: [], locks: [], skipped: 0, notes: [], machine: computer({ killed: 1 }) })
  const other = await serve({ live: true, killed: 1 })
  other.get("setFocus({ type: 'part', id: 'computer' })")
  p.frames(10)
  assert.match(p.text('panel'), /ended one program\. Its code is not the reason\. last at \d\d:\d\d/)
  other.frames(10)
  assert.match(other.text('panel'), /ended one program\. Its code is not the reason\.Builds use/)
})

test('what is not known of the computer is left out, not made up', async () => {
  const p = await serve({ live: true })
  p.get("setFocus({ type: 'part', id: 'computer' })")
  p.streams[0].say('machine', computer({ total: null, limit: null }))
  p.frames(10)
  assert.match(p.text('panel'), /Builds use17 GBFree20 GBPlaces/)
})

// A canvas that writes down each rectangle as [colour, x, y, width, height].
function rectangles() {
  const out = []
  const own = { measureText: (t) => ({ width: String(t).length * 5 }), fillRect: (...r) => out.push([own.fillStyle, ...r]) }
  const ctx = new Proxy(own, { get: (o, k) => (k in o ? o[k] : () => ({ addColorStop() {} })), set: (o, k, v) => { o[k] = v; return true } })
  return { ctx, out }
}

test('the computer’s part shows the memory by project and a light for each place', () => {
  const WB = load()
  WB.lang = 'en'
  const colors = ['notes', 'paper boat'].map(WB.projectColor), part = { x: 0, y: 0, w: 348, h: 130, word: 'part.computer' }
  const drawn = (m) => { const { ctx, out } = rectangles(); WB.drawComputer(ctx, part, computer(m), 0); return out }
  // 320 wide for 32 GB: ten for each. What no project is known for has a colour of its own.
  const all = drawn({ used: 20 * 2 ** 30 })
  const bar = all.filter((r) => r[4] === 20)
  assert.deepEqual(bar.map(([color, x, , w]) => [color, Math.round(x), Math.round(w)]), [[colors[0], 14, 110], [colors[1], 124, 60], ['#4b5a54', 184, 30]])
  const lights = all.filter((r) => r[4] !== 20).map((r) => r[0])
  assert.deepEqual(lights, [...colors, ...Array(18).fill('#0e211a')])
})

test('memory that is nearly full stands out', () => {
  const WB = load()
  WB.lang = 'en'
  const edge = (m) => { let seen; WB.chip = (ctx, x, y, w, h, o) => { seen = o.edge }; WB.drawComputer(rectangles().ctx, { x: 0, y: 0, w: 348, h: 130, word: 'part.computer' }, computer({ waiting: [], ...m }), 0); return seen }
  assert.deepEqual([edge({}), edge({ used: 31 * 2 ** 30 })], ['#2f4a40', '#ffb347'])
})

test('the bar of the context is drawn in the agent’s slot', () => {
  const WB = load()
  WB.lang = 'en'
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const board = new WB.Board(agents, run, project(), false)
  const bars = (t) => {
    board.t = t
    const { ctx, out } = rectangles()
    WB.drawRack(ctx, board.L.parts.get('rack:PA'), board, 0, false)
    return out.filter((r) => r[0] === '#143026').length
  }
  assert.deepEqual([bars(500), bars(5000)], [0, agents.length])
})

test('live, the context follows what the server tells', async () => {
  const p = await serve({ live: true, over: { agent: { state: 'running' } } })
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  await p.click(p.find(p.$('panel'), { text: 'Context' }))
  assert.match(p.text('panel'), /312,000 of about 369,000 tokens, summed up 1×/)
  const say = (over) => p.streams[0].say('agents', p.agents.map((a) => (a.id === 'a0' ? { ...a, ...over } : a)))
  say({ context: 41000, context_at: [[1100, 100000], [2500, 41000]], compacted: [1600, 2400] })
  p.frames(10)
  assert.match(p.text('panel'), /41,000 of about 369,000 tokens, summed up 2×/)
  assert.equal([...p.all(p.$('panel'), { cls: 'curve' })][0].dataset.points, '1100,100000 2500,41000')
})
