// The locks of a wave that is over: worked out from its runs, and the same on the card, at the device and in the panel.
import assert from 'node:assert/strict'
import test from 'node:test'
import { canvas, fixture, load, project, wave } from './common.mjs'
import { serve } from './served.mjs'

const WV = load()
const say = (key, args = {}) => ({ key, args })
const event = (t, who, dir, over) => ({ t, who, dir, kind: 'test', target: 'g:A', say: say('act.gate'), detail: '', size: 1, call: 'c1', ...over })
const gate = (t, step, over = {}) => event(t, 'gate', step === 'start' ? 'out' : 'back', { call: 'gate-a/' + step, over: step === 'end', ...over })
const hold = { kind: 'device', target: 'm:dev-device0', say: say('act.device', { name: 'device0' }) }
const rerun = { target: 'g:reds', say: say('act.reds_rerun') }
// The runs in short: whose lock, who, from, to, and whether the end is known.
const runs = (events) => JSON.parse(JSON.stringify(WV.lockRuns(events).map((r) => [r.id, r.who, r.from, r.to, r.ends])))

test('a gate holds its lock as long as its record says, for whoever called it', () => {
  assert.deepEqual(runs([
    event(1100, 'a0', 'out'), gate(1200, 'start'), gate(1500, 'step0'), gate(1800, 'end'), event(1810, 'a0', 'back'),
  ]), [['gate', 'a0', 1200, 1800, true]], 'the call waited until 1200')
  assert.deepEqual(runs([event(1100, 'a0', 'out'), event(1810, 'a0', 'back')]), [], 'a call without a record never got it')
  assert.deepEqual(runs([gate(1200, 'start'), gate(1800, 'end')]), [['gate', '', 1200, 1800, true]])
})

test('of several who called a gate, the one whose call lies around its record had it', () => {
  const call = (t, who, dir) => event(t, who, dir)
  assert.deepEqual(runs([
    // The second was refused before the first one's gate began, and the third while it ran.
    call(1000, 'a0', 'out'), call(1100, 'a1', 'out'), call(1150, 'a1', 'back'), gate(1200, 'start'), call(1300, 'a2', 'out'),
    call(1400, 'a2', 'back'), gate(1500, 'end'), call(1510, 'a0', 'back'),
  ]), [['gate', 'a0', 1200, 1500, true]])
  // Both waited. The one that had the lock first was answered first, also when its answer came only after the next gate had begun.
  const next = (t, step) => gate(t, step, { call: 'gate-a-2/' + step })
  assert.deepEqual(runs([
    call(1000, 'a0', 'out'), call(1100, 'a1', 'out'), gate(1200, 'start'), gate(1500, 'end'), next(1501, 'start'), call(1510, 'a0', 'back'),
    next(1800, 'end'), call(1810, 'a1', 'back'),
  ]), [['gate', 'a0', 1200, 1500, true], ['gate', 'a1', 1501, 1800, true]])
  // The one that called later had the lock first.
  assert.deepEqual(runs([
    call(1000, 'a0', 'out'), call(1100, 'a1', 'out'), gate(1200, 'start'), gate(1500, 'end'), call(1510, 'a1', 'back'), next(1520, 'start'),
    next(1800, 'end'), call(1810, 'a0', 'back'),
  ]), [['gate', 'a1', 1200, 1500, true], ['gate', 'a0', 1520, 1800, true]])
  // The second gave up while the first one's gate ran.
  assert.deepEqual(runs([
    call(1000, 'a0', 'out'), call(1100, 'a1', 'out'), gate(1200, 'start'), call(1300, 'a1', 'back'), gate(1500, 'end'), call(1510, 'a0', 'back'),
  ]), [['gate', 'a0', 1200, 1500, true]])
  // Both gates ran in the background, and no wait for them was over: each caller had one of them.
  const started = (t, who) => [event(t, who, 'out', { bg: true }), event(t + 1, who, 'back', { bg: true })]
  assert.deepEqual(runs([
    ...started(1000, 'a0'), ...started(1100, 'a1'), gate(1200, 'start'), gate(1500, 'end'), next(1501, 'start'), next(1800, 'end'),
  ]), [['gate', 'a0', 1200, 1500, true], ['gate', 'a1', 1501, 1800, true]])
})

