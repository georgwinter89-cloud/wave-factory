// The file a test stands in: asked for when the test is chosen, shown with the test's lines marked, and never in the way of
// what is known without it.
import assert from 'node:assert/strict'
import test from 'node:test'
import { files, runOf, testOf } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { serve } from './served.mjs'

const lines = (n) => Array.from({ length: n }, (_, i) => `line ${i + 1}`).join('\n') + '\n'
const place = (over) => ({ path: 'crates/core/src/nested.rs', line: 40, end: 44, text: lines(60), cut: false, ...over })
const answer = (over, places = [place()]) => ({ files: places, commit: 'a81c3f0', exact: true, ...over })
const RED = { name: 'x::red', outcome: 'failed', time: 77, message: "thread 'x' panicked at src/nested.rs:42:9:\nleft" }

async function opened(say = () => answer(), options = {}) {
  const p = await serve({ say: {
    '/api/tests': () => ({ runs: [runOf()], tests: [testOf(1, RED), testOf(2), testOf(3), testOf(4)] }),
    '/api/testfile': (q) => say(q),
  }, ...options })
  await p.show({ view: 'tests' })
  const [, list, side] = p.$('large-body').children
  const rows = list.children[1], [detail, head, code] = side.children
  const marked = (cls) => [...p.all(code, { cls })].map((l) => l.textContent.trim())
  return Object.assign(p, {
    list, rows, side, detail, head, code, marked, choose: async (i) => { await p.click(rows.children[i]); await settle() },
    at: (k) => p.find(side, { at: k }), asks: () => p.asked.filter((a) => a.path === '/api/testfile').map((a) => a.query.get('name')),
  })
}

test('a click shows the file with its state, the lines of the test and the line of the failure', async () => {
  const p = await opened()
  assert.deepEqual(p.asks(), [], 'nothing is asked for before a test is chosen')
  assert.ok(!p.$('large-body').classList.contains('file'))
  await p.choose(0)
  const { query } = p.asked.find((a) => a.path === '/api/testfile')
  assert.deepEqual(['run', 'crate', 'target', 'name'].map((k) => query.get(k)), [p.run.id, testOf(1).crate, testOf(1).target, 'x::red'])
  assert.ok(p.$('large-body').classList.contains('file'))
  assert.match(p.head.textContent, /crates\/core\/src\/nested\.rs.*as of commit a81c3f0/)
  assert.deepEqual(p.marked('mine'), ['40line 40', '41line 41', '42line 42', '43line 43', '44line 44'])
  assert.deepEqual(p.marked('bad'), ['42line 42'])
  // Three lines above the test are in view; the first line of a file has none above it.
  assert.equal(p.code.scrollTop, 36 * 19)
  assert.ok(p.code.style.cssText.includes('--line:19px'))
  assert.match(p.detail.textContent, /x::red.*Why it is red/s)
  assert.ok(!p.head.textContent.includes('different'))
})

test('only the test or the whole file, and the choice holds for the next test', async () => {
  const p = await opened()
  await p.choose(0)
  assert.equal(p.code.children.length, 60)
  await p.click(p.at('much:false'))
  assert.deepEqual([p.code.children.length, p.code.scrollTop, p.at('much:false').attrs['aria-pressed']], [5, 0, 'true'])
  await p.choose(1)
  assert.equal(p.code.children.length, 5)
  await p.click(p.at('much:true'))
  assert.equal(p.code.children.length, 60)
})

test('the changes of this file are a click away, when the wave changed it', async () => {
  const p = await opened((q) => answer({}, [place({ path: q.get('name') === 'x::red' ? files.files[0].path : 'src/untouched.rs' })]))
  await p.choose(1)
  assert.ok(!p.at('file.changes'))
  await p.choose(0)
  await p.click(p.at('file.changes'))
  assert.deepEqual([p.get('A.open.view'), p.get('A.open.file')], ['changes', files.files[0].path])
})

