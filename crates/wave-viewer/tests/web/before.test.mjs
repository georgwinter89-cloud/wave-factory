// The documents of a project before its first wave, and the moment in which that wave starts.
import assert from 'node:assert/strict'
import test from 'node:test'
import { files, noNotes, notes } from './answers.mjs'
import { settle } from './browser.mjs'
import { serve } from './served.mjs'

const NOTHING = { run: null, agents: [], events: [], locks: [], skipped: 0, notes: [], machine: null }
const doc = (over = {}) => (q) => ({ file: 'factory/DECISIONS.md', text: `# Decisions\n\n## ${q.get('run') ? 'With a wave' : 'One file'} (2026-01-02)\n\n- a\n`, changed: 1767600540000, missing: false, cut: false, ...over })

// The page of a project that no wave has run in, with a document open.
async function before(key, { say = {}, ...options } = {}) {
  const list = { runs: [] }
  const p = await serve({ live: true, say: { '/api/runs': () => list.runs, '/api/document': doc(), ...say }, ...options })
  p.streams[0].say('snapshot', NOTHING)
  p.asked.length = 0
  await p.show({ view: 'doc', key })
  const [, main, side] = p.$('large-body').children
  return Object.assign(p, { list, main: () => main.textContent, side: () => side.textContent, of: (path) => p.asked.filter((a) => a.path === path).map((a) => a.url) })
}

test('every document but the plan is there without a wave, and nobody is said to have read it', async () => {
  for (const [lang, none] of [['en', 'There is no wave here yet.'], ['de', 'Hier gibt es noch keine Welle.']]) {
    const p = await before('decisions', { lang })
    assert.match(p.main(), /One file/)
    assert.deepEqual(p.of('/api/document'), ['/api/document?key=decisions'])
    for (const key of ['agents', 'spec', 'contracts', 'open', 'try', 'reds', 'rules', 'upkeep']) {
      await p.show({ view: 'doc', key })
      assert.ok(p.main().includes('One file') && !p.main().includes(none), key)
      assert.equal(p.side(), '', key)
    }
    const asked = p.of('/api/document').length
    await p.show({ view: 'doc', key: 'wave' })
    assert.ok(p.main().endsWith(none), p.main())
    assert.equal(p.of('/api/document').length, asked, 'a plan is asked for of no wave')
    assert.deepEqual(p.of('/api/changes'), [])
  }
})

test('one that is missing says so', async () => {
  const p = await before('reds', { say: { '/api/document': doc({ file: 'factory/KNOWN-REDS.md', text: '', missing: true }) } })
  assert.match(p.main(), /factory\/KNOWN-REDS\.md does not exist in this project/)
})

test('after a click of the owner the text is asked for again', async () => {
  const p = await before('open', { say: { '/api/notes': (_, o) => (o.body ? notes({ changes: [{}] }) : notes()) } })
  assert.match(p.side(), /Your changes/)
  assert.ok(!p.side().includes('Who changed it'))
  assert.equal(p.of('/api/document').length, 1)
  await p.click(p.find(p.$('large-body'), { at: 'point:1:Titles get lost.=later' }))
  assert.deepEqual(p.of('/api/document'), Array(2).fill('/api/document?key=open'))
})

test('the first wave that starts takes the open page over', async () => {
  for (const event of ['snapshot', 'run']) {
    const p = await before('decisions', { say: { '/api/notes': () => noNotes(), '/api/changes': (q) => (q.get('file') ? { changes: [], cut: false } : files) } })
    assert.match(p.main(), /One file/)
    p.list.runs = [p.run]
    if (event === 'run') p.streams[0].say('run', p.run)
    else p.streams[0].say('snapshot', { ...NOTHING, run: p.run, agents: p.agents })
    p.frames(20)
    await settle()
    await settle()
    p.frames(20)
    await settle()
    assert.match(p.main(), /With a wave/, event)
    assert.equal(p.of('/api/document').at(-1), '/api/document?run=wf_1&key=decisions')
    assert.match(p.side(), /Who changed it.*Read by/)
  }
})
