import assert from 'node:assert/strict'
import test from 'node:test'
import { load, programs, project, wave } from './common.mjs'

const WV = load()
const SIZES = [
  ...[1].map((lanes) => ({ size: 'small', lanes })),
  ...[1, 2, 3, 6, 7, 10].map((lanes) => ({ size: 'lean', lanes })),
  ...[1, 3, 4, 7, 10, 12].map((lanes) => ({ size: 'full', lanes })),
  { size: 'full', lanes: 3, own: ['privacy', 'speed', 'words'] },
]

function each(check) {
  for (const s of SIZES) {
    for (const devices of [0, 1, 3, 6, 25]) {
      for (const full of [true, false]) {
        for (const state of [{ live: false }, { live: true, started: false }]) {
          for (const n of devices > 6 ? [0, 20] : [0, 1, 8, 20]) {
            const { run, agents } = wave({ ...s, ...state })
            const info = WV.withPrograms({ ...project(devices, full), programs: programs(n) }, [], [])
            const L = WV.layout(agents, run, info, true)
            check(L, agents, run, `${JSON.stringify({ ...s, ...state })}, ${devices} devices, ${n} programs, gate_b and release ${full}`)
          }
        }
      }
    }
  }
}

const inside = (a, b) => a.x >= b.x - 0.01 && a.y >= b.y - 0.01 && a.x + a.w <= b.x + b.w + 0.01 && a.y + a.h <= b.y + b.h + 0.01
const apart = (a, b) => a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01

test('every part lies on the board, and no two parts overlap', () => {
  each((L, agents, run, what) => {
    const board = { x: 0, y: 0, w: WV.W, h: L.H }
    const parts = [...L.parts.values()]
    for (const p of parts) assert.ok(inside(p, board), `${what}: ${p.id} is off the board`)
    const outer = parts.filter((p) => p.type !== 'slot')
    outer.forEach((a, i) => outer.slice(i + 1).forEach((b) => assert.ok(apart(a, b), `${what}: ${a.id} and ${b.id} overlap`)))
    for (const r of L.racks) {
      const slots = r.slots.map((id) => L.parts.get(id))
      for (const s of slots) {
        assert.ok(inside(s, r), `${what}: ${s.id} is outside its rack`)
        assert.ok(s.w > 20 && s.h > 10, `${what}: ${s.id} is only ${s.w} x ${s.h}`)
      }
      slots.forEach((a, i) => slots.slice(i + 1).forEach((b) => assert.ok(apart(a, b), `${what}: ${a.id} and ${b.id} overlap`)))
    }
  })
})

const hallOf = (L) => [...L.parts.values()].filter((p) => p.type === 'machine')
const bottomOf = (L) => L.y.gate + (L.integrator ? 242 : 330)

test('however many programs and devices there are, the hall ends above the board’s end, and each has a card or a place in a shared one', () => {
  each((L, agents, run, what) => {
    const hall = hallOf(L)
    for (const p of hall) assert.ok(p.k >= 0.5 && p.y + p.h <= bottomOf(L) + 0.01, `${what}: ${p.id} at ${p.k}`)
    const shown = (its) => its.flatMap((p) => p.holds || [p]).map((m) => m.key).sort()
    assert.deepEqual(shown(hall.filter((p) => p.program)), [...L.info.programs.map((p) => p.key)].sort(), what)
    const devices = hall.filter((p) => p.id.startsWith('m:dev'))
    assert.deepEqual(shown(devices), [...L.info.devices.map((d) => 'dev-' + d.name)].sort(), what)
    assert.ok(!hall.some((p) => p.holds && p.holds.length < 2), `${what}: a shared card holds one machine`)
    if (L.parts.has('m:devices')) assert.ok(L.info.programs.length < 2 || L.parts.has('m:apps'), `${what}: the devices share a card before the programs do`)
  })
})

const hall = (size, devices, n, events = []) => {
  const { run, agents } = wave({ size, lanes: 1 })
  return WV.layout(agents, run, WV.withPrograms({ ...project(devices), programs: programs(n) }, [], events), true)
}