test('a file that may have looked different, one that is cut off, and one without a line say so', async () => {
  let over = answer({ exact: false, commit: null }, [place({ cut: true })])
  const p = await opened(() => over)
  await p.choose(0)
  assert.ok(p.head.textContent.includes('may have looked different') && !p.head.textContent.includes('commit'))
  assert.ok(p.code.textContent.includes('The file is longer'))
  over = answer({}, [place({ line: null, end: null })])
  await p.choose(1)
  assert.deepEqual([p.marked('mine'), p.at('much:true'), p.code.scrollTop], [[], undefined, 0])
  over = answer({}, [place({ line: null, end: null, text: lines(400) })])
  await p.choose(2)
  assert.equal(p.code.scrollTop, 0)
  // Then the line that the failure names is the one to see.
  await p.choose(0)
  assert.deepEqual([p.marked('bad'), p.code.scrollTop], [['42line 42'], 38 * 19])
})

test('a file without the test’s line is whole, also after only the test was chosen', async () => {
  let over = answer()
  const p = await opened(() => over)
  await p.choose(0)
  await p.click(p.at('much:false'))
  assert.equal(p.code.children.length, 5)
  // One that does not know the line, and one whose text ends before it.
  for (const [i, line] of [[1, null], [2, 5000]]) {
    over = answer({}, [place({ line, end: line, text: lines(2000), cut: true })])
    await p.choose(i)
    assert.ok(p.code.textContent.includes('line 600') && !p.code.textContent.includes('line 601'))
    assert.ok(p.code.textContent.includes('The file is longer'))
    const more = [...p.all(p.code, { cls: 'rest' })]
    assert.equal(more.length, 1)
    await p.click(p.find(more[0], {}))
    assert.ok(p.code.textContent.includes('line 1600'))
  }
})

test('a test that ran again has its file asked for again', async () => {
  let time = 77
  const p = await opened(undefined, { live: true, say: { '/api/testfile': () => answer(), '/api/tests': () => ({ runs: [runOf()], tests: [testOf(1, { ...RED, time })] }) } })
  await p.choose(0)
  assert.equal(p.asks().length, 1)
  time = 99
  p.streams[0].say('agents', p.agents.map((a) => ({ ...a, state: 'lost' })))
  for (let i = 0; i < 4; i++) { p.frames(1, 500); await settle() }
  assert.equal(p.asks().length, 2)
})

test('while loading, without a file and after an error the rest of the column is there', async () => {
  let done
  let say = () => new Promise((d) => { done = d })
  const p = await opened(() => say())
  await p.choose(0)
  assert.match(p.detail.textContent, /x::red.*Why it is red/s)
  assert.match(p.head.textContent, /loading/i)
  assert.ok(p.code.classList.contains('hidden'))
  done(answer())
  await settle()
  await settle()
  assert.ok(p.code.textContent.includes('line 1') && !p.code.classList.contains('hidden'))
  for (const [status, says] of [[404, 'The file of this test was not found.'], [500, 'Try again']]) {
    say = () => reply(status)
    await p.choose(status === 404 ? 1 : 2)
    assert.ok(p.head.textContent.includes(says), p.head.textContent)
    assert.ok(p.detail.textContent.includes('lists::case') && p.code.textContent === '')
  }
})

test('of two quick clicks the last one counts, whichever answer comes first', async () => {
  const wait = new Map()
  const p = await opened((q) => new Promise((d) => wait.set(q.get('name'), () => d(answer({}, [place({ path: q.get('name') })])))))
  p.click(p.rows.children[1])
  p.click(p.rows.children[0])
  await settle()
  for (const name of ['x::red', ...[...wait.keys()].filter((n) => n !== 'x::red')]) if (wait.has(name)) { wait.get(name)(); await settle(); await settle() }
  assert.match(p.head.textContent, /^x::red/)
  assert.match(p.detail.textContent, /x::red/)
})

