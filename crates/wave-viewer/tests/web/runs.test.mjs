// The list of waves at the top: live it names the wave on the board, in a replay the replayed one.
import assert from 'node:assert/strict'
import test from 'node:test'
import { open, settle } from './browser.mjs'
import { project, wave } from './common.mjs'

const runOf = (id, live = false) => ({ ...wave({ size: 'small', lanes: 1, live }).run, id, wave: id, status: live ? 'running' : 'completed' })
const snapshot = (run) => ({ run, agents: wave({ size: 'small', lanes: 1 }).agents, events: [], locks: [], skipped: 0, notes: [] })

// A server whose waves the test changes, the newest first. With `hold` set the list of waves waits until `release` is called.
function server(...ids) {
  const s = { ids, hold: false, release: () => {} }
  s.answer = (url) => {
    if (url === '/api/info') return project()
    if (url === '/api/runs') {
      const runs = s.ids.map((id) => runOf(id))
      return s.hold ? new Promise((done) => { s.release = () => done(runs) }) : runs
    }
    if (url.startsWith('/api/replay')) return { ...snapshot(runOf(url.match(/run=([^&]*)/)[1])), from: 1000, to: 9000 }
  }
  return s
}

const pick = (p) => p.$('run-pick')
// What the list says, what its title says once the head is drawn, and what is on the board.
const said = (p) => {
  p.frames(1, 500)
  const chosen = pick(p).children.find((o) => o.value === pick(p).value)
  assert.ok(!chosen || pick(p).attrs.title === chosen.textContent, `the title says ${pick(p).attrs.title}`)
  return [pick(p).value, p.get('A.board && A.board.run && A.board.run.id')]
}
const choose = async (p, id) => { pick(p).value = id; pick(p).onchange(); await settle(); await settle() }

test('a wave that begins while the page is open is named in the list', async () => {
  const s = server('wf_2', 'wf_1')
  const p = await open(s.answer)
  p.streams[0].say('snapshot', snapshot(runOf('wf_2')))
  assert.deepEqual(said(p), ['wf_2', 'wf_2'])
  s.ids.unshift('wf_3')
  s.hold = true
  p.streams[0].say('run', runOf('wf_3', true))
  assert.deepEqual(said(p), ['wf_3', 'wf_3'], 'also before the list was read again')
  s.release()
  await settle()
  assert.deepEqual(said(p), ['wf_3', 'wf_3'])
  assert.deepEqual(pick(p).children.map((o) => o.value), ['wf_3', 'wf_2', 'wf_1'], 'each stands there once')
  p.$('lang-de').onclick()
  assert.deepEqual(said(p), ['wf_3', 'wf_3'])
})

test('a stream that begins anew with another wave changes the list', async () => {
  const s = server('wf_2', 'wf_1')
  const p = await open(s.answer)
  // The list knows both waves already, so it is not read again.
  p.streams[0].say('snapshot', snapshot(runOf('wf_1')))
  assert.deepEqual(said(p), ['wf_1', 'wf_1'])
  p.streams[0].say('snapshot', snapshot(runOf('wf_2')))
  assert.deepEqual(said(p), ['wf_2', 'wf_2'])
  p.streams[0].say('snapshot', snapshot(runOf('wf_1')))
  p.$('mode-replay').onclick()
  await settle()
  assert.deepEqual(said(p), ['wf_1', 'wf_1'], 'the button opens the wave that the list names')
})

test('back from the replay of an earlier wave the list names the live one', async () => {
  const s = server('wf_2', 'wf_1')
  const p = await open(s.answer)
  p.streams[0].say('snapshot', snapshot(runOf('wf_2')))
  await choose(p, 'wf_1')
  assert.deepEqual(said(p), ['wf_1', 'wf_1'])
  p.$('mode-live').onclick()
  await settle()
  p.streams[1].say('snapshot', snapshot(runOf('wf_2')))
  assert.deepEqual(said(p), ['wf_2', 'wf_2'])
  // An address that opened a replay first has no live wave to go back to.
  const q = await open(s.answer, { hash: '#replay=wf_1' })
  assert.deepEqual(said(q), ['wf_1', 'wf_1'])
  q.$('mode-live').onclick()
  await settle()
  q.streams[0].say('snapshot', snapshot(runOf('wf_2')))
  assert.deepEqual(said(q), ['wf_2', 'wf_2'])
})

test('a wave that begins during a replay changes neither the list nor the board', async () => {
  const s = server('wf_2', 'wf_1')
  const p = await open(s.answer)
  p.streams[0].say('snapshot', snapshot(runOf('wf_2')))
  s.hold = true
  p.streams[0].say('run', runOf('wf_3', true))
  await choose(p, 'wf_1')
  s.ids.unshift('wf_3')
  s.release()
  await settle()
  p.streams[0].say('run', runOf('wf_3', true))
  assert.deepEqual(said(p), ['wf_1', 'wf_1'])
  s.hold = false
  await p.get('loadRuns()')
  assert.deepEqual([said(p), pick(p).children.length], [['wf_1', 'wf_1'], 3])
  assert.equal(p.address(), '#replay=wf_1')
})

test('a choice opens its replay, also when the list is read again at that moment', async () => {
  for (const readBefore of [true, false]) {
    const s = server('wf_3', 'wf_2', 'wf_1')
    const p = await open(s.answer)
    p.streams[0].say('snapshot', snapshot(runOf('wf_3')))
    s.hold = true
    p.get('loadRuns()')
    // The browser has the choice, and the page hears of it only next.
    pick(p).value = 'wf_1'
    if (readBefore) { s.release(); await settle() }
    pick(p).onchange()
    if (!readBefore) s.release()
    await settle()
    await settle()
    assert.deepEqual(said(p), ['wf_1', 'wf_1'], `read before the page heard: ${readBefore}`)
    // And that choice is over when the page is live again.
    p.$('mode-live').onclick()
    p.streams.at(-1).say('snapshot', snapshot(runOf('wf_3')))
    assert.deepEqual(said(p), ['wf_3', 'wf_3'])
  }
})

test('with no wave, or one that the server’s list does not have, nothing breaks', async () => {
  const s = server()
  const p = await open(s.answer)
  p.streams[0].say('snapshot', { ...snapshot(null), agents: [] })
  assert.deepEqual([said(p), pick(p).disabled], [['', null], true])
  p.streams[0].say('snapshot', snapshot(runOf('wf_1', true)))
  await settle()
  assert.deepEqual([said(p), pick(p).disabled, p.$('mode-replay').disabled], [['wf_1', 'wf_1'], false, false])
  p.$('mode-replay').onclick()
  await settle()
  await p.get('loadRuns()')
  assert.deepEqual(said(p), ['wf_1', 'wf_1'], 'and its replay stays in the list')
})