test('a gate that was killed is not held for ever', () => {
  const events = [gate(1200, 'start'), gate(1500, 'step0'), event(2000, 'a0', 'out', rerun), event(2500, 'a0', 'back', rerun)]
  const all = WV.lockRuns(events), at = (t) => WV.lockAt(all, 'gate', t).state
  assert.deepEqual([1100, 1300, 1600, 2100, 2600].map(at), ['free', 'held', 'unknown', 'held', 'free'])
  assert.deepEqual(runs([event(1100, 'a0', 'out'), gate(1200, 'start'), gate(1500, 'step0'), event(1510, 'a0', 'back')]),
    [['gate', 'a0', 1200, 1500, false]], 'whoever called it is still named')
})

test('running red tests again takes the gate’s lock too, after whoever had it', () => {
  const call = (t, who, dir) => event(t, who, dir, rerun)
  assert.deepEqual(runs([
    gate(1000, 'start'), call(1100, 'a0', 'out'), call(1200, 'a1', 'out'), gate(1500, 'end'), call(1700, 'a1', 'back'), call(1900, 'a0', 'back'),
  ]), [['gate', '', 1000, 1500, true], ['gate', 'a1', 1500, 1700, true], ['gate', 'a0', 1700, 1900, true]])
})

test('a call that waited in vain for the gate’s lock never held it', () => {
  assert.deepEqual(runs([gate(1000, 'start'), event(1100, 'a0', 'out', rerun), event(1300, 'a0', 'back', rerun), gate(1500, 'end')]),
    [['gate', '', 1000, 1500, true]])
})

test('a device is held from the call to its answer, and in the background until the wait for it is over', () => {
  assert.deepEqual(runs([event(1100, 'a0', 'out', hold), event(1400, 'a0', 'back', hold)]), [['dev-device0', 'a0', 1100, 1400, true]])
  const wait = { kind: 'wait', target: '', say: say('act.waits'), call: 'c2', awaits: 'c1' }
  const start = [event(1100, 'a0', 'out', { ...hold, bg: true }), event(1101, 'a0', 'back', { ...hold, bg: true })]
  assert.deepEqual(runs([...start, event(1400, 'a0', 'back', wait), event(1600, 'a0', 'back', { ...wait, over: true })]), [['dev-device0', 'a0', 1100, 1600, true]])
  assert.deepEqual(runs([...start, event(1300, 'a0', 'back', wait)]), [['dev-device0', 'a0', 1100, 1300, false]])
  assert.deepEqual(runs([...start, event(1300, 'a1', 'back', { ...wait, over: true }), event(1350, 'a0', 'back', wait)]),
    [['dev-device0', 'a0', 1100, 1350, false]], 'the wait of another agent ends nothing')
})

test('a hold is known by the device, whatever runs under it and whoever wrote the script', () => {
  const tests = { ...hold, target: 'm:tests' }
  const held = [['dev-device0', 'a0', 1100, 1400, true]]
  assert.deepEqual(runs([event(1100, 'a0', 'out', hold), event(1100, 'a0', 'out', tests), event(1400, 'a0', 'back', hold), event(1400, 'a0', 'back', tests)]), held)
  const script = { ...hold, say: say('act.own_script', { work: hold.say }) }
  assert.deepEqual(runs([event(1100, 'a0', 'out', script), event(1400, 'a0', 'back', script)]), held)
  // Red tests that run again on a device take both locks.
  const both = { ...hold, target: 'g:reds' }
  assert.deepEqual(runs([event(1100, 'a0', 'out', hold), event(1100, 'a0', 'out', both), event(1400, 'a0', 'back', hold), event(1400, 'a0', 'back', both)]),
    [...held, ['gate', 'a0', 1100, 1400, true]])
})

