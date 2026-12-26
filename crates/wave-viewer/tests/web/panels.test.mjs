// The panels of the parts that are no machine and no agent: the desk, the locks, the wave script, and those around the desk.
import assert from 'node:assert/strict'
import test from 'node:test'
import { settle } from './browser.mjs'
import { canvas, load, project, wave } from './common.mjs'
import { serve } from './served.mjs'

const say = (key, args = {}) => ({ key, args })
const step = (i, over) => ({ t: 1000 + i * 100, who: 'desk', kind: 'git', dir: 'out', target: 'm:git', say: say('act.commits'), detail: 'git commit', size: 5, call: 'c' + i, ...over })
const DESK = [
  step(1), step(1, { t: 1150, dir: 'back', ok: false, detail: 'nothing to commit' }),
  step(5, { kind: 'read', target: 'b:open', say: say('act.reads', { file: 'OPEN.md' }), detail: 'factory/OPEN.md' }),
  step(9, { kind: 'msg', target: 'owner', say: say('act.asks_owner'), detail: '' }),
]
const focus = (p, id) => { p.get(`setFocus({ type: 'part', id: '${id}' })`); return p.text('panel') }
const replay = (events, options = {}) => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  return serve({ ...options, say: { '/api/replay': () => ({ run, agents, events, from: 1000, to: 5000, skipped: 0, notes: [] }) } })
}

test('the desk’s panel tells what it does, how many steps it took, and the last ones, the newest first', async () => {
  const p = await replay(DESK)
  p.get('seek(1950)')
  const said = focus(p, 'desk')
  assert.match(said, /Nowasks the owner/)
  assert.match(said, /Tool calls3/)
  assert.ok(said.indexOf('asks the owner', 60) < said.indexOf('reads OPEN.md') && said.indexOf('reads OPEN.md') < said.indexOf('nothing to commit'), said)
  assert.doesNotMatch(said, /Not used/)
  // A replay knows only what was until then.
  p.get('seek(1120)')
  const early = p.text('panel')
  assert.match(early, /Tool calls1/)
  assert.doesNotMatch(early, /nothing to commit|OPEN|asks/)
  p.get('seek(1000)')
  assert.match(p.text('panel'), /Nowwaiting for the owner or the waveLast active–Tool calls0.*Nothing yet/)
})

test('a call of the desk that uses several parts is one step, and what has no words of its own is counted but not listed', async () => {
  const reads = { kind: 'read', say: say('act.reads', { file: 'OPEN.md' }), detail: 'cat both' }
  const p = await replay([
    step(1, { ...reads, target: 'b:open' }), step(1, { ...reads, target: 'b:rules' }),
    step(3, { kind: 'other', target: '', say: say('act.shell'), detail: 'sleep 1' }),
  ])
  p.get('seek(5000)')
  const said = focus(p, 'desk')
  assert.match(said, /Tool calls2/)
  assert.equal(said.split('cat both').length, 2, 'listed once')
  assert.doesNotMatch(said, /sleep 1/)
})

test('a desk that has done nothing for a while waits, in its panel as on the board', async () => {
  const p = await serve({ live: true })
  const now = Date.now()
  p.streams[0].say('events', [step(1, { t: now - 6 * 60000 })])
  p.frames(1)
  assert.match(focus(p, 'desk'), /Nowwaiting for the owner.*Last active\d.*Tool calls1/)
  p.streams[0].say('events', [step(2, { t: now, kind: 'read', target: 'b:open', say: say('act.reads', { file: 'OPEN.md' }) })])
  assert.match(focus(p, 'desk'), /Nowreads OPEN\.md/)
  const drawn = () => { const c = canvas(); p.get('WV').drawDesk(c.ctx, p.get("A.board.L.parts.get('desk')"), p.get('A.board'), 0); return c.texts.map((x) => x.t) }
  assert.ok(drawn().includes('reads OPEN.md'))
})

test('nothing that the board shows as used is said not to be used', async () => {
  const task = { who: 'a0', dir: 'back', kind: 'msg', target: 'script', say: say('act.item'), call: 'prompt' }
  const p = await replay([
    ...DESK, step(10, { kind: 'msg', target: 'helper', say: say('act.starts_helper', { what: 'a look' }) }), step(11, task),
    step(12, { dir: 'back', kind: 'msg', target: 'owner', say: say('act.owner_writes'), call: 'prompt' }),
  ])
  p.get('seek(5000)')
  for (const lang of ['en', 'de']) {
    p.$('lang-' + lang).onclick()
    for (const id of ['desk', 'owner', 'quest', 'helper', 'script']) {
      const said = focus(p, id)
      assert.ok(!said.includes(p.get("WV.t('panel.unused')")), `${id}: ${said}`)
    }
  }
  // Every part that lights up on the board has something to say for it.
  const lit = p.get('[...A.board.stations].filter(([, s]) => s.t).map(([id, s]) => [id, !!s.say])')
  assert.ok(lit.length >= 4)
  for (const [id, says] of lit) assert.ok(says, id)
})