test('devices share a card from the first one on that has no room, and no more of them than it takes', () => {
  // How many have a card each, without a program and beside the one that the programs share.
  for (const [size, n, fit] of [['small', 0, 10], ['small', 20, 9], ['full', 0, 16], ['full', 20, 15]]) {
    const full = hall(size, fit, n), more = hall(size, fit + 1, n), many = hall(size, 60, n)
    assert.equal(hallOf(full).filter((p) => p.id.startsWith('m:dev-')).length, fit, `${size}, ${n} programs`)
    assert.ok(!full.parts.has('m:devices'))
    // The shared card needs a place as well, and two of them make room for it.
    assert.deepEqual([...more.parts.get('m:devices').holds.map((m) => m.name)], ['device' + (fit - 1), 'device' + fit])
    assert.equal(many.parts.get('m:devices').holds.length, 60 - (fit - 1))
    for (const L of [full, more, many]) {
      const last = hallOf(L).at(-1)
      assert.ok(last.id === 'm:git' && last.y + last.h <= bottomOf(L) + 0.01 && last.k >= 0.5)
    }
  }
})

test('the devices that ran least share the card, and the order of the others stays', () => {
  const often = [55, 3, 17]
  const ran = (target, kind) => ({ kind, dir: 'out', target })
  // Tests that run on a device use it, too.
  const events = [...often.map((i) => ran('m:dev-device' + i, 'device')), ran('m:dev-device41', 'test'), { ...ran('m:dev-device59', 'device'), dir: 'back' }]
  const L = hall('small', 60, 0, events)
  const own = [...hallOf(L).filter((p) => p.id.startsWith('m:dev-')).map((p) => p.name)]
  assert.deepEqual(own, [0, 1, 2, 3, 4, 5, 17, 41, 55].map((i) => 'device' + i))
  const shared = L.parts.get('m:devices')
  assert.ok(!shared.holds.some((m) => own.includes(m.name)) && shared.holds.length + own.length === 60)
  assert.equal(WV.partFor(L, 'm:dev-device59'), 'm:devices')
  assert.equal(WV.partFor(L, 'm:dev-device55'), 'm:dev-device55')
  assert.ok(L.machines.includes('dev-device59'), 'it is counted for itself')
})

test('no trace to a machine runs through another part of the hall, nor along the lanes’ branches', () => {
  each((L, agents, run, what) => {
    const machines = [...L.parts.values()].filter((p) => p.type === 'machine')
    for (const from of ['desk', ...new Set(L.slotOf.values())].slice(0, 6)) {
      for (const m of machines) {
        const pts = WV.route(L, from, m.id)
        pts.slice(0, -1).forEach(([x, y], i) => {
          const [x2, y2] = pts[i + 1]
          for (const o of machines) {
            const crosses = Math.max(x, x2) > o.x + 0.01 && Math.min(x, x2) < o.x + o.w - 0.01 && Math.max(y, y2) > o.y + 0.01 && Math.min(y, y2) < o.y + o.h - 0.01
            assert.ok(!crosses, `${what}: ${from} to ${m.id} runs through ${o.id}`)
          }
        })
        // The way to the hall's channel, the last but one that lies level.
        const bus = pts[pts.length - 3][1]
        if (from !== 'desk') assert.ok(bus < L.y.rail, `${what}: ${m.id} at ${bus}, the branches at ${L.y.rail}`)
        else assert.ok(bus < L.parts.get('script').y, `${what}: ${m.id} at ${bus} runs through the wave script`)
      }
      if (from === 'desk') {
        const starts = machines.map((m) => WV.route(L, 'desk', m.id)[0][1]), desk = L.parts.get('desk')
        assert.ok(Math.max(...starts) < desk.y + desk.h && new Set(starts).size === machines.length, `${what}: each trace leaves the desk at its own place`)
      }
    }
  })
})

