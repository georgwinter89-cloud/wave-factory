// The cards of the programs that agents use beside cargo and git: those the project's config names, and those noticed in
// this wave.
import assert from 'node:assert/strict'
import test from 'node:test'
import { settings } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { canvas, computer, load, programs, project, wave } from './common.mjs'
import { serve } from './served.mjs'

const call = (name, i, over) => ({
  t: 1100 + i, who: 'a0', kind: 'app', dir: 'out', target: 'm:app-' + name, say: { key: 'act.shell', args: {} }, detail: name + ' --version', size: 5, call: name + i, ...over,
})
const calls = (name, n, over) => Array.from({ length: n }, (_, i) => call(name, i, over))
const noticed = (...names) => names.map((name) => ({ name, calls: 3 }))
const config = (list, over) => ({ ...project(), lang: 'en', programs: list, ...over })
const cards = (p) => p.get("[...A.board.L.parts.values()].filter((x) => x.type === 'machine').map((x) => x.id)")
const names = (p) => p.get("[...A.board.L.parts.values()].filter((x) => x.program).map((x) => x.name + (x.fresh ? ' new' : ''))")

// The live page with these programs in the config, these noticed and these events.
async function live({ list = [], seen = [], events = [], info, ...options } = {}) {
  const page = { info: config(list, info) }
  const p = await serve({ live: true, ...options, say: { '/api/info': () => page.info } })
  const s = p.streams[0]
  const snapshot = { run: p.run, agents: p.agents, events, locks: [], skipped: 0, notes: [], machine: computer() }
  s.say('snapshot', { ...snapshot, ...(seen ? { noticed: seen } : {}) })
  await settle()
  return Object.assign(p, { s, page, focus: (id) => { p.get(`setFocus({ type: 'part', id: '${id}' })`); return p.text('panel') } })
}

test('the programs stand between the devices and the web: the config’s first, then those noticed in this wave', async () => {
  const p = await live({ list: [{ name: 'Blender', note: 'draws pictures' }, { name: 'sqlite3', note: '' }], seen: noticed('ffmpeg') })
  assert.deepEqual([...cards(p)], ['m:compiler', 'm:tests', 'm:precheck', 'm:dev-device0', 'm:app-blender', 'm:app-sqlite3', 'm:app-ffmpeg', 'm:web', 'm:files', 'm:git'])
  assert.deepEqual([...names(p)], ['Blender', 'sqlite3', 'ffmpeg new'])
})

test('a program’s panel tells its note, who used it, how often it ran and failed, and the last calls', async () => {
  const events = [
    ...calls('Blender', 3), call('Blender', 9, { who: 'desk' }),
    call('Blender', 0, { t: 1200, dir: 'back', ok: false, detail: 'no such scene' }), call('Blender', 1, { t: 1201, dir: 'back', ok: true, detail: '' }),
  ]
  const p = await live({ list: [{ name: 'Blender', note: 'draws pictures' }], events })
  const said = p.focus('m:app-blender')
  assert.match(said, /^Blenderdraws pictures/)
  assert.match(said, /Used byBuilder PA, DeskRuns4Failed1/)
  assert.match(said, /no such scene/)
  assert.doesNotMatch(said, /Noticed/)
  assert.equal(p.get("A.board.agents.get('a0').bad"), 1, 'a failed call counts for its agent')
})

test('a noticed one says so in its card and in its panel, in both languages', async () => {
  const p = await live({ seen: noticed('ffmpeg'), events: calls('ffmpeg', 3) })
  assert.match(p.focus('m:app-ffmpeg'), /Noticed in this wave\. The desk enters it/)
  p.$('lang-de').onclick()
  assert.match(p.text('panel'), /In dieser Welle aufgefallen\. Der Leitstand trägt es/)
})

