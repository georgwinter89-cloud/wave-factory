// Sorting: the heads of the list of tests, and the choice above the list of files.
import assert from 'node:assert/strict'
import test from 'node:test'
import { runOf, testOf } from './answers.mjs'
import { settle } from './browser.mjs'
import { serve } from './served.mjs'

const few = () => ({
  runs: [runOf()],
  tests: [
    testOf(1, { name: 'b::two', crate: 'cli', time: 300, runs: 4, reds: 0 }), testOf(2, { name: 'a::ten10', crate: 'core', time: 100, runs: 4, reds: 2 }),
    testOf(3, { name: 'a::ten9', crate: 'core', time: 200, runs: 1, reds: 2, outcome: 'failed' }), testOf(4, { name: 'c::one', crate: 'cli', time: 400, runs: 9, reds: 0, outcome: 'ignored' }),
  ],
})
async function tests(data = few(), options = {}) {
  const p = await serve({ say: { '/api/tests': () => data }, ...options })
  await p.show({ view: 'tests' })
  const [bar, list] = p.$('large-body').children, [heads, rows] = list.children
  const names = () => rows.children.map((r) => r.children[1].textContent)
  const by = (name) => p.find(heads, { at: 'head:' + name })
  return Object.assign(p, { bar, list, heads, rows, names, by, order: async (name) => { await p.click(by(name)); return names().map((n) => n[0] + n.slice(3)).join(' ') } })
}

test('every head sorts, a second click turns the order, and equal ones keep theirs', async () => {
  const p = await tests()
  // The red one is on top until somebody chooses; of equal ones the crate and the name count.
  assert.deepEqual(p.names(), ['a::ten9', 'b::two', 'a::ten10', 'c::one'])
  assert.equal(await p.order('test'), 'aten9 aten10 btwo cone', 'nine comes before ten')
  assert.equal(await p.order('test'), 'cone btwo aten10 aten9')
  assert.equal(await p.order('crate'), 'btwo cone aten10 aten9')
  assert.equal(await p.order('crate'), 'aten10 aten9 btwo cone', 'the crates turn, equal ones do not')
  assert.equal(await p.order('latest'), 'cone btwo aten9 aten10', 'the latest is on top')
  assert.equal(await p.order('latest'), 'aten10 aten9 btwo cone')
  assert.equal(await p.order('runs'), 'cone btwo aten10 aten9')
  assert.equal(await p.order('runs'), 'aten9 btwo aten10 cone')
  assert.equal(await p.order('reds'), 'aten10 aten9 btwo cone')
  assert.equal(await p.order('reds'), 'btwo cone aten10 aten9')
  assert.equal(await p.order('outcome'), 'aten9 btwo aten10 cone')
  assert.equal(await p.order('outcome'), 'cone btwo aten10 aten9')
})

test('the head that sorts says so, to the eye and to a reader', async () => {
  const p = await tests()
  const says = () => ['outcome', 'test', 'crate', 'latest', 'runs', 'reds'].map((n) => p.by(n).parent.attrs['aria-sort'])
  assert.deepEqual(says(), ['ascending', 'none', 'none', 'none', 'none', 'none'])
  await p.click(p.by('latest'))
  assert.deepEqual([says()[3], says()[0], p.by('latest').textContent.at(-1)], ['descending', 'none', '▼'])
  await p.click(p.by('latest'))
  assert.deepEqual([says()[3], p.by('latest').textContent.at(-1), /[▲▼]/.test(p.by('test').textContent)], ['ascending', '▲', false])
  assert.ok([...p.all(p.heads, {})].filter((e) => e.attrs['aria-sort']).every((e) => e.attrs.role === 'columnheader'))
})

test('the choice is kept, and what stands in the browser can be anything', async () => {
  const p = await tests()
  await p.click(p.by('runs'))
  await p.click(p.by('runs'))
  const kept = Object.fromEntries(p.store)
  const again = await tests(few(), { kept })
  assert.deepEqual(again.names(), ['a::ten9', 'b::two', 'a::ten10', 'c::one'])
  assert.equal(again.by('runs').parent.attrs['aria-sort'], 'ascending')
  const [place] = Object.keys(kept).filter((k) => k.includes('tests'))
  for (const bad of ['{', 'null', '{"by":"__proto__"}', '{"by":"price","turned":1}', '7']) {
    const other = await serve({ kept: { [place]: bad }, say: { '/api/tests': () => few() } }).catch((e) => e)
    assert.ok(!(other instanceof Error), bad)
    assert.equal(other.get('T.sort.by'), 'outcome')
  }
})

test('sorting keeps the filter and the chosen test, and the arrow keys follow the new order', async () => {
  const p = await tests()
  await p.type(p.find(p.bar, { at: 'crate' }), 'core')
  await p.click(p.rows.children[0])
  await p.click(p.by('test'))
  await p.click(p.by('test'))
  assert.deepEqual(p.names(), ['a::ten10', 'a::ten9'])
  const chosen = () => p.rows.children.filter((r) => r.classList.contains('on')).map((r) => r.children[1].textContent)
  assert.deepEqual(chosen(), ['a::ten9'])
  p.list.heard.keydown({ key: 'ArrowUp', preventDefault() {} })
  assert.deepEqual(chosen(), ['a::ten10'])
})