test('the programs that ran least share the card, and the order of the others stays', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const list = programs(20), often = [3, 17, 8]
  const events = often.flatMap((i) => Array.from({ length: 5 }, () => ({ kind: 'app', dir: 'out', target: 'm:app-program ' + i })))
  const L = WV.layout(agents, run, WV.withPrograms({ ...project(1), programs: list }, [], events), true)
  const own = [...L.parts.values()].filter((p) => p.program && !p.holds).map((p) => p.name)
  assert.ok(often.every((i) => own.includes('Program ' + i)), own.join())
  assert.deepEqual(own, list.map((p) => p.name).filter((n) => own.includes(n)))
  const shared = L.parts.get('m:apps')
  assert.equal(shared.holds.length + own.length, 20)
  assert.ok(!shared.holds.some((p) => own.includes(p.name)))
  const few = WV.layout(agents, run, WV.withPrograms({ ...project(1), programs: programs(8) }, [], []), true)
  assert.ok(!few.parts.has('m:apps'), 'eight fit')
})

test('the nine banks lie apart in their column, on every board', () => {
  each((L, agents, run, what) => {
    const banks = [...L.parts.values()].filter((p) => p.type === 'bank')
    assert.equal(banks.length, WV.BANKS.length)
    assert.deepEqual([banks[0].id, banks[1].id], ['b:agents', 'b:spec'])
    for (const b of banks) assert.ok(b.h >= 80 && b.y + b.h < L.H - 14, `${what}: ${b.id} is ${b.h} high and ends at ${b.y + b.h} of ${L.H}`)
  })
})

test('every agent has a slot in its own rack', () => {
  each((L, agents, run, what) => {
    for (const a of agents) assert.equal(L.parts.get(L.slotOf.get(a.id)).rack, 'rack:' + a.lane, `${what}: ${a.role} ${a.lane}`)
  })
})

test('a last fixer has a slot of its own behind the second looks, and a wave without one looks as before', () => {
  const { run, agents } = wave({ size: 'full', lanes: 2, live: true })
  const before = [...WV.layout(agents, run, project()).parts.get('rack:PA').slots]
  assert.ok(!before.includes('slot:PA:last'), 'not even while the wave runs')
  const last = { ...agents.find((a) => a.lane === 'PA' && a.role === 'fix'), id: 'last', label: 'fix PA last', last_fixer: true }
  const L = WV.layout([...agents, last], run, project())
  assert.deepEqual([...L.parts.get('rack:PA').slots], [...before, 'slot:PA:last'])
  assert.deepEqual([...L.parts.get('rack:HT').slots].filter((s) => s.endsWith('last')), [])
  const slot = L.parts.get('slot:PA:last'), first = L.parts.get('slot:PA:fix')
  assert.deepEqual([[...slot.agents], slot.role, slot.lens, first.agents.length], [['last'], 'fix', '', 1])
  for (const [lang, title, other] of [['en', 'Last fixer', 'Fixer'], ['de', 'Letzter Nachbesserer', 'Nachbesserer']]) {
    WV.lang = lang
    assert.deepEqual([WV.slotTitle(slot), WV.slotTitle(first)], [title, other])
    assert.deepEqual([last, agents.find((a) => a.id === first.agents[0])].map(WV.agentName), [title + ' PA', other + ' PA'])
  }
  WV.lang = 'en'
})

test('a small wave has no empty places', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const L = WV.layout(agents.filter((a) => a.role !== 'fix'), run, project(0, false))
  assert.deepEqual([...L.racks[0].slots], ['slot:PA:build', 'slot:PA:check:all'])
  assert.ok(!L.parts.has('rack:IN') && !L.parts.has('g:B') && !L.parts.has('r:publish'))
})

test('a running wave shows the places its size will fill', () => {
  const slots = (size, lane) => {
    const { run } = wave({ size, lanes: 1, live: true, started: false, own: ['privacy'] })
    return [...WV.layout([], run, project()).parts.get('rack:' + lane).slots].map((s) => s.replace(`slot:${lane}:`, ''))
  }
  assert.deepEqual(slots('lean', 'PA'), ['build', 'check:all'])
  assert.deepEqual(slots('lean', 'IN'), ['scope', 'integrate', 'branch', 'post:check:post'])
  assert.deepEqual(slots('full', 'IN'), ['scope', 'scout', 'integrate', 'check:correctness', 'check:safety', 'check:tests',
    'check:upkeep', 'branch', 'post:check:wiring', 'post:check:integration'])
  assert.deepEqual(slots('full', 'PA'), ['scout', 'build', 'check:correctness', 'check:safety', 'check:tests', 'check:upkeep', 'check:privacy'])
})