test('the card has a drawing and a colour of its own, its counts and the mark, and no padlock', () => {
  const WV = load(), { run, agents } = wave({ size: 'small', lanes: 1 })
  const info = WV.withPrograms({ ...project(1), programs: [{ name: 'Blender', note: 'draws pictures' }] }, noticed('ffmpeg'), [])
  const b = new WV.Board(agents, run, info)
  for (const e of [...calls('ffmpeg', 3), call('ffmpeg', 0, { t: 1200, dir: 'back', ok: false })]) b.apply(e)
  const draw = (id) => { const c = canvas(); WV.drawMachine(c.ctx, b.L.parts.get(id), b, 0, 0.016); return c.texts.map((x) => x.t) }
  b.locks = () => { throw new Error('a program has no lock') }
  assert.deepEqual(draw('m:app-ffmpeg').slice(0, 3), ['ran 3× · failed 1', 'ffmpeg', 'new'])
  assert.ok(!draw('m:app-blender').includes('new') && draw('m:app-blender').includes('draws pictures'))
  assert.notEqual(WV.MACH.program, WV.MACH.device)
  // Every colour that the card takes from the kinds of work, on the card of one program as on the shared one.
  const colours = (board, id) => {
    const asked = [], of = WV.kindColor
    WV.kindColor = (kind) => { asked.push(of(kind)); return of(kind) }
    WV.drawMachine(canvas().ctx, board.L.parts.get(id), board, 0, 0.016)
    WV.kindColor = of
    return [...new Set(asked)]
  }
  const many = new WV.Board(agents, run, WV.withPrograms({ ...project(1), programs: programs(20) }, [], []))
  for (const [board, id] of [[b, 'm:app-blender'], [b, 'm:app-ffmpeg'], [many, 'm:apps']]) assert.deepEqual(colours(board, id), [WV.KINDS.app], id)
  b.locks = () => []
  assert.deepEqual(colours(b, 'm:dev-device0'), [WV.KINDS.device])
  assert.equal(new Set(Object.values(WV.KINDS)).size, Object.keys(WV.KINDS).length, 'every kind has its own colour')
  assert.ok(WV.KINDS.app && WV.words.en['kind.app'] && WV.words.de['kind.app'])
})

test('a card that appears while the page is open keeps the counts, the view and what is in focus', async () => {
  const p = await live({ events: [...calls('ffmpeg', 2), ...calls('Blender', 1, { target: 'm:tests', kind: 'test' })] })
  assert.ok(!cards(p).includes('m:app-ffmpeg'))
  p.get('A.tab = "history"; setFocus({ type: "agent", id: "a0" }); zoomTo({ scale: 3, ox: 500, oy: 400 }, true)')
  p.s.say('events', [call('ffmpeg', 7, { t: Date.now() }), call('cargo', 8, { t: Date.now(), target: 'm:compiler', kind: 'build' })])
  assert.equal(p.get('A.balls.list.length'), 1)
  p.s.say('noticed', noticed('ffmpeg'))
  assert.deepEqual([...names(p)], ['ffmpeg new'])
  assert.deepEqual([p.get("A.board.machines['app-ffmpeg'].uses"), p.get('A.board.machines.tests.uses')], [3, 1], 'the calls from before the card count')
  assert.deepEqual([p.get('A.focus.id'), p.get('WV.view.focus'), p.get('WV.view.to.scale'), p.get('WV.view.to.ox')], ['a0', 'slot:PA:build', 3, 500])
  // The same on the whole board, moved by hand.
  p.get('setFocus({ type: "board" }); zoomTo({ scale: 2, ox: 100, oy: 50 }, true)')
  p.s.say('noticed', noticed('ffmpeg', 'jq'))
  assert.deepEqual([...names(p)], ['ffmpeg new', 'jq new'])
  assert.deepEqual([p.get('WV.view.to.scale'), p.get('WV.view.to.ox')], [2, 100])
  assert.equal(p.get('A.balls.list.length'), 0, 'no ball runs on a trace of the old board')
})

test('only a new list of cards lays the board out anew, not another count', async () => {
  const p = await live({ seen: noticed('ffmpeg') })
  p.get('A.was = A.board')
  p.s.say('noticed', [{ name: 'ffmpeg', calls: 12 }])
  assert.ok(p.get('A.was === A.board'))
  p.s.say('noticed', noticed('ffmpeg', 'jq'))
  assert.ok(!p.get('A.was === A.board'))
})

test('when the config gets the program, the mark goes and nothing moves, whichever message comes first', async () => {
  const entered = config([{ name: 'jq', note: 'reads JSON' }, { name: 'FFmpeg', note: 'cuts films' }])
  for (const order of [['info', 'noticed'], ['noticed', 'info']]) {
    const p = await live({ list: [{ name: 'jq', note: 'reads JSON' }], seen: noticed('rg', 'ffmpeg'), events: calls('ffmpeg', 3) })
    p.focus('m:app-ffmpeg')
    const before = [...cards(p)]
    p.get('A.was = A.board')
    for (const name of order) {
      p.s.say(name, name === 'info' ? entered : noticed('rg'))
      assert.deepEqual([...cards(p)], before, `${order}: after ${name}`)
    }
    assert.ok(p.get('A.was === A.board'), 'the board is the same one')
    assert.deepEqual([...names(p)], ['jq', 'rg new', 'FFmpeg'])
    p.frames(1, 500)
    assert.match(p.text('panel'), /^FFmpegcuts films/)
    assert.doesNotMatch(p.text('panel'), /Noticed/)
    // Calls by the config's name find the same card.
    p.s.say('events', [call('FFmpeg', 5, { t: Date.now() })])
    assert.equal(p.get("A.board.machines['app-ffmpeg'].uses"), 4)
  }
})

