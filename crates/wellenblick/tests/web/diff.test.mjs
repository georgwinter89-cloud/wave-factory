// The diff reader, and the view of what the wave changed.
import assert from 'node:assert/strict'
import test from 'node:test'
import { PATCH, change, files } from './answers.mjs'
import { settle } from './browser.mjs'
import { load } from './common.mjs'
import { serve } from './served.mjs'

const WB = load()
const read = (patch) => JSON.parse(JSON.stringify(WB.readDiff(patch))).map((r) => [r.look, r.n, r.text])

test('a diff is read into rows with their line numbers', () => {
  assert.deepEqual(read(PATCH), [
    ['hunk', 0, '@@ -39,3 +39,4 @@ fn level_of'], ['same', 39, 'fn level_of(line: &str) -> usize {'], ['del', 40, '    indent / 2'],
    ['add', 40, '    let mut indent = 0;'], ['add', 41, '    indent / 4'], ['same', 42, '}'],
  ])
})

test('lines that look like a diff’s own are told apart', () => {
  // A removed `-- x` and an added `++ y` look like the names of files.
  assert.deepEqual(read('--- a/x\n+++ b/x\n@@ -1 +1 @@\n--- x\n+++ y\n'), [['hunk', 0, '@@ -1 +1 @@'], ['del', 1, '-- x'], ['add', 1, '++ y']])
  assert.deepEqual(read('@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+a\n').map((r) => r[0]), ['hunk', 'del', 'note', 'add'])
  // An empty line that lost its space, and a second file in one patch.
  assert.deepEqual(read('@@ -1,2 +1,2 @@\n\n a\ndiff --git a/y b/y\nindex 1..2\n--- a/y\n+++ b/y\n@@ -5 +5,0 @@\n-b\n').map((r) => r.slice(0, 2)),
    [['hunk', 0], ['same', 1], ['same', 2], ['hunk', 0], ['del', 5]])
  assert.deepEqual(read('new file mode 100644\nBinary files differ\n').map((r) => r[0]), ['note', 'note'])
  assert.deepEqual(read('@@@ -1,2 -1,2 +1,3 @@@\n++x\n').map((r) => r[0]), ['note', 'note'])
  assert.deepEqual(read('@@ -1,9 +1,9 @@\n a').map((r) => r[0]), ['hunk', 'same'], 'cut off in the middle')
  assert.deepEqual(read(''), [])
})

test('the files of the wave, each with its lines and its agents', async () => {
  const p = await serve()
  await p.show({ view: 'changes', file: '', by: '' })
  const rows = [...p.all(p.$('large-body'), { cls: 'f' })]
  assert.equal(rows.length, 3)
  assert.match(rows[0].textContent, /^nested\.rs\+96 −4Builder PAFixer PA$/)
  assert.match(rows[1].textContent, /not committed yet/)
  assert.ok(rows[0].classList.contains('on'), 'the first is open')
  assert.match(p.text('large-info'), /3 files\+100−4/)
  assert.ok(p.text().includes('Read lists in lists') && p.text().includes('a81c3f0') && p.text().includes('+     indent / 4'))
  await p.click(p.find(p.$('large-body'), { at: 'crates/core/src/a b&c.rs' }))
  const last = p.asked.at(-1)
  assert.equal(last.query.get('file'), 'crates/core/src/a b&c.rs')
  assert.ok(!last.url.includes('+'), 'a space is no plus')
  await p.click(p.find(rows[0], { text: 'Fixer PA' }))
  assert.deepEqual([p.isOpen(), p.get('A.focus.id')], [false, 'a2'])
})

test('one agent’s changes alone, and a file it only read', async () => {
  const p = await serve()
  await p.show({ view: 'changes', file: '', by: 'a2' })
  assert.equal([...p.all(p.$('large-body'), { cls: 'f' })].length, 1)
  assert.deepEqual([p.asked.at(-1).query.get('id'), p.asked.at(-1).query.get('file')], ['a2', null])
  await p.show({ view: 'changes', file: '/x/wt/crates/core/src/nested.rs:41', by: 'a2' })
  assert.deepEqual([p.asked.at(-1).query.get('id'), p.asked.at(-1).query.get('file')], ['a2', 'crates/core/src/nested.rs'])
  await p.show({ view: 'changes', file: 'src/other.rs', by: 'a2' })
  assert.match(p.text(), /src\/other\.rs was not changed in this selection/)
  await p.click(p.find(p.$('large-body'), { text: 'Show all' }))
  assert.equal([...p.all(p.$('large-body'), { cls: 'f' })].length, 3)
})

