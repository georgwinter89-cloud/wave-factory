import assert from 'node:assert/strict'
import test from 'node:test'
import { demoProject, fixture, load, project, wave } from './common.mjs'

const WV = load()
const say = (key, args = {}) => ({ key, args })
const event = (over) => ({
  t: 1000, who: 'a0', kind: 'test', dir: 'out', target: 'm:tests', say: say('act.test_all'), detail: 'cargo test', size: 10,
  call: 'c1', ...over,
})
const board = (options = { size: 'full', lanes: 3 }, info = project()) => {
  const { run, agents } = wave(options)
  return new WV.Board(agents, run, info)
}

test('a call occupies its machine until the answer', () => {
  const b = board()
  b.apply(event({}))
  assert.equal(b.busy('tests').length, 1)
  b.apply(event({ t: 2000, dir: 'back', ok: false, pass: 5, fail: 2 }))
  assert.equal(b.busy('tests').length, 0)
  const m = b.machines.tests
  assert.deepEqual([m.pass, m.fail, m.bad, m.ok], [5, 2, 1, 0])
  assert.equal(b.agents.get('a0').bad, 1)
})

test('a background run goes on after its call and ends with its wait', () => {
  const b = board()
  b.apply(event({ bg: true }))
  b.apply(event({ t: 2000, dir: 'back', ok: true, bg: true }))
  assert.equal(b.busy('tests').length, 1)
  const wait = { kind: 'wait', target: '', call: 'c2', say: say('act.waits'), awaits: 'c1' }
  b.apply(event({ ...wait, t: 3000 }))
  b.t = 3000 + 20 * 60000
  assert.equal(b.busy('tests').length, 1, 'waited for')
  assert.equal(b.agents.get('a0').waiting.key, 'act.waits')
  b.apply(event({ ...wait, t: b.t, dir: 'back', over: true }))
  assert.equal(b.busy('tests').length, 0)
  assert.equal(b.agents.get('a0').waiting, null)
})

test('a run that is waited for in pieces stays on its machine from one wait to the next', () => {
  const b = board(), MIN = 60000, tests = { bg: true }
  const busyAt = (t) => { b.t = t; return b.busy('tests').length }
  const wait = { kind: 'wait', target: '', call: 'c2', say: say('act.waits'), awaits: 'c1' }
  b.apply(event(tests))
  b.apply(event({ ...tests, t: 2000, dir: 'back', ok: true }))
  b.apply(event({ ...wait, t: MIN }))
  assert.equal(busyAt(9 * MIN), 1, 'waited for')
  // Its time is up and the run goes on, longer than the board remembers one that nobody asks for.
  b.apply(event({ ...wait, t: 10 * MIN, dir: 'back' }))
  assert.equal(busyAt(10 * MIN + 5000), 1, 'between two waits')
  assert.equal(busyAt(17 * MIN), 1)
  // A wait that never gets an answer holds nothing for ever.
  b.apply(event({ ...wait, call: 'c3', t: 17 * MIN }))
  assert.equal(busyAt(46 * MIN), 1)
  assert.equal(busyAt(48 * MIN), 0)
})

test('of two waits sent together, the second keeps the older run once the first has ended the newer one', () => {
  const MIN = 60000
  const at = (t, still_awaits) => {
    const b = board(), build = { kind: 'build', target: 'm:compiler', call: 'c2', bg: true }
    const wait = { kind: 'wait', target: '', say: say('act.waits'), awaits: 'c2' }
    for (const e of [
      { bg: true }, { t: 1100, dir: 'back', bg: true }, { ...build, t: 1200 }, { ...build, t: 1300, dir: 'back' },
      { ...wait, call: 'c3', t: 6000 }, { ...wait, call: 'c4', t: 6000 }, { ...wait, call: 'c3', t: 5 * MIN, dir: 'back', over: true, still_awaits },
      { ...wait, awaits: 'c1', call: 'c4', t: 14 * MIN, dir: 'back', over: true },
    ]) if ((e.t || 0) <= t) b.apply(event(e))
    b.t = t
    return ['compiler', 'tests'].map((k) => b.busy(k).length)
  }
  assert.deepEqual([4, 8.5, 13, 14].map((m) => at(m * MIN, { c4: 'c1' })), [[1, 1], [0, 1], [0, 1], [0, 0]])
  assert.deepEqual(at(13 * MIN), [0, 0], 'nobody says that the second wait is for it')
})

test('a forgotten call does not keep a machine busy for ever', () => {
  const b = board()
  b.apply(event({}))
  b.t += 31 * 60000
  assert.equal(b.busy('tests').length, 0)
})