test('a program that was taken out of the config goes, and a changed config changes the rest of the board', async () => {
  const p = await live({ list: programs(2), info: { gate_b: false } })
  assert.ok(!p.get("A.board.L.parts.has('g:B')"))
  p.s.say('info', config(programs(1), { project: 'other', gate_b: true, devices: [{ name: 'pi', note: 'blue' }] }))
  assert.deepEqual([...names(p)], ['Program 0'])
  assert.ok(p.get("A.board.L.parts.has('g:B') && A.board.L.parts.has('m:dev-pi')"))
  assert.equal(p.$('project').textContent, 'other')
})

test('a new word for a device and a new check reach the board, each for itself', async () => {
  const p = await live()
  p.get('A.was = A.board')
  p.s.say('info', config([], { devices: [{ name: 'device0', note: 'in the cellar' }] }))
  assert.equal(p.get("A.board.L.parts.get('m:dev-device0').note"), 'in the cellar')
  assert.ok(p.get('A.was === A.board'), 'only words have changed')
  const gate = await live({ info: { gate_b: false } })
  assert.ok(!gate.get("A.board.L.parts.has('g:B')"))
  gate.s.say('info', config([], { gate_b: true }))
  assert.ok(gate.get("A.board.L.parts.has('g:B')"))
})

test('another name of the project, a note or another count of runs moves nothing', async () => {
  const p = await live({ list: [{ name: 'jq', note: '' }] })
  p.get('A.was = A.board')
  p.s.say('info', config([{ name: 'jq', note: '' }], { project: 'other' }))
  assert.deepEqual([p.$('project').textContent, p.get('A.was === A.board')], ['other', true])
  p.s.say('info', config([{ name: 'jq', note: '' }], { project: 'other', notes: [{ key: 'note.live_broke', args: {} }] }))
  assert.ok(p.get('A.info.notes.length === 1 && A.was === A.board'))
  p.s.say('events', calls('jq', 4))
  p.s.say('noticed', [])
  assert.ok(p.get('A.was === A.board'))
  assert.equal(p.get("A.board.machines['app-jq'].uses"), 4)
})

test('new words for a program reach its place in the shared card, and the way to what is in focus', async () => {
  const p = await live({ list: programs(20) })
  p.get('A.was = A.board')
  const said = p.focus('m:apps')
  assert.match(said, /Program 19 ran 0× · failed 0draws pictures/)
  p.s.say('info', config(programs(20).map((x, i) => (i === 19 ? { name: 'PROGRAM 19', note: 'cuts films' } : i ? x : { ...x, name: 'PROGRAM 0' }))))
  p.frames(1, 500)
  assert.match(p.text('panel'), /PROGRAM 19 ran 0× · failed 0cuts films/)
  // One with a card of its own is named by the breadcrumbs, too.
  p.focus('m:app-program 0')
  assert.match(p.text('crumbs'), /PROGRAM 0$/)
  p.s.say('info', config(programs(20)))
  assert.match(p.text('crumbs'), /Program 0$/)
  assert.ok(p.get('A.was === A.board'))
})

test('what the config got while no stream was open is asked for when one opens', async () => {
  const p = await live({ seen: noticed('ffmpeg') })
  p.page.info = config([{ name: 'ffmpeg', note: 'cuts films' }])
  p.$('mode-replay').onclick()
  await settle()
  p.$('mode-live').onclick()
  p.streams.at(-1).say('snapshot', { run: p.run, agents: p.agents, events: [], locks: [], skipped: 0, notes: [], noticed: [], machine: computer() })
  await settle()
  await settle()
  assert.deepEqual([...names(p)], ['ffmpeg'])
})