test('commits of the desk and ones nobody can be named for have words of their own, and are chosen like an agent’s', async () => {
  const of = (path, by) => ({ path, added: 1, removed: 0, by, open: false })
  const list = { cut: false, files: [of('a.md', ['a0', 'desk']), of('b.md', ['']), of('c.md', ['a2'])] }
  const made = (q) => ({ changes: [q.get('id') === '' ? change({ agent: null, who: '' }) : change({ agent: null, who: 'desk' })], cut: false })
  const opened = async (lang) => {
    const p = await serve({ lang, say: { '/api/changes': (q) => (q.has('file') || q.has('id') ? made(q) : list) } })
    await p.show({ view: 'changes', file: '', by: '' })
    const body = p.$('large-body')
    return Object.assign(p, { rows: () => [...p.all(body, { cls: 'f' })].map((f) => f.textContent.replace(/\+.*−\d+/, ' ')), choose: (by) => p.type(p.find(body, { at: 'by' }), by), main: () => body.children[1].textContent, by: () => p.find(body, { at: 'by' }) })
  }
  const p = await opened('en')
  assert.deepEqual(p.rows(), ['a.md Builder PADesk', 'b.md Not known who', 'c.md Fixer PA'])
  assert.deepEqual(p.by().children.map((o) => [o.value, o.textContent]), [['', 'By everyone'], ['a0', 'Builder PA'], ['desk', 'Desk'], ['nobody', 'Not known who'], ['a2', 'Fixer PA']])
  await p.choose('desk')
  assert.deepEqual(p.rows(), ['a.md Builder PADesk'])
  assert.deepEqual([p.asked.at(-1).query.get('id'), p.asked.at(-1).query.has('file')], ['desk', false])
  assert.match(p.text(), /Only commits of the desk, made outside the lanes\./)
  assert.match(p.main(), /^.*Desk.*Read lists in lists/)
  await p.choose('nobody')
  assert.deepEqual(p.rows(), ['b.md Not known who'])
  assert.equal(p.asked.at(-1).query.get('id'), '', 'the server knows them by the empty name')
  assert.match(p.text(), /Only commits of which nobody can say who made them\./)
  assert.match(p.main(), /Not known who.*Read lists in lists/)
  assert.match(p.address(), /by=nobody/, 'the address keeps the choice')
  await p.choose('')
  assert.equal(p.rows().length, 3)
  // Sorted by who, they stand where their words belong.
  await p.type(p.find(p.$('large-body'), { at: 'sort' }), 'who')
  assert.deepEqual(p.rows().map((r) => r.slice(0, 4)), ['a.md', 'c.md', 'b.md'])
  const de = await opened('de')
  assert.match(de.rows()[1], /Nicht bekannt, wer/)
})

test('an agent that changed nothing stands in the choice when its changes are asked for', async () => {
  const p = await serve()
  await p.show({ view: 'changes', file: '', by: 'a1' })
  const by = p.find(p.$('large-body'), { at: 'by' })
  assert.equal(by.value, 'a1')
  assert.equal(by.children.find((o) => o.value === 'a1').textContent, 'Checker All-round PA')
  assert.equal([...p.all(p.$('large-body'), { cls: 'f' })].length, 0)
})

