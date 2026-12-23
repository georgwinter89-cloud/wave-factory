// The list of the wave's tests.
import assert from 'node:assert/strict'
import test from 'node:test'
import { runOf, testOf } from './answers.mjs'
import { serve } from './served.mjs'

const many = () => ({
  runs: [runOf(), runOf({ names: false, crate: 'cli', target: 'pages', exit: 101, passed: 7, failed: 2, start: 1900 }), runOf({ names: false, crate: 'cli', target: 'pages', start: 1800 })],
  tests: [
    ...Array.from({ length: 5000 }, (_, i) => testOf(i)),
    testOf(9000, { name: 'watch::waits', outcome: 'failed', message: 'left <script>1</script>', who: 'fix', reds: 2, runs: 6, last: [[2900, 'failed', 'fix'], [2800, 'ok', 'build']] }),
    testOf(9001, { name: 'was::red', reds: 1 }), testOf(9002, { name: 'not::run', outcome: 'ignored' }),
  ],
})
const opened = async (data = many()) => {
  const p = await serve({ say: { '/api/tests': () => data } })
  await p.show({ view: 'tests' })
  const [bar, list, side] = p.$('large-body').children
  const [, rows] = list.children
  return Object.assign(p, { bar, list, side, rows, names: () => rows.children.map((r) => r.children[1] && r.children[1].textContent), shown: () => bar.children.at(-1).textContent })
}

test('of five thousand tests only the rows in view are elements, the red ones first', async () => {
  const p = await opened()
  assert.equal(p.shown(), '5,004 of 5,004')
  assert.equal(p.rows.style.height, 5004 * 34 + 'px')
  assert.ok(p.rows.children.length < 60, String(p.rows.children.length))
  assert.match(p.names()[0], /^pages only counted: 7 green, 2 red/)
  assert.equal(p.names()[1], 'watch::waits')
  const before = p.rows.children.length
  p.list.scrollTop = 3000 * 34
  p.list.heard.scroll()
  assert.ok(p.rows.children.length <= before + 12)
  assert.ok(p.names().some((n) => n.includes('case_44')), 'the rows follow')
  assert.ok(p.rows.children.every((r) => Math.abs(parseInt(r.style.cssText.slice(4), 10) - p.list.scrollTop) < 2000))
})

test('the filters: red, once red, crate, agent, search', async () => {
  const p = await opened()
  await p.click(p.find(p.bar, { text: 'Only red' }))
  assert.equal(p.shown(), '2 of 5,004')
  await p.click(p.find(p.bar, { text: 'Was red once' }))
  assert.equal(p.names().length, 3)
  await p.click(p.find(p.bar, { text: 'All' }))
  await p.type(p.find(p.bar, { at: 'crate' }), 'cli')
  assert.equal(p.shown(), '1 of 5,004')
  await p.type(p.find(p.bar, { at: 'crate' }), '')
  await p.type(p.find(p.bar, { at: 'who' }), 'fix')
  assert.deepEqual(p.names(), ['watch::waits'])
  await p.type(p.find(p.bar, { at: 'who' }), '')
  await p.type(p.find(p.bar, { at: 'find' }), 'CASE_00')
  assert.equal(p.shown(), '100 of 5,004')
  await p.type(p.find(p.bar, { at: 'find' }), 'nothing like it')
  assert.match(p.rows.textContent, /No test fits this selection/)
})

test('a click shows why a test is red and its latest runs', async () => {
  const p = await opened()
  await p.click(p.rows.children[1])
  for (const w of ['watch::waits', 'left <script>1</script>', 'red', 'Fixer PA', 'Builder PA', 'ran 6×', 'red 2×']) assert.ok(p.side.textContent.includes(w), w)
  await p.click(p.rows.children[0])
  assert.match(p.side.textContent, /only counted: 7 green, 2 red.*ran 2×/)
  assert.ok(p.rows.children[0].classList.contains('on'))
  p.list.heard.keydown({ key: 'ArrowDown', preventDefault() {} })
  assert.match(p.side.textContent, /watch::waits/)
  await p.click(p.find(p.side, { text: 'See this agent’s changes' }))
  assert.equal(p.address(), '#replay=wf_1&open=changes&by=a2')
})

test('a wave without a test says so', async () => {
  const p = await opened({ runs: [], tests: [] })
  assert.match(p.rows.textContent, /No test of this wave was recorded/)
  assert.equal(p.side.textContent, '')
})