test('when the stream begins anew after the config got the program, its card stays where it is', async () => {
  const p = await live({ list: [{ name: 'jq', note: '' }], seen: noticed('ffmpeg', 'rg'), events: calls('ffmpeg', 3) })
  p.focus('m:app-ffmpeg')
  p.get('zoomTo({ scale: 3, ox: 500, oy: 400 }, true)')
  const before = [...cards(p)]
  const kept = (when) => assert.deepEqual([[...cards(p)], p.get('A.focus.id'), p.get('WV.view.to.scale')], [before, 'm:app-ffmpeg', 3], when)
  p.page.info = config([{ name: 'jq', note: '' }, { name: 'ffmpeg', note: 'cuts films' }])
  const again = { run: p.run, agents: p.agents, events: calls('ffmpeg', 3), locks: [], skipped: 0, notes: [], machine: computer() }
  p.s.say('snapshot', { ...again, noticed: noticed('rg') })
  kept('before the project is known')
  await settle()
  await settle()
  kept('afterwards')
  assert.deepEqual([...names(p)], ['jq', 'ffmpeg', 'rg new'])
  // Of another wave nothing is kept.
  p.s.say('snapshot', { ...again, run: { ...p.run, id: 'wf_2' }, events: [], noticed: [] })
  assert.deepEqual([...names(p)], ['jq', 'ffmpeg'])
})

test('a late answer about the project touches neither a replay nor what was told since', async () => {
  const p = await live({ list: programs(1) })
  const again = { run: p.run, agents: p.agents, events: [], locks: [], skipped: 0, notes: [], noticed: [], machine: computer() }
  const answers = []
  p.answers['/api/info'] = () => new Promise((done) => { answers.push(done) })
  const old = config([], { project: 'old' })
  // Something newer was told meanwhile.
  p.s.say('snapshot', again)
  p.s.say('info', config(programs(2), { project: 'newer' }))
  answers.shift()(old)
  await settle()
  await settle()
  assert.deepEqual([p.$('project').textContent, [...names(p)]], ['newer', ['Program 0', 'Program 1']])
  // The page shows a replay by now, whose own question about the project was not answered.
  p.s.say('snapshot', again)
  const late = answers.shift()
  p.answers['/api/info'] = () => reply(500)
  p.$('mode-replay').onclick()
  await settle()
  await settle()
  p.get('A.was = A.board')
  late(old)
  await settle()
  await settle()
  assert.ok(p.get('!!A.was && A.was === A.board'))
  assert.equal(p.$('project').textContent, 'newer')
})

test('a view that was moved by hand stays on a board of the same wave, and another one is shown whole', async () => {
  const p = await live()
  const byHand = () => p.get('setFocus({ type: "board" }); zoomTo({ scale: 3, ox: 500, oy: 400 }, true)')
  const say = (run, agents) => p.s.say('snapshot', { run, agents, events: [], locks: [], skipped: 0, notes: [], noticed: [], machine: computer() })
  const scale = () => p.get('WV.view.to.scale')
  byHand()
  say(p.run, p.agents)
  assert.equal(scale(), 3)
  say({ ...p.run, id: 'wf_2' }, p.agents)
  assert.notEqual(scale(), 3, 'another wave')
  byHand()
  const high = p.get('A.board.L.H'), more = wave({ size: 'full', lanes: 3, live: true })
  say({ ...more.run, id: 'wf_2' }, more.agents)
  assert.ok(p.get('A.board.L.H') !== high)
  assert.notEqual(scale(), 3, 'another height')
})

test('a program that ran once or twice has no card, no trace and no ball, and does no harm', async () => {
  const p = await live()
  const balls = p.get(`A.board.apply(${JSON.stringify(call('jq', 1))}, true).length`)
  assert.equal(balls, 0)
  p.get(`A.board.apply(${JSON.stringify(call('jq', 1, { t: 1300, dir: 'back', ok: false }))}, true)`)
  assert.equal(p.get('A.board.used.size'), 0)
  p.frames(3)
})

test('in a replay the card of a noticed program is there from the beginning', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const events = calls('ffmpeg', 3, {}).map((e, i) => ({ ...e, t: 4000 + i }))
  const p = await serve({ say: { '/api/replay': () => ({ run, agents, events, from: 1000, to: 5000, skipped: 0, notes: [], noticed: noticed('ffmpeg') }) } })
  p.get('seek(1000)')
  const before = [...cards(p)]
  assert.ok(before.includes('m:app-ffmpeg'))
  assert.equal(p.get("A.board.machines['app-ffmpeg'].uses"), 0)
  p.get('seek(5000)')
  assert.deepEqual([...cards(p)], before)
  assert.equal(p.get("A.board.machines['app-ffmpeg'].uses"), 3)
})