test('an answer goes to the next step that exists', () => {
  const b = board()
  const from = (key) => b.nextOf(b.agents.get(b.L.parts.get(key).agents[0]))
  assert.deepEqual([...from('slot:PA:scout')], ['slot:PA:build'])
  assert.equal(from('slot:PA:build').length, 4)
  assert.deepEqual([...from('slot:PA:check:safety')], ['slot:PA:fix'])
  assert.deepEqual([...from('slot:PA:second:tests')], ['rack:IN'])
  assert.deepEqual([...from('slot:IN:scope')], ['slot:IN:scout'])
  assert.deepEqual([...from('slot:IN:branch')], ['slot:IN:post:check:wiring', 'slot:IN:post:check:integration'])
  assert.deepEqual([...from('slot:IN:post:second:wiring')], ['g:A'])
  const small = board({ size: 'small', lanes: 1 })
  assert.deepEqual([...small.nextOf(small.agents.get('a2'))], ['g:A'])
})

test('a second look’s answer goes to the last fixer where there is one, and that one’s out of the lane', () => {
  const { run, agents } = wave({ size: 'full', lanes: 2 })
  const last = { ...agents.find((a) => a.lane === 'PA' && a.role === 'fix'), id: 'last', label: 'fix PA last', last_fixer: true }
  const b = new WV.Board([...agents, last], run, project())
  const from = (key) => [...b.nextOf(b.agents.get(b.L.parts.get(key).agents[0]))]
  assert.deepEqual(from('slot:PA:check:safety'), ['slot:PA:fix'])
  assert.equal(from('slot:PA:fix').length, 4)
  assert.deepEqual(from('slot:PA:second:tests'), ['slot:PA:last'])
  assert.deepEqual(from('slot:PA:last'), ['rack:IN'])
  assert.deepEqual(from('slot:HT:second:tests'), ['rack:IN'])
})

test('a gate record lights its station until it is over', () => {
  const b = board()
  const gate = { who: 'gate', target: 'g:A', call: 'gate-a/x' }
  assert.equal(b.apply(event({ ...gate, say: say('act.gate_began', { part: 'A' }) }), true).length, 0, 'no ball from nowhere')
  b.apply(event({ ...gate, t: 2000, dir: 'back', ok: true, say: say('act.gate_step', { name: 'tests', seconds: 1, n: 0 }) }))
  assert.equal(b.stations.get('g:A').busy, true)
  b.apply(event({ ...gate, t: 3000, dir: 'back', ok: false, over: true, say: say('act.gate_red', { part: 'A' }) }))
  assert.deepEqual([b.stations.get('g:A').busy, b.stations.get('g:A').ok], [false, false])
})

test('a held device shows its lock, and the kernel has the last word', () => {
  const b = board()
  const use = { kind: 'device', target: 'm:dev-device0', say: say('act.device', { name: 'device0' }) }
  b.lockRuns = WV.lockRuns([event(use), event({ ...use, t: 2000, dir: 'back', ok: true })])
  b.t = 1500
  const lock = b.locks().find((l) => l.id === 'dev-device0')
  assert.equal(lock.state, 'held')
  assert.match(lock.who, /PA$/)
  b.heldLocks = [{ id: 'gate', state: 'free', who: '' }, { id: 'dev-device0', state: 'unknown', who: '' }]
  assert.equal(b.locks()[1].state, 'unknown')
})

test('states and phases follow the play head', () => {
  const b = board({ size: 'small', lanes: 1 })
  const [first] = b.agents.values()
  b.t = 500
  assert.equal(b.agentState(first, false), 'none')
  b.t = first.start + 1
  assert.equal(b.agentState(first, false), 'running')
  b.count(false)
  assert.ok(b.activePhases.has('build'))
  b.t = 1e6
  assert.equal(b.agentState(first, false), 'done')
  assert.deepEqual({ ...b.laneCount('PA', false) }, { active: 0, done: 3, all: 3 })
  assert.equal(b.phases.get('check'), 1001)
})

test('what an earlier run finished is there from the beginning', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const [build, check, fix] = agents
  const outcome = say('out.earlier', { what: say('out.findings', { n: 2 }) })
  Object.assign(build, { earlier: true, start: 0, end: 0 })
  Object.assign(check, { earlier: true, start: 0, end: 0, outcome })
  const b = new WV.Board(agents, run, project())
  b.t = 1
  const states = () => [build, check, fix].map((a) => b.agentState(a, false))
  assert.deepEqual(states(), ['done', 'done', 'none'])
  assert.deepEqual({ ...b.laneCount('PA', false) }, { active: 0, done: 2, all: 3 })
  assert.deepEqual([...b.phases.keys()], ['fix'], 'their phases did not begin in this run')
  assert.match(WV.agentLine(check, 'done')[0], /earlier run: 2 /)
  b.t = fix.start
  assert.deepEqual(states(), ['done', 'done', 'running'])
})

