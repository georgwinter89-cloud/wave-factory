// The list of the wave's tests.
import assert from 'node:assert/strict'
import test from 'node:test'
import { runOf, testOf } from './answers.mjs'
import { settle } from './browser.mjs'
import { read } from './common.mjs'
import { serve } from './served.mjs'

const many = () => ({
  runs: [runOf(), runOf({ names: false, crate: 'cli', target: 'pages', exit: 101, passed: 7, failed: 2, start: 1900 }), runOf({ names: false, crate: 'cli', target: 'pages', start: 1800 })],
  tests: [
    ...Array.from({ length: 5000 }, (_, i) => testOf(i)),
    testOf(9000, { name: 'watch::waits', outcome: 'failed', message: 'left <script>1</script>', agent: 'a2', who: 'fix', reds: 2, runs: 6, last: [[2900, 'failed', 'fix', 'a2'], [2800, 'ok', 'build', 'a0']] }),
    testOf(9001, { name: 'was::red', reds: 1 }), testOf(9002, { name: 'not::run', outcome: 'ignored' }),
  ],
})
const opened = async (data = many(), over = {}) => {
  const p = await serve({ over, say: { '/api/tests': () => data } })
  await p.show({ view: 'tests' })
  const [bar, list, side] = p.$('large-body').children
  const [, rows] = list.children
  return Object.assign(p, { bar, list, side, rows, names: () => rows.children.map((r) => r.children[1] && r.children[1].textContent), shown: () => bar.children.at(-1).textContent })
}