test('thousands of tests are sorted once for each choice, and the chosen one is in view', async () => {
  const p = await tests({ runs: [runOf()], tests: Array.from({ length: 20000 }, (_, i) => testOf(i, { time: i })) })
  await p.click(p.rows.children[0])
  p.get('globalThis.sortings = 0; { const sorted = WV.sorted; WV.sorted = (...a) => { sortings++; return sorted(...a) } }')
  await p.click(p.by('latest'))
  assert.equal(p.get('sortings'), 1)
  assert.ok(p.list.scrollTop > 19000 * 34)
  assert.ok(p.rows.children.some((r) => r.classList.contains('on')))
  p.list.heard.scroll()
  assert.equal(p.get('sortings'), 1, 'scrolling sorts nothing')
})

test('rows without a value stand last in both directions, in their order', async () => {
  const sorted = (await tests()).get('WV.sorted')
  const rows = [['a', null], ['b', 1], ['c', null], ['d', 2], ['e', 1]]
  const names = (down) => sorted(rows, (r) => r[1], down).map((r) => r[0]).join('')
  assert.deepEqual([names(false), names(true)], ['bedac', 'dbeac'])
})

const file = (path, over) => ({ path, added: 1, removed: 0, by: ['a0'], open: false, time: 5, ...over })
const FILES = { cut: false, files: [
  file('a/zoo.rs', { added: 5, time: 10, by: ['a2'] }), file('a/apple.rs', { added: 1, removed: 9, time: null }), file('b/mid.rs', { added: 5, time: 30 }), file('b/last10.rs', { time: 20, by: [] }), file('b/last9.rs', { time: 20 }),
] }
async function changes(options = {}) {
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') || q.get('id') ? { cut: false, changes: [] } : FILES) }, ...options })
  await p.show({ view: 'changes' })
  const list = p.$('large-body').children[0]
  const names = () => [...p.all(list, { cls: 'f' })].map((f) => f.textContent.match(/(\w+)\.rs/)[1]).join(' ')
  const choose = async (by) => { await p.type(p.find(list, { at: 'sort' }), by); return names() }
  return Object.assign(p, { list, names, choose, turn: async () => { await p.click(p.find(list, { at: 'turn' })); return names() } })
}

test('files are sorted by folder, name, lines, time and who changed them, in both directions', async () => {
  const p = await changes()
  assert.equal(p.names(), 'zoo apple mid last10 last9', 'as the server sends them')
  assert.equal(await p.turn(), 'last9 last10 mid apple zoo')
  assert.equal(await p.choose('name'), 'apple last9 last10 mid zoo')
  assert.equal(await p.turn(), 'zoo mid last10 last9 apple')
  assert.equal(await p.choose('lines'), 'apple zoo mid last10 last9')
  assert.equal(await p.turn(), 'last10 last9 zoo mid apple')
  assert.equal(await p.choose('time'), 'mid last10 last9 zoo apple', 'nobody knows when the last one changed')
  assert.equal(await p.turn(), 'zoo last10 last9 mid apple')
  assert.equal(await p.choose('who'), 'apple mid last9 zoo last10')
  assert.equal(await p.turn(), 'zoo apple mid last9 last10')
})

test('only by folder has headings; else each file names its folder', async () => {
  const p = await changes()
  const folders = () => [...p.all(p.list, {})].filter((e) => e.tagName === 'SMALL').map((e) => e.textContent)
  assert.ok(p.find(p.list, { text: 'a' }) && !folders().includes('a'))
  await p.choose('name')
  assert.deepEqual(folders().filter((f) => f === 'a' || f === 'b'), ['a', 'b', 'b', 'b', 'a'])
  assert.equal([...p.all(p.list, { text: 'a' })].filter((e) => e.tagName !== 'SMALL').length, 0)
})

test('the choice of the files is kept, and the shown file stays', async () => {
  const p = await changes()
  await p.show({ view: 'changes', file: 'b/mid.rs' })
  await p.choose('time')
  assert.match(p.find(p.list, { cls: 'on' }).textContent, /mid\.rs/)
  const again = await changes({ kept: Object.fromEntries(p.store) })
  assert.equal(again.names(), 'mid last10 last9 zoo apple')
  // Also the one that nobody chose: it was the first of the list.
  const first = await changes()
  await first.choose('name')
  assert.match(first.find(first.list, { cls: 'on' }).textContent, /zoo\.rs/)
})

test('in a live wave the list of files takes in a new answer', async () => {
  let now = FILES
  const p = await changes({ live: true, say: { '/api/changes': (q) => (q.get('file') || q.get('id') ? { cut: false, changes: [] } : now) } })
  await p.choose('name')
  now = { ...FILES, files: [...FILES.files, file('b/new.rs')] }
  p.streams[0].say('agents', p.agents.map((a) => ({ ...a, state: 'lost' })))
  p.frames(2, 500)
  await settle()
  await settle()
  assert.equal(p.names(), 'apple last9 last10 mid new zoo')
})