test('a call with two targets is told once', () => {
  const b = board()
  const merge = { who: 'desk', kind: 'git', say: say('act.merges_main', { what: '001-lists' }) }
  b.apply(event({ ...merge, target: 'r:main' }))
  b.apply(event({ ...merge, target: 'r:yes' }))
  assert.equal(b.ticker.length, 1)
  assert.ok(b.stations.has('r:main') && b.stations.has('r:yes'))
  b.apply(event({ ...merge, target: 'r:main', t: 2000 }))
  assert.equal(b.ticker.length, 2, 'the same again later')
})

test('a program of a run in the background is counted and told only when it is red', () => {
  const b = board(), end = (t, over) => b.apply(event({ t, dir: 'back', call: '', pass: 5, fail: 0, ok: null, ...over }))
  end(1000)
  assert.deepEqual([b.machines.tests.pass, b.ticker.length], [5, 0])
  end(2000, { fail: 1, ok: false })
  assert.deepEqual([b.machines.tests.pass, b.machines.tests.fail, b.ticker.length], [10, 1, 1])
  end(3000, { call: 'c1' })
  assert.equal(b.ticker.length, 2, 'the answer of a call is told, green or red')
})

test('an agent’s list has a call with two targets once', () => {
  const b = board()
  b.apply(event({ kind: 'device', target: 'm:dev-device0' }))
  b.apply(event({ kind: 'device', target: 'm:tests' }))
  assert.equal(b.agents.get('a0').log.length, 1)
  assert.equal(b.machines.tests.uses, 1, 'both parts are used')
  b.apply(event({ call: 'c2', target: 'm:tests' }))
  assert.equal(b.agents.get('a0').log.length, 2)
})

test('what a call mainly does counts for its agent, not what it does beside that', () => {
  const b = board(), ag = b.agents.get('a0')
  const all = (...events) => { for (const e of events) b.apply(event(e)) }
  all({ call: 'c2', kind: 'build', target: 'm:build', say: say('act.build') }, { call: 'c2', kind: 'read', target: 'b:rules', say: say('act.read') })
  assert.deepEqual([ag.nowKind, ag.now.key], ['build', 'act.build'])
  // A wait has no part of the board, so the log does not know it.
  all({ call: 'c3', kind: 'wait', target: '', say: say('act.wait') }, { call: 'c3', kind: 'read', target: 'b:rules', say: say('act.read') })
  assert.deepEqual([ag.nowKind, ag.waiting.key, ag.waits.size], ['wait', 'act.wait', 1])
  all({ call: 'c3', kind: 'wait', target: '', dir: 'back' }, { call: 'c3', kind: 'read', target: 'b:rules', dir: 'back' })
  assert.deepEqual([ag.waiting, ag.waits.size], [null, 0])
  const failed = { call: 'c4', dir: 'back', ok: false }
  all({ ...failed, kind: 'test', target: 'm:tests' }, { ...failed, kind: 'build', target: 'm:build' })
  assert.equal(ag.bad, 1, 'one call failed, once')
  all({ ...failed, call: 'c5', kind: 'read', target: 'b:rules' }, { ...failed, call: 'c5', kind: 'test', target: 'm:tests' })
  assert.equal(ag.bad, 2, 'whichever of its events tells it')
})

test('a question to the owner is a report only once the wave is over', () => {
  const b = board()
  const ask = { who: 'desk', kind: 'msg', target: 'owner', say: say('act.asks_owner') }
  b.apply(event(ask))
  assert.deepEqual([b.stations.has('quest'), b.stations.has('r:report')], [true, false])
  b.apply(event({ ...ask, t: b.run.end + 1 }))
  assert.ok(b.stations.has('r:report'))
})

test('an event nobody knows does no harm', () => {
  const b = board()
  for (const over of [
    { target: 'm:nothing' }, { target: 'b:nothing', dir: 'back' }, { target: 'z:nothing' }, { who: 'nobody' }, { kind: 'odd' },
    { who: 'nobody', target: 'next' }, { who: 'git', kind: 'git', target: 'rail:NONE' }, { who: 'git', kind: 'git', target: 'join:NONE>NONE' },
  ]) b.apply(event(over), true)
})

test('the demo plays through: every event finds its part, and its line is in words', () => {
  const demo = fixture('demo.json')
  const info = WV.withPrograms(demoProject(), demo.noticed, demo.events)
  for (const lang of Object.keys(WV.words)) {
    WV.lang = lang
    const b = new WV.Board(demo.agents, demo.run, info)
    let balls = 0
    for (const e of demo.events) {
      const special = ['next', ''].includes(e.target) || e.who === 'git'
      assert.ok(special || b.L.parts.has(WV.partFor(b.L, e.target)), `${e.target} is no part of the board`)
      balls += b.apply(e, true).length
      assert.doesNotMatch(WV.eventLine(e, b.agents.get(e.who)), /\{|undefined|\b(act|line|role|lens)\.[a-z]/)
    }
    assert.ok(balls > 200)
    assert.ok(b.ticker.length > 20)
    assert.equal(b.count(false).done, demo.agents.length)
  }
})