test('a repeat takes the place of the one that was cut off', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const again = { ...agents[1], id: 'again', retry: true, start: 9000 }
  const L = WV.layout([...agents, again], run, project())
  assert.equal(L.slotOf.get('again'), L.slotOf.get(agents[1].id))
  const board = { agents: new Map([...agents, again].map((a) => [a.id, a])), t: 9500 }
  assert.equal(WV.slotAgent(board, L.parts.get('slot:PA:check:all')).id, 'again')
  board.t = 5000
  assert.equal(WV.slotAgent(board, L.parts.get('slot:PA:check:all')).id, agents[1].id)
})

test('every trace is drawn at right angles and stays on the board', () => {
  each((L, agents, run, what) => {
    const targets = [...L.parts.values()].filter((p) => !['slot', 'locks', 'computer'].includes(p.type)).map((p) => p.id)
    const actors = ['desk', ...new Set(L.slotOf.values())]
    const writers = ['desk', ...L.racks.map((r) => r.id)]
    const routes = [
      ...actors.flatMap((a) => targets.filter((t) => t !== a).map((t) => [`${a} to ${t}`, WV.route(L, a, t)])),
      ...L.lanes.flatMap((id) => [['rail ' + id, WV.route(L, 'rail:' + id, '')], ['join ' + id, WV.route(L, `join:${id}>IN`, '')]]),
      ...L.skeleton.map((s) => [s.kind, s.pts]),
      ...writers.flatMap((a) => writers.filter((b) => b !== a).map((b) => [`message ${a} to ${b}`, WV.talkRoute(L, a, b)])),
    ]
    for (const [name, pts] of routes) {
      assert.ok(pts && pts.length > 1, `${what}: no trace for ${name}`)
      pts.forEach(([x, y], i) => {
        assert.ok(x >= 0 && x <= WV.W && y >= 0 && y <= L.H, `${what}: ${name} leaves the board at ${x}, ${y}`)
        if (i) assert.ok(Math.abs(x - pts[i - 1][0]) < 5 || Math.abs(y - pts[i - 1][1]) < 5, `${what}: ${name} is crooked`)
      })
    }
  })
})

test('the card of the messages lies below the lanes, on every board, and takes no place from them', () => {
  each((L, agents, run, what) => {
    const card = L.parts.get('talk'), lanes = L.racks.filter((r) => !r.integ)
    assert.ok(lanes.every((r) => r.y + r.h < card.y), `${what}: the card at ${card.y}`)
    // The lanes fill their band as before: 530 high, or 400 where one stands alone.
    const room = L.lanes.length > 1 || L.integrator ? 530 : 400
    assert.equal(Math.round(Math.max(...lanes.map((r) => r.y + r.h)) - Math.min(...lanes.map((r) => r.y))), room, what)
    for (const r of WV.regions(L)) assert.ok(apart(card, r), `${what}: the card reaches into ${r.word}`)
    // A message runs over the card, and none runs through a lane's rack.
    for (const a of ['desk', ...L.racks.map((r) => r.id)]) {
      const pts = WV.route(L, a, 'talk')
      pts.slice(0, -1).forEach(([x, y], i) => {
        const [x2, y2] = pts[i + 1]
        for (const r of lanes) {
          const crosses = Math.max(x, x2) > r.x + 0.01 && Math.min(x, x2) < r.x + r.w - 0.01 && Math.max(y, y2) > r.y + 0.01 && Math.min(y, y2) < r.y + r.h - 0.01
          assert.ok(!crosses, `${what}: a message of ${a} runs through ${r.id}`)
        }
      })
    }
  })
})