test('a wait ends the same background run on the machines and in the locks, on all its parts', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const at = { bg: true, call: 'c1' }, tests = { target: 'm:tests', say: say('act.test_all'), bg: true, call: 'c2' }
  const wait = (t, call, awaits) => event(t, 'a0', 'back', { kind: 'wait', target: '', say: say('act.waits'), call, awaits, over: true })
  const events = [
    // Under the device, tests run as well.
    event(1100, 'a0', 'out', { ...hold, ...at }), event(1100, 'a0', 'out', { ...hold, ...at, target: 'm:compiler' }),
    event(1101, 'a0', 'back', { ...hold, ...at }), event(1101, 'a0', 'back', { ...hold, ...at, target: 'm:compiler' }),
    event(1200, 'a0', 'out', tests), event(1201, 'a0', 'back', tests), wait(1400, 'c3', 'c2'), wait(1600, 'c4', 'c1'),
  ]
  for (const [t, device, bench] of [[1300, 1, 1], [1500, 1, 0], [1700, 0, 0]]) {
    const b = new WV.Board(agents, run, project())
    for (const e of events) if (e.t <= t) b.apply(e, false)
    b.t = t
    b.lockRuns = WV.lockRuns(events)
    assert.deepEqual(['dev-device0', 'compiler', 'tests'].map((k) => b.busy(k).length), [device, device, bench], `${t}`)
    assert.equal(b.locks().find((l) => l.id === 'dev-device0').state, device ? 'held' : 'free', `${t}`)
  }
})

// The page does not guess: the run that began first can be the first to end, and only the server knows which one a wait names.
test('a wait ends the run that it names, also when a newer one goes on', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const at = { bg: true, call: 'c1' }, tests = { target: 'm:tests', say: say('act.test_all'), bg: true, call: 'c2' }
  const wait = (t, dir, call, awaits, over) => event(t, 'a0', dir, { kind: 'wait', target: '', say: say('act.waits'), call, awaits, ...over })
  const events = [
    event(1100, 'a0', 'out', { ...hold, ...at }), event(1101, 'a0', 'back', { ...hold, ...at }),
    event(1200, 'a0', 'out', tests), event(1201, 'a0', 'back', tests),
    // Its time is up, and then the run is over.
    wait(1300, 'out', 'c3', 'c1'), wait(1400, 'back', 'c3', 'c1'), wait(1500, 'out', 'c4', 'c1'), wait(1600, 'back', 'c4', 'c1', { over: true }),
    wait(1700, 'out', 'c5', 'c2'), wait(1800, 'back', 'c5', 'c2', { over: true }),
  ]
  for (const [t, device, bench, waited] of [[1250, 1, 1, ''], [1350, 1, 1, 'a0/c1'], [1450, 1, 1, ''], [1650, 0, 1, ''], [1750, 0, 1, 'a0/c2'], [1850, 0, 0, '']]) {
    const b = new WV.Board(agents, run, project())
    for (const e of events) if (e.t <= t) b.apply(e, false)
    b.t = t
    b.lockRuns = WV.lockRuns(events)
    assert.deepEqual(['dev-device0', 'tests'].map((k) => b.busy(k).length), [device, bench], `${t}`)
    assert.equal(b.locks().find((l) => l.id === 'dev-device0').state, device ? 'held' : 'free', `${t}`)
    assert.deepEqual(['a0/c1', 'a0/c2'].filter((key) => b.waitedFor(key, { who: 'a0' })), waited ? [waited] : [], `${t}`)
  }
  assert.deepEqual(runs(events), [['dev-device0', 'a0', 1100, 1600, true]])
})