test('a replay that is opened again after the config got the program still has its card', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const page = { info: config([]), noticed: noticed('ffmpeg') }
  const p = await serve({ say: {
    '/api/info': () => page.info,
    '/api/replay': () => ({ run, agents, events: calls('ffmpeg', 3), from: 1000, to: 5000, skipped: 0, notes: [], noticed: page.noticed }),
  } })
  assert.deepEqual([...names(p)], ['ffmpeg new'])
  Object.assign(page, { info: config([{ name: 'ffmpeg', note: 'cuts films' }], { project: 'other' }), noticed: [] })
  const open = async () => { p.$('run-pick').onchange(); await settle(); await settle(); p.get('seek(5000)') }
  await open()
  assert.deepEqual([...names(p)], ['ffmpeg'])
  assert.equal(p.get("A.board.machines['app-ffmpeg'].uses"), 3)
  assert.equal(p.$('project').textContent, 'other')
  // Without an answer about the project the known one stays.
  page.info = reply(500)
  await open()
  assert.deepEqual([...names(p)], ['ffmpeg'])
})

test('with twenty, the programs that ran least share a card that names them', async () => {
  const events = [...calls('Program 19', 6), ...calls('Program 2', 1), call('Program 2', 0, { t: 1200, dir: 'back', ok: false })]
  const p = await live({ list: programs(20), events })
  assert.ok(cards(p).includes('m:app-program 19') && cards(p).includes('m:apps'))
  const held = p.get("A.board.L.parts.get('m:apps').holds.map((m) => m.name)")
  const said = p.focus('m:apps')
  assert.match(said, /More programs/)
  for (const name of held) assert.ok(said.includes(name), name)
  assert.ok(held.includes('Program 9') && !held.includes('Program 19'))
  // A call of one that lies in the shared card runs to it.
  const name = held[held.length - 1]
  assert.equal(p.get(`A.board.apply(${JSON.stringify(call(name, 50))}, true).length`), 1)
  p.frames(1, 500)
  assert.match(p.text('panel'), /Runs1/)
})

test('whoever looks at a program whose card goes into the shared one looks at that one afterwards', async () => {
  const p = await live({ list: programs(9), events: programs(9).slice(1).flatMap((x) => calls(x.name, 2)) })
  assert.ok(!cards(p).includes('m:apps'), 'nine still fit')
  p.focus('m:app-program 0')
  p.s.say('events', calls('jq', 3))
  p.s.say('noticed', noticed('jq'))
  assert.deepEqual([p.get('A.focus.id'), p.get('WV.view.focus')], ['m:apps', 'm:apps'])
  assert.match(p.text('panel'), /More programs.*Program 0/)
})

test('a server from before, which says nothing of programs, gets the board of before', async () => {
  const p = await live({ list: undefined, seen: null })
  delete p.page.info.programs
  p.s.say('info', p.page.info)
  assert.deepEqual([...cards(p)], ['m:compiler', 'm:tests', 'm:precheck', 'm:dev-device0', 'm:web', 'm:files', 'm:git'])
  p.frames(3)
})

test('the settings change the programs like devices, and keep what the page does not show', async () => {
  const opened = async (over) => {
    const p = await serve({ live: true, say: { '/api/settings': (q, o) => (o ? reply(500) : settings(over)) } })
    p.get("S.tab = 'project'")
    await p.show({ view: 'settings' })
    const [, main, foot] = p.$('large-body').children
    return Object.assign(p, { main, button: (at) => p.find(p.$('large-body'), { at }), deltas: () => [...p.all(foot, { cls: 'delta' })].map((d) => d.textContent) })
  }
  const p = await opened()
  assert.match(p.main.textContent, /Test devices.*Programs.*Blenderdraws pictures/)
  await p.click(p.button('programs.0'))
  await p.type(p.button('edit.text'), 'renders the pictures')
  await p.click(p.find(p.main, { text: 'Take over' }))
  await p.click(p.button('programs.add'))
  await p.type(p.button('edit.name'), 'FFmpeg')
  await p.click(p.find(p.main, { text: 'Take over' }))
  assert.deepEqual(p.deltas(), ['Programs: Blender: draws pictures → Blender: renders the pictures', 'Programs: – → FFmpeg'])
  await p.click(p.button('save'))
  assert.deepEqual(p.asked.find((a) => a.body).body.project, { programs: [{ name: 'Blender', note: 'renders the pictures', command: 'blender' }, { name: 'jq', note: '' }, { name: 'FFmpeg', note: '' }] })
  // A server from before has no such list.
  const old = await opened({ project: { programs: undefined } })
  assert.doesNotMatch(old.main.textContent, /Programs/)
  assert.ok(!old.button('programs.add') && old.button('devices.add'))
})