test('a change without lines, a cut one, and a very long one', async () => {
  const long = '@@ -0,0 +1,900 @@\n' + '+x\n'.repeat(900)
  let changes = [change({ patch: null }), change({ patch: long, cut: true }), change({ agent: null, who: 'desk', commit: null, patch: '@@ -1 +1 @@\n-<script>a</script>\n+b\n' })]
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') ? { changes, cut: true } : { ...files, cut: true }) } })
  await p.show({ view: 'changes', file: '', by: '' })
  for (const w of ['a binary file', 'the rest is left out', 'more changes than can be shown', 'more files than this list', 'Desk', '<script>a</script>']) assert.ok(p.text().includes(w), w)
  assert.equal([...p.all(p.$('large-body'), { cls: 'add' })].length, 200)
  await p.click(p.find(p.$('large-body'), { text: 'show 701 more' }))
  assert.equal([...p.all(p.$('large-body'), { cls: 'add' })].length, 901)
  changes = []
  await p.show({ view: 'changes', file: 'factory/DECISIONS.md', by: '' })
  assert.match(p.text(), /Nothing was changed/)
})

test('a slow answer does not replace the file chosen after it', async () => {
  const waits = new Map()
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') ? new Promise((done) => waits.set(q.get('file'), done)) : files) } })
  const [first, second] = files.files.map((f) => f.path)
  await p.show({ view: 'changes', file: first, by: '' })
  await p.show({ view: 'changes', file: second, by: '' })
  waits.get(second)({ changes: [change({ subject: 'the second' })], cut: false })
  await settle()
  await settle()
  waits.get(first)({ changes: [change({ subject: 'the first' })], cut: false })
  await settle()
  await settle()
  assert.ok(p.text().includes('the second') && !p.text().includes('the first'))
})

test('files of the same name in several folders are told apart, by a click and by an agent’s path', async () => {
  const of = (path) => ({ path, added: 1, removed: 0, by: ['a0'], open: false })
  const list = { files: ['Cargo.toml', 'README.md', 'core/Cargo.toml', 'crates/core/Cargo.toml', 'docs/README.md'].map(of), cut: false }
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') || q.get('id') ? { changes: [change()], cut: false } : list) } })
  const shown = () => p.asked.at(-1).query.get('file')
  await p.show({ view: 'changes', file: '', by: '' })
  for (const { path } of list.files.slice(1)) {
    await p.click(p.find(p.$('large-body'), { at: path }))
    assert.equal(shown(), path)
    assert.ok(p.find(p.$('large-body'), { cls: 'path', text: path }), path)
  }
  for (const [said, path] of [['/x/wt/crates/core/Cargo.toml:3', 'crates/core/Cargo.toml'], ['/x/wt/Cargo.toml', 'Cargo.toml'], ['/x/wt/docs/README.md', 'docs/README.md']]) {
    await p.show({ view: 'changes', file: said, by: '' })
    assert.equal(shown(), path)
  }
})

test('a file the wave did not change is not mistaken for another one of its name', async () => {
  const of = (path, by) => ({ path, added: 1, removed: 0, by: [by], open: false })
  const list = { files: [of('Cargo.toml', 'a0'), of('README.md', 'a0'), of('crates/core/Cargo.toml', 'a2')], cut: false }
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') || q.get('id') ? { changes: [change()], cut: false } : list) } })
  for (const [file, by] of [
    ['crates/core/Cargo.toml', 'a0'], ['wt/002-x-PA/crates/core/Cargo.toml', 'a0'], ['crates/cli/Cargo.toml', ''],
    ['wt/002-x-PA/crates/cli/Cargo.toml:4', ''], ['docs/README.md', ''], ['/x/wt/myREADME.md', ''],
  ]) {
    const before = p.asked.length
    await p.show({ view: 'changes', file, by })
    assert.ok(p.text().includes(file + ' was not changed in this selection'), file)
    assert.deepEqual(p.asked.slice(before).map((a) => a.query.get('file')).filter(Boolean), [], file)
  }
  // Below the home folder as below the root, nobody knows where the worktree begins.
  for (const file of ['wt/002-x-PA/crates/core/Cargo.toml:4', '~/x/wt/002-x-PA/crates/core/Cargo.toml']) {
    const before = p.asked.length
    await p.show({ view: 'changes', file, by: 'a2' })
    assert.ok(p.find(p.$('large-body'), { cls: 'path', text: 'crates/core/Cargo.toml' }), file)
    assert.ok(!p.text().includes('was not changed in this selection'), file)
    assert.ok(p.asked.slice(before).every((a) => !a.query.get('file') || a.query.get('file') === 'crates/core/Cargo.toml'), file)
  }
})