test('a run with two parts is one run, also when it is the newer one', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const at = { bg: true, call: 'c1' }, tests = { target: 'm:tests', say: say('act.test_all'), bg: true, call: 'c2' }
  const wait = (t, call, awaits) => event(t, 'a0', 'back', { kind: 'wait', target: '', say: say('act.waits'), call, awaits, over: true })
  const events = [
    event(1100, 'a0', 'out', { ...hold, ...at }), event(1101, 'a0', 'back', { ...hold, ...at }),
    event(1200, 'a0', 'out', tests), event(1200, 'a0', 'out', { ...tests, target: 'm:compiler' }),
    event(1201, 'a0', 'back', tests), event(1201, 'a0', 'back', { ...tests, target: 'm:compiler' }), wait(1400, 'c3', 'c2'), wait(1600, 'c4', 'c1'),
  ]
  const b = new WV.Board(agents, run, project())
  for (const e of events) b.apply(e, false)
  b.t = 1700
  b.lockRuns = WV.lockRuns(events)
  assert.deepEqual(['dev-device0', 'compiler', 'tests'].map((k) => b.busy(k).length), [0, 0, 0])
  assert.equal(b.locks().find((l) => l.id === 'dev-device0').state, 'free')
})

test('card, device and panel say the same at every moment of a replay, in both languages', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const events = [
    gate(1200, 'start'), gate(1800, 'end'), event(2000, 'a0', 'out', hold), event(2600, 'a0', 'back', hold),
    gate(3000, 'start', { call: 'gate-a-2/start' }), gate(3300, 'step0', { call: 'gate-a-2/step0' }),
  ]
  const p = await serve({ say: { '/api/replay': () => ({ run, agents, events, from: 1000, to: 5000, skipped: 0, notes: [] }) } })
  const drawn = (id) => {
    const c = canvas()
    p.get('WV').drawLocks(c.ctx, p.get("A.board.L.parts.get('locks')"), p.get('A.board'))
    const texts = c.texts.map((x) => x.t)
    return texts[texts.indexOf(id) + 1]
  }
  for (const [lang, words] of [['en', ['Gate', 'free', 'held', 'unknown']], ['de', ['Tor', 'frei', 'belegt', 'unbekannt']]]) {
    p.$('lang-' + lang).onclick()
    const [name, ...states] = words, [free, held, unknown] = states
    for (const [t, ofGate, ofDevice] of [
      [1100, free, free], [1500, held, free], [1900, free, free], [2100, free, held], [2700, free, free], [3100, held, free], [3900, unknown, free],
      [2100, free, held],
    ]) {
      p.get(`seek(${t})`)
      p.get("setFocus({ type: 'part', id: 'locks' })")
      const said = p.text('panel')
      for (const [lock, state] of [[name, ofGate], ['device0', ofDevice]]) {
        assert.ok(drawn(lock).startsWith(state), `${t}: ${lock} is ${drawn(lock)}`)
        assert.ok(said.includes(`${lock} · ${state}`), `${t}: ${said}`)
      }
      assert.ok(said.includes(p.get("WV.t('lock.replay')")))
    }
    // From when to when, of the runs until now.
    p.get('seek(3900)')
    const said = p.text('panel'), clock = (t) => p.get(`WV.clock(${t})`)
    assert.ok(said.includes(p.get(`WV.t('lock.was', { from: '${clock(1200)}', to: '${clock(1800)}' })`)), said)
    assert.ok(said.includes(p.get(`WV.t('lock.was', { from: '${clock(2000)}', to: '${clock(2600)}' }) + ' · ' + WV.shortWho(A.board, 'a0')`)), said)
    assert.ok(said.includes(p.get(`WV.t('lock.was_open', { from: '${clock(3000)}', to: '${clock(3300)}' })`)), said)
  }
})

test('the demo’s runs show its locks as well', () => {
  const demo = fixture('demo.json')
  const seen = runs(demo.events)
  assert.deepEqual([...new Set(seen.map((r) => r[0]))].sort(), ['dev-pi', 'gate'])
  for (const [id, who, from, to, ends] of seen) assert.ok(who && from < to && ends, `${id} ${who}`)
})