test('of five thousand tests only the rows in view are elements, the red ones first', async () => {
  const p = await opened()
  assert.equal(p.shown(), '5,004 of 5,004')
  assert.equal(p.rows.style.height, 5004 * 34 + 'px')
  // The style sheet makes the rows as high as they are apart.
  assert.ok(p.list.style.cssText.includes('--row:34px') && /\.test \{[^}]* height: var\(--row\)/.test(read('style.css')))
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

test('a filter of one wave does not hide the tests of the next one', async () => {
  const of = (q) => (q.get('run') === 'wf_1' ? many() : { runs: [], tests: [testOf(1, { crate: 'core', outcome: 'failed' })] })
  const p = await serve({ live: true, say: { '/api/tests': of } })
  await p.show({ view: 'tests' })
  const [bar, list] = p.$('large-body').children
  const count = () => bar.children.at(-1).textContent
  await p.type(p.find(bar, { at: 'crate' }), 'cli')
  await p.type(p.find(bar, { at: 'find' }), 'pages')
  list.scrollTop = 200
  p.frames(10)
  assert.equal(count(), '1 of 5,004', 'the filters hold while the wave stays the same')
  p.streams[0].say('run', { ...p.run, id: 'wf_2' })
  p.frames(10)
  await settle()
  p.frames(10)
  assert.deepEqual([count(), p.find(bar, { at: 'crate' }).value, p.find(bar, { at: 'find' }).value, list.scrollTop], ['1 of 1', '', '', 0])
  // Also without a filter, another wave's list begins at its top.
  list.scrollTop = 100
  p.streams[0].say('run', { ...p.run, id: 'wf_3' })
  p.frames(10)
  await settle()
  p.frames(10)
  assert.equal(list.scrollTop, 0)
})

test('the arrow keys go through more tests than are in view, and the keyboard goes with them', async () => {
  const p = await opened()
  p.list.clientHeight = 500
  await p.click(p.rows.children[0])
  p.rows.children[0].focus()
  const active = () => p.get('document.activeElement')
  const step = (key, n) => {
    for (let i = 0; i < n; i++) {
      assert.ok(p.list.contains(active()), 'the list still hears the keys')
      p.list.heard.keydown({ key, preventDefault() {} })
    }
  }
  const at = () => parseInt(active().style.cssText.slice(4), 10)
  step('ArrowDown', 60)
  assert.deepEqual([active().dataset.k === p.get('T.chosen'), active().classList.contains('on'), at()], [true, true, 60 * 34])
  assert.ok(p.list.scrollTop > 0 && at() + 34 <= p.list.scrollTop + 500, 'the chosen row is in view')
  step('ArrowUp', 40)
  assert.equal(at(), 20 * 34)
  assert.ok(at() >= p.list.scrollTop, 'also on the way up')
})

test('another selection begins at its top', async () => {
  const p = await opened()
  p.list.scrollTop = 3000 * 34
  p.list.heard.scroll()
  await p.click(p.find(p.bar, { text: 'Only red' }))
  assert.equal(p.list.scrollTop, 0)
})

test('an agent’s tests are also those it ran before somebody else did', async () => {
  const tests = [testOf(1), testOf(2, { name: 'both', agent: 'a2', who: 'fix', last: [[2900, 'ok', 'fix', 'a2'], [2800, 'failed', 'check', 'a1']] })]
  const p = await opened({ runs: [runOf({ agent: 'a1', who: 'check' })], tests })
  await p.type(p.find(p.bar, { at: 'who' }), 'check')
  assert.deepEqual(p.names(), ['both'])
})

test('of two agents with one label the one that ran the test is named', async () => {
  // As when an agent is started again: a0 and a2 share the label, and the last one of a label is a2.
  const run = { agent: 'a0', who: 'fix' }
  const tests = [testOf(1, { ...run, last: [[2900, 'ok', 'fix', 'a0'], [2800, 'ok', 'fix', 'a2']] })]
  const p = await opened({ runs: [runOf({ ...run, names: false, target: 'pages', exit: 101, failed: 1 })], tests }, { agent: { label: 'fix' } })
  for (const [row, latest] of [[0, ['Builder PA']], [1, ['Builder PA', 'Fixer PA']]]) {
    assert.match(p.rows.children[row].textContent, /Builder PA/)
    await p.click(p.rows.children[row])
    assert.deepEqual([...p.all(p.side, { cls: 'run' })].map((r) => r.textContent.match(/(Builder|Fixer) PA/)[0]), latest)
  }
  await p.click(p.find(p.side, { text: 'See this agent’s changes' }))
  assert.equal(p.address(), '#replay=wf_1&open=changes&by=a0')
})

test('a program that crashed is red although none of its tests is, until a run gets further', async () => {
  // As a stack overflow or the memory limit ends it: libtest has no result for the test that ran.
  const crashed = runOf({ exit: 134, passed: 1, failed: 0, ignored: 0 })
  const good = runOf({ start: 1700, passed: 2, ignored: 0 })
  const tests = [testOf(1, { name: 'a_good', runs: 1 })]
  const p = await opened({ runs: [crashed], tests })
  const info = () => p.text('large-info')
  assert.deepEqual(p.names(), ['nested ended early with exit code 134: crashed or stopped', 'a_good'])
  assert.match(p.rows.children[0].textContent, /^red/)
  assert.match(info(), /^1 red1 green/)
  await p.click(p.find(p.bar, { text: 'Only red' }))
  assert.equal(p.names().length, 1)
  await p.click(p.rows.children[0])
  assert.match(p.side.textContent, /ended early with exit code 134/)
  // Also when a test had failed before the end, and as the memory limit ends it.
  const killed = await opened({ runs: [runOf({ exit: 137, passed: 1, failed: 1 })], tests: [testOf(1, { outcome: 'failed' })] })
  assert.match(killed.names()[0], /^nested ended early with exit code 137/)

  const later = await opened({ runs: [crashed, good], tests })
  assert.deepEqual(later.names(), ['nested ran to its end: 2 green, 0 red', 'a_good'])
  await later.click(later.find(later.bar, { text: 'Only red' }))
  assert.match(later.rows.textContent, /No test fits this selection/)
  await later.click(later.find(later.bar, { text: 'Was red once' }))
  assert.match(later.rows.textContent, /^greennested.*2 · red 1×$/)
  // A run of single tests starts the program too, and finds none of them in it, or one that never was the trouble.
  const [five, none, one, six] = [{ exit: 134, passed: 5 }, { start: 1700, passed: 0 }, { start: 1800, passed: 1 }, { start: 1900, passed: 6 }]
    .map((over) => runOf({ ignored: 0, ...over }))
  const still = await opened({ runs: [five, none, one], tests })
  assert.deepEqual(still.names(), ['nested ended early with exit code 134: crashed or stopped', 'a_good'])
  assert.match(still.text('large-info'), /^1 red1 green/)
  await still.click(still.find(still.bar, { text: 'Only red' }))
  assert.equal(still.names().length, 1)
  const whole = await opened({ runs: [five, none, six, runOf({ start: 2000, passed: 0, ignored: 0 })], tests })
  assert.deepEqual(whole.names(), ['nested ran to its end: 6 green, 0 red', 'a_good'])
  // A crash behind the last test: the whole program has no more tests than it told of then. A selection proves nothing.
  for (const [over, green] of [[{ passed: 5, whole: true }, true], [{ passed: 5 }, false], [{ passed: 0, whole: true }, false]]) {
    const again = await opened({ runs: [five, runOf({ start: 1900, ignored: 0, ...over })], tests })
    assert.match(again.names()[0], green ? /ran to its end: 5 green/ : /ended early with exit code 134/)
  }
  const nothing = await opened({ runs: [runOf({ exit: 134, passed: 0, ignored: 0 }), runOf({ start: 1900, passed: 0, ignored: 0, whole: true })], tests })
  assert.match(nothing.names()[0], /ended early with exit code 134/)
  // Tests that failed one by one say all there is to say.
  const failed = await opened({ runs: [runOf({ exit: 101, passed: 1, failed: 1 })], tests: [testOf(1, { outcome: 'failed' })] })
  assert.equal(failed.names().length, 1)
})

test('of runs without names the newest one counts, in whatever order they come', async () => {
  const run = (over) => runOf({ names: false, target: 'pages', ...over })
  const p = await opened({ runs: [run({ start: 1800, passed: 9 }), run({ start: 1900, exit: 101, passed: 7, failed: 2 }), run({ start: 1700, passed: 8 })], tests: [] })
  assert.match(p.rows.textContent, /^redpages only counted: 7 green, 2 red.*3 · red 1×$/)
})

test('a run that only counted its tests is made up for by the next green one, also when it got through a crash itself', async () => {
  const counted = (over) => runOf({ names: false, ignored: 0, ...over })
  const first = async (...runs) => (await opened({ runs, tests: [] })).names()[0]
  assert.match(await first(counted({ start: 1800, exit: 101, passed: 7, failed: 2 }), counted({ start: 1900, passed: 1 })), /only counted: 1 green, 0 red/)
  // The red one got through what had crashed, so nothing but itself is open then.
  assert.match(await first(
    runOf({ start: 1700, exit: 134, passed: 5, ignored: 0, complete: false, total: 10 }),
    counted({ start: 1800, exit: 101, passed: 9, failed: 1, complete: true, total: 10, whole: true }),
    counted({ start: 1900, passed: 1, complete: true, total: 1 }),
  ), /only counted: 1 green, 0 red/)
})

test('a run that says whether it is complete makes up for a crash only when it is, and only a later one', async () => {
  const crashed = runOf({ exit: 134, passed: 5, ignored: 0, complete: false, total: 48, running: [] })
  const after = (over) => runOf({ start: 1900, ignored: 0, whole: true, passed: 3, running: [], ...over })
  const tests = [testOf(1, { name: 'a_good', runs: 1 })]
  const first = async (...runs) => { const p = await opened({ runs, tests }); return p.names()[0] }
  // Tests may have been taken out since: a whole and complete run needs no comparison.
  assert.match(await first(crashed, after({ complete: true })), /^nested ran to its end: 3 green/)
  assert.match(await first(crashed, after({ complete: false, passed: 9 })), /ended early/, 'more tests, but not all of them')
  assert.match(await first(crashed, after({ complete: true, whole: false, passed: 1 })), /ended early/, 'one chosen test is no proof for the others')
  assert.match(await first(crashed, after({ complete: true, whole: false, passed: 6 })), /ended early/, 'further than the crash, but 42 were never seen')
  assert.match(await first(crashed, after({ complete: true, whole: false, passed: 48 })), /ran to its end/)
  assert.match(await first({ ...crashed, total: 1, passed: 0 }, after({ complete: true, whole: false, passed: 1 })), /ran to its end/, 'the one that crashed, once more')
  assert.match(await first(crashed, after({ complete: true, start: 1400 })), /ended early/, 'it came before the crash')
  // A quiet run names no tests, neither the one that crashed nor the one that got through.
  const quiet = { names: false, passed: null, failed: null, ignored: null }
  assert.match(await first({ ...crashed, ...quiet }, after({ complete: true, whole: false, passed: 1 })), /^nested ended early/)
  assert.match(await first({ ...crashed, ...quiet }, after({ complete: true, names: false })), /^nested only counted: 3 green/)
  // Nobody knows it: the comparison.
  assert.match(await first(crashed, after({ complete: null })), /ended early/)
  assert.match(await first(crashed, after({ complete: null, passed: 5 })), /ran to its end: 5 green/)
})

test('once a crash is made up for, a red test is red by its own name and no longer by its program', async () => {
  const run = (start, over) => runOf({ start, ignored: 0, complete: true, total: 1, running: [], ...over })
  const crashed = run(1000, { exit: 134, passed: 5, complete: false, total: 10 })
  const red = testOf(1, { name: 'late', outcome: 'failed' }), green = testOf(1, { name: 'late', reds: 1 })
  const names = async (runs, t) => { const p = await opened({ runs, tests: [t] }); return p.rows.children.map((r) => r.children[0].textContent + ' ' + r.children[1].textContent) }
  const whole = run(2000, { passed: 10, total: 10, whole: true }), one = run(3000, { exit: 101, passed: 0, failed: 1 }), again = run(4000, { passed: 1 })
  assert.deepEqual(await names([crashed, whole, one], red), ['red late', 'green nested ran to its end: 10 green, 0 red'])
  assert.deepEqual(await names([again, one, whole, crashed], green), ['green nested ran to its end: 10 green, 0 red', 'green late'])
  // The run that got through may have a red test itself: it reached its end.
  const mixed = run(2000, { exit: 101, passed: 9, failed: 1, total: 10, whole: true })
  assert.deepEqual(await names([crashed, mixed], red), ['red late', 'green nested ran to its end: 9 green, 1 red'])
  assert.deepEqual(await names([crashed, mixed, again], green), ['green nested ran to its end: 9 green, 1 red', 'green late'])
  // Only another crash makes the program red again, and it has to be made up for by itself.
  const second = run(5000, { exit: 134, passed: 0, complete: false })
  assert.match((await names([crashed, whole, one, second], green))[0], /^red nested ended early/)
  assert.deepEqual(await names([crashed, whole, second, run(6000, { passed: 1 })], green), ['green nested ran to its end: 1 green, 0 red', 'green late'])
  // A red run that only counts its tests stays red, and is made up for like a crash.
  const counted = run(2000, { exit: 101, passed: 9, failed: 1, total: 10, whole: true, names: false })
  assert.match((await names([crashed, counted], green))[0], /^red nested only counted: 9 green, 1 red/)
  assert.match((await names([crashed, counted, run(3000, { passed: 10, total: 10, whole: true })], green))[0], /^green nested ran to its end: 10 green/)
})

test('a program that a test ended with exit code 0 is red, and says how many tests have a result', async () => {
  const left = (over) => runOf({ exit: 0, passed: 5, ignored: 0, complete: false, total: 48, running: ['nested::quits'], ...over })
  const tests = [testOf(1, { name: 'a_good', runs: 1 })]
  for (const names of [true, false]) {
    const p = await opened({ runs: [left({ names })], tests })
    assert.deepEqual(p.names(), ['nested ended early with exit code 0: crashed or stopped · 5 of 48 tests have a result · running then: nested::quits', 'a_good'])
    assert.match(p.text('large-info'), /^1 red1 green/)
  }
  // It makes up for nothing, not even for a crash that got less far.
  const p = await opened({ runs: [runOf({ start: 1000, exit: 134, passed: 1 }), left({ whole: true })], tests })
  assert.match(p.names()[0], /ended early with exit code 0/)
  const good = await opened({ runs: [left(), runOf({ start: 1900, passed: 48, ignored: 0, complete: true, total: 48 })], tests })
  assert.match(good.names()[0], /ran to its end: 48 green/)
  const some = await opened({ runs: [left(), runOf({ start: 1900, exit: 101, passed: 40, failed: 1, ignored: 0, whole: true, complete: false, total: 48 })], tests })
  assert.match(some.names()[0], /ended early with exit code 0/, 'further, but not to its end')
  // Red tests stand for themselves, and a server from before says nothing.
  assert.deepEqual((await opened({ runs: [left({ exit: 101, failed: 1 })], tests })).names(), ['a_good'])
  assert.deepEqual((await opened({ runs: [left({ complete: undefined })], tests })).names(), ['a_good'])
})

test('the test that ran when its program ended is named', async () => {
  const crash = (running) => ({ runs: [runOf({ exit: 134, passed: 1, ignored: 0, running })], tests: [] })
  const p = await opened(crash(['nested::deep']))
  assert.equal(p.names()[0], 'nested ended early with exit code 134: crashed or stopped · running then: nested::deep')
  await p.click(p.rows.children[0])
  assert.match(p.side.textContent, /running then: nested::deep/)
  assert.match((await opened(crash(['a', 'b', 'c', 'd', 'e']))).names()[0], /running then: a, b, c and 2 more$/)
  for (const nobody of [[], undefined]) assert.match((await opened(crash(nobody))).names()[0], /crashed or stopped$/)
})

test('without a test the page says why: a project without protection writes none down, and a button leads to it', async () => {
  const none = (over) => ({ runs: [], tests: [], ...over })
  const p = await opened(none({ protected: false }))
  assert.match(p.rows.textContent, /^Only protected projects write down their tests.*share one memory limit.*To the protected projects$/)
  p.get("S.tab = 'project'")
  await p.click(p.find(p.rows, { at: 'protect' }))
  await settle()
  assert.deepEqual([p.get('A.open.view'), p.get('S.tab')], ['settings', 'machine'])
  assert.match(p.text(), /Protected projects/)
  for (const over of [{ protected: true }, { protected: null }, {}]) assert.equal((await opened(none(over))).rows.textContent, 'No test of this wave was recorded.')
  assert.equal((await opened({ ...many(), protected: false })).shown(), '5,004 of 5,004', 'a list with rows stays')
})