test('the wave script tells of its wave, and what is not used still says so', async () => {
  const p = await replay([])
  p.get('seek(1001)')
  p.frames(1, 500)
  const said = focus(p, 'script')
  assert.match(said, /Wave001-listsPhaseBuild/)
  assert.doesNotMatch(said, /Not used/)
  assert.match(focus(p, 'helper'), /Not used in this time/)
})

const lock = (id, state, over) => ({ id, state, who: '', since: null, ...over })

test('the locks’ panel lists every lock, who holds it and since when, and leads to that agent', async () => {
  const p = await serve({ live: true })
  assert.match(focus(p, 'locks'), /No locks are known yet/)
  p.streams[0].say('locks', [
    lock('gate', 'held', { who: 'gate a', since: 3600000 }), lock('dev-pi', 'held', { who: 'build' }), lock('dev-board', 'held'),
    lock('dev-phone', 'unknown'), lock('dev-watch', 'free'),
  ])
  const said = focus(p, 'locks')
  // The clock is the one of the computer, whatever its zone.
  assert.ok(said.includes('Gate · held by Gate part Asince ' + p.get('WV.clock(3600000)')), said)
  assert.match(said, /pi · held by Builder PAboard · held/)
  assert.match(said, /board · heldphone · unknownwatch · free/, 'nobody is made up for a lock that names nobody')
  assert.equal([...said.matchAll(/since/g)].length, 1)
  await p.click(p.find(p.$('panel'), { text: 'Builder PA' }))
  assert.deepEqual([p.get('A.focus.type'), p.get('A.focus.id')], ['agent', 'a0'])
})

test('a server from before tells no time, and the panel shows who holds a lock all the same', async () => {
  const p = await serve({ live: true })
  p.streams[0].say('locks', [{ id: 'gate', state: 'held', who: 'desk' }])
  assert.match(focus(p, 'locks'), /Gate · held by Desk$/)
})

test('in a replay a lock that no run shows is not known, and those of today are not shown', async () => {
  const p = await serve({ live: true })
  p.streams[0].say('locks', [lock('gate', 'held', { who: 'desk' })])
  p.$('mode-replay').onclick()
  await settle()
  await settle()
  const said = focus(p, 'locks')
  assert.match(said, /Gate · unknown.*device0 · unknown.*Worked out from the runs of this wave/)
  assert.doesNotMatch(said, /held by/)
})

test('the demo works its locks out of its runs like every replay, whatever its stream tells', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const hold = { who: 'a0', kind: 'device', target: 'm:dev-device0', say: say('act.device', { name: 'device0' }) }
  const events = [step(1, hold), step(1, { ...hold, t: 2000, dir: 'back', ok: true })]
  const p = await serve({ demo: true, hash: '', say: { '/api/replay': () => ({ run, agents, events, from: 1000, to: 5000, skipped: 0, notes: [] }) } })
  p.get('setPlaying(false); seek(1500)')
  p.streams[0].say('snapshot', { machine: null, locks: [lock('gate', 'free'), lock('dev-device0', 'held', { who: 'alice', since: 900 })] })
  assert.match(focus(p, 'locks'), /Gate · unknown.*device0 · held by Builder PAsince.*Worked out from the runs/)
  p.get('seek(3000)')
  assert.match(focus(p, 'locks'), /device0 · freeheld from/)
})

test('a program saved in the settings of the demo gets its card at once, and the wave stays at its moment', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const p = await serve({ demo: true, hash: '', say: { '/api/replay': () => ({ run, agents, events: DESK, from: 1000, to: 5000, skipped: 0, notes: [] }) } })
  const told = (programs) => p.streams[0].say('info', { ...project(), demo: true, programs })
  const has = (name) => p.get(`A.board.L.parts.has('m:app-${name}')`)
  const moment = () => [p.get('A.replay.t'), p.get('A.replay.next'), p.get('A.replay.playing'), p.get('A.board.desk.steps')]
  for (const [playing, name] of [[false, 'gnuplot'], [true, 'jq']]) {
    p.get(`seek(1950); setPlaying(${playing})`)
    const before = moment()
    assert.ok(before[1] > 0 && before[3] > 0 && !has(name))
    told([{ name, note: '' }])
    assert.ok(has(name))
    assert.deepEqual(moment(), before)
  }
  // Other words alone leave the board as it is.
  p.get('A.was = A.board')
  told([{ name: 'jq', note: 'reads JSON' }])
  assert.deepEqual([p.get('A.was === A.board'), p.get("A.board.L.parts.get('m:app-jq').note")], [true, 'reads JSON'])
  // It is still there when the wave begins again.
  p.get('seek(1000)')
  assert.ok(p.get('A.was !== A.board') && has('jq'))
})

