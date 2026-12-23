import assert from 'node:assert/strict'
import test from 'node:test'
import { load, project, wave } from './common.mjs'

const WB = load()
const SIZES = [
  ...[1].map((lanes) => ({ size: 'small', lanes })),
  ...[1, 2, 3, 6, 7, 10].map((lanes) => ({ size: 'lean', lanes })),
  ...[1, 3, 4, 7, 10, 12].map((lanes) => ({ size: 'full', lanes })),
  { size: 'full', lanes: 3, own: ['privacy', 'speed', 'words'] },
]

function each(check) {
  for (const s of SIZES) {
    for (const devices of [0, 1, 3, 6]) {
      for (const full of [true, false]) {
        for (const state of [{ live: false }, { live: true, started: false }]) {
          const { run, agents } = wave({ ...s, ...state })
          const L = WB.layout(agents, run, project(devices, full), true)
          check(L, agents, run, `${JSON.stringify({ ...s, ...state })}, ${devices} devices, gate_b and release ${full}`)
        }
      }
    }
  }
}

const inside = (a, b) => a.x >= b.x - 0.01 && a.y >= b.y - 0.01 && a.x + a.w <= b.x + b.w + 0.01 && a.y + a.h <= b.y + b.h + 0.01
const apart = (a, b) => a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.y + a.h <= b.y + 0.01 || b.y + b.h <= a.y + 0.01

test('every part lies on the board, and no two parts overlap', () => {
  each((L, agents, run, what) => {
    const board = { x: 0, y: 0, w: WB.W, h: L.H }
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

test('every agent has a slot in its own rack', () => {
  each((L, agents, run, what) => {
    for (const a of agents) assert.equal(L.parts.get(L.slotOf.get(a.id)).rack, 'rack:' + a.lane, `${what}: ${a.role} ${a.lane}`)
  })
})

test('a small wave has no empty places', () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const L = WB.layout(agents.filter((a) => a.role !== 'fix'), run, project(0, false))
  assert.deepEqual([...L.racks[0].slots], ['slot:PA:build', 'slot:PA:check:all'])
  assert.ok(!L.parts.has('rack:IN') && !L.parts.has('g:B') && !L.parts.has('r:publish'))
})

test('a running wave shows the places its size will fill', () => {
  const slots = (size, lane) => {
    const { run } = wave({ size, lanes: 1, live: true, started: false, own: ['privacy'] })
    return [...WB.layout([], run, project()).parts.get('rack:' + lane).slots].map((s) => s.replace(`slot:${lane}:`, ''))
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
  const L = WB.layout([...agents, again], run, project())
  assert.equal(L.slotOf.get('again'), L.slotOf.get(agents[1].id))
  const board = { agents: new Map([...agents, again].map((a) => [a.id, a])), t: 9500 }
  assert.equal(WB.slotAgent(board, L.parts.get('slot:PA:check:all')).id, 'again')
  board.t = 5000
  assert.equal(WB.slotAgent(board, L.parts.get('slot:PA:check:all')).id, agents[1].id)
})

test('every trace is drawn at right angles and stays on the board', () => {
  each((L, agents, run, what) => {
    const targets = [...L.parts.values()].filter((p) => !['slot', 'locks', 'computer'].includes(p.type)).map((p) => p.id)
    const actors = ['desk', ...new Set(L.slotOf.values())]
    const routes = [
      ...actors.flatMap((a) => targets.filter((t) => t !== a).map((t) => [`${a} to ${t}`, WB.route(L, a, t)])),
      ...L.lanes.flatMap((id) => [['rail ' + id, WB.route(L, 'rail:' + id, '')], ['join ' + id, WB.route(L, `join:${id}>IN`, '')]]),
      ...L.skeleton.map((s) => [s.kind, s.pts]),
    ]
    for (const [name, pts] of routes) {
      assert.ok(pts && pts.length > 1, `${what}: no trace for ${name}`)
      pts.forEach(([x, y], i) => {
        assert.ok(x >= 0 && x <= WB.W && y >= 0 && y <= L.H, `${what}: ${name} leaves the board at ${x}, ${y}`)
        if (i) assert.ok(Math.abs(x - pts[i - 1][0]) < 5 || Math.abs(y - pts[i - 1][1]) < 5, `${what}: ${name} is crooked`)
      })
    }
  })
})