test('going through the list with the arrow keys asks only for the test it stops at', async () => {
  const p = await opened()
  await p.choose(0)
  const down = () => p.list.heard.keydown({ key: 'ArrowDown', preventDefault() {} })
  down()
  const early = p.later
  down()
  down()
  await settle()
  assert.deepEqual(p.asks(), ['x::red'])
  const last = p.rows.children[3].children[1].textContent
  assert.ok(p.detail.textContent.includes(last))
  assert.match(p.head.textContent, /loading/i)
  early()
  await settle()
  assert.equal(p.asks().length, 1, 'that one was only passed by')
  p.later()
  await settle()
  await settle()
  assert.deepEqual([p.asks().length, p.asks()[1]], [2, last])
  assert.ok(p.code.textContent.includes('line 40'))
  // A click asks at once, and a key pressed just before it changes nothing any more.
  p.list.heard.keydown({ key: 'ArrowUp', preventDefault() {} })
  const late = p.later
  await p.choose(0)
  late()
  await settle()
  assert.ok(p.code.textContent.includes('line 40') && p.marked('bad').length === 1)
})

test('several places that fit can be looked at one by one', async () => {
  const p = await opened(() => answer({}, [place({ path: 'a/x.rs' }), place({ path: 'b/x.rs', line: 2, end: 3 })]))
  await p.choose(0)
  assert.match(p.head.textContent, /one of these files.*a\/x\.rsb\/x\.rs/)
  assert.equal(p.marked('mine').length, 5)
  await p.click(p.at('place:1'))
  assert.deepEqual([p.marked('mine'), p.at('place:1').attrs['aria-pressed'], p.code.scrollTop], [['2line 2', '3line 3'], 'true', 0])
  await p.choose(1)
  assert.equal(p.at('place:0').attrs['aria-pressed'], 'true')
})

test('a long file comes in parts, the one with the test first', async () => {
  const p = await opened(() => answer({}, [place({ line: 5000, end: 5004, text: lines(20000) })]))
  await p.choose(0)
  assert.ok(p.code.children.length <= 603)
  assert.equal(p.marked('mine').length, 5)
  assert.ok(!p.code.textContent.includes('line 4799') && p.code.textContent.includes('line 4800'))
  await p.click(p.find(p.code.children[0], {}) || p.code.children[0])
  assert.ok(p.code.textContent.includes('line 4799'), 'above')
  const last = p.code.children.at(-1)
  await p.click(p.find(last, {}) || last)
  assert.ok(p.code.textContent.includes('line 5400'), 'below')
})

test('a failure marks the lines it names in this file, and no others', async () => {
  const p = await opened()
  const lines_ = (message, path) => [...p.get('failedLines')(message, path)]
  assert.deepEqual(lines_('at src/lib.rs:4:1\nand src/lib.rs:9', 'crates/core/src/lib.rs'), [4, 9])
  assert.deepEqual(lines_('at /home/x/notes/crates/core/src/lib.rs:4:1', 'crates/core/src/lib.rs'), [4])
  assert.deepEqual(lines_('at tests/lib.rs:4:1, mylib.rs:5, src/lib.rst:6', 'crates/core/src/lib.rs'), [])
  assert.deepEqual(lines_(null, 'a.rs'), [])
})

test('the way back closes the file, and the keyboard is on the test again', async () => {
  const p = await opened()
  await p.choose(0)
  await p.click(p.at('back'))
  assert.ok(!p.$('large-body').classList.contains('file'))
  assert.equal(p.head.textContent + p.code.textContent, '')
  assert.match(p.detail.textContent, /x::red/)
  assert.equal(p.get('document.activeElement'), p.rows.children[0])
  // Where the file lies over the list, the keyboard goes to the way back.
  p.list.offsetParent = null
  await p.choose(0)
  assert.equal(p.get('document.activeElement').dataset.k, 'back')
})

test('text of a file stays text', async () => {
  const bad = '<script>alert(1)</script>'
  const p = await opened(() => answer({}, [place({ path: bad, line: 1, end: 1, text: bad })]))
  await p.choose(0)
  assert.ok(p.code.textContent.includes(bad) && p.head.textContent.includes(bad))
  assert.ok(![...p.all(p.side, {})].some((e) => e.tagName === 'SCRIPT'))
})

test('in German, too', async () => {
  const p = await opened(() => answer({ exact: false }), { lang: 'de' })
  await p.choose(0)
  assert.match(p.side.textContent, /Zurück zur Liste.*Stand: Commit a81c3f0.*Nur der TestGanze Datei/s)
})