// The live page of a project with this many test devices, of which the first one was used most.
const shelf = async (devices, options = {}) => {
  const info = { ...project(devices), lang: 'en', programs: [] }
  const p = await serve({ live: true, ...options, say: { '/api/info': () => info } })
  p.use = (i, over) => step(i, { t: Date.now(), who: 'a0', kind: 'device', target: 'm:dev-device0', call: 'u' + i, say: say('act.device', { name: 'device0' }), ...over })
  p.s = p.streams[0]
  return Object.assign(p, { info })
}

test('devices without a card of their own are used, counted and locked each for itself', async () => {
  const p = await shelf(40)
  const last = { target: 'm:dev-device39', say: say('act.device', { name: 'device39' }) }
  assert.match(focus(p, 'm:devices'), /^More devicesthose that ran least; a click names them/)
  p.s.say('events', [p.use(1, last), p.use(2, { ...last, target: 'm:dev-device38' }), p.use(2, { ...last, target: 'm:dev-device38', dir: 'back', ok: false })])
  assert.equal(p.get('A.balls.list.length'), 3, 'each event runs to the shared card')
  assert.ok([...p.get('A.board.used').keys()].every((key) => key.endsWith('|m:devices')))
  p.frames(1, 500)
  const said = p.text('panel')
  assert.match(said, /NowBuilder PAUsed byBuilder PARuns2Failed1Test devices/)
  assert.match(said, /device38 ran 1× · failed 1.*device39 ran 1× · failed 0/)
  // The drawing says who uses one of them, shines, and has no lock of its own.
  const drawn = () => {
    const c = canvas(), WV = p.get('WV'), { shine, padlock } = WV, seen = { shines: 0, locks: 0 }
    // As close as one has to be to read it.
    WV.view.scale = 3
    WV.shine = () => { seen.shines++ }
    WV.padlock = () => { seen.locks++ }
    WV.drawMachine(c.ctx, p.get("A.board.L.parts.get('m:devices')"), p.get('A.board'), 1e9, 0.016)
    Object.assign(WV, { shine, padlock })
    return { texts: c.texts.map((x) => x.t), ...seen }
  }
  const busy = drawn()
  for (const text of ['ran 2× · failed 1', 'More devices', '1 at work: Builder PA']) assert.ok(busy.texts.includes(text), busy.texts.join())
  assert.equal(busy.locks, 0)
  p.s.say('events', [p.use(1, { ...last, dir: 'back', ok: true })])
  const idle = drawn()
  assert.ok(idle.texts.includes('idle') && idle.shines < busy.shines, `${idle.shines} of ${busy.shines}`)
  // The locks have them all.
  p.s.say('locks', [lock('gate', 'free'), ...Array.from({ length: 40 }, (_, i) => lock('dev-device' + i, i === 39 ? 'held' : 'free', i === 39 ? { who: 'build PA', since: 900 } : {}))])
  assert.match(focus(p, 'locks'), /device0 · free.*device39 · held by/)
  const board = p.get('A.board')
  board.heldLocks = null
  assert.deepEqual([board.locks().length, board.locks()[40].id], [41, 'dev-device39'], 'as in a replay')
  p.$('lang-de').onclick()
  assert.match(focus(p, 'm:devices'), /^Weitere Gerätedie mit den wenigsten Läufen/)
})

test('another count of a device moves no card, and new words reach one in the shared card', async () => {
  const p = await shelf(40)
  p.get('A.was = A.board')
  p.s.say('events', Array.from({ length: 5 }, (_, i) => p.use(i, { target: 'm:dev-device39' })))
  p.s.say('noticed', [])
  assert.ok(p.get('A.was === A.board'))
  p.s.say('info', { ...p.info, devices: p.info.devices.map((d, i) => (i === 39 ? { ...d, note: 'in the cellar' } : d)) })
  assert.ok(p.get('A.was === A.board'))
  assert.match(focus(p, 'm:devices'), /device39 ran 5× · failed 0in the cellar/)
  // Another list lays it out anew: the one that ran most has a card then, and whoever looks at another one sees the shared card.
  focus(p, 'm:dev-device8')
  p.s.say('info', { ...p.info, devices: p.info.devices.slice(1) })
  assert.ok(p.get("A.was !== A.board && A.board.L.parts.has('m:dev-device39')"))
  p.s.say('info', p.info)
  assert.equal(p.get('A.focus.id'), 'm:devices')
})

test('the specification is a bank of the board: it counts, and opens the document', async () => {
  const p = await serve({ live: true })
  p.streams[0].say('events', [step(1, { who: 'a0', kind: 'read', dir: 'back', target: 'b:spec', say: say('act.reads', { file: 'SPEC.md' }) })])
  assert.match(focus(p, 'b:spec'), /^Specificationfactory\/SPEC\.md.*Read1Written0/)
  await p.click(p.find(p.$('panel'), { text: 'Open' }))
  assert.deepEqual([p.get('A.open.view'), p.get('A.open.key')], ['doc', 'spec'])
  const WV = load(), { run, agents } = wave({ size: 'small', lanes: 1 })
  assert.ok(new WV.Board(agents, run, project()).banks.spec)
})
