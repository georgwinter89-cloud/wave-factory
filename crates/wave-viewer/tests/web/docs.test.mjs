// The Markdown reader and the project's documents.
import assert from 'node:assert/strict'
import test from 'node:test'
import { change } from './answers.mjs'
import { reply } from './browser.mjs'
import { wave } from './common.mjs'
import { serve } from './served.mjs'

const page = await serve()
// Elements as [tag, …children], strings as they are.
const tree = (e) => (e.nodeType === 3 ? e.textContent : [e.tagName.toLowerCase(), ...e.childNodes.map(tree)])
const md = (text) => [...page.get('WV.markdown')(text, 'x')].map(tree)

test('headings, paragraphs, code, quotes and rules', () => {
  assert.deepEqual(md('# One\n\ntwo lines\nof text\n\n```rust\nlet a = "<b>";\n\n# no heading\n```\n> said\n> so\n\n---\n#### Four'), [
    ['h2', 'One'], ['p', 'two lines of text'], ['pre', 'let a = "<b>";\n\n# no heading'], ['blockquote', 'said so'], ['h5', 'Four'],
  ])
  // Three backticks also stand around code inside a line.
  assert.deepEqual(md('```inline``` text\nnext\n\n# H'), [['p', ['code', 'inline'], ' text next'], ['h2', 'H']])
  assert.deepEqual(md('~~~ `x`\na\n~~~'), [['pre', 'a']])
  assert.deepEqual(md('one\r\n\r\ntwo\r\r# H'), [['p', 'one'], ['p', 'two'], ['h2', 'H']])
  // A separator that is no line break of the file belongs to its line.
  assert.deepEqual(md('# a\u2028b\n- c\u2028d'), [['h2', 'a\u2028b'], ['ul', ['li', 'c\u2028d']]])
  assert.deepEqual(md('```\nnever closed\n# x'), [['pre', 'never closed\n# x']])
  assert.deepEqual(md('a <!-- hidden --> b\n\n<!-- over\nlines -->\nc'), [['p', 'a  b'], ['p', 'c']])
  assert.deepEqual(md(''), [])
})

test('lists, also in each other, with lines that go on', () => {
  assert.deepEqual(md('- a\n  goes on\n  - b\n  - c\n- d\n\n1. one\n2. two'), [
    ['ul', ['li', 'a goes on', ['ul', ['li', 'b'], ['li', 'c']]], ['li', 'd']], ['ol', ['li', 'one'], ['li', 'two']],
  ])
})

test('tables, with a bar inside a cell and rows of other lengths', () => {
  const [[tag, table]] = md('| A | B |\n|---|:-:|\n| 1 \\| 2 | `x` |\n| only |')
  assert.deepEqual([tag, table], ['div', ['table', ['thead', ['tr', ['th', 'A'], ['th', 'B']]],
    ['tbody', ['tr', ['td', '1 | 2'], ['td', ['code', 'x']]], ['tr', ['td', 'only'], ['td']]]]])
  assert.match(page.get('WV.markdown')('| A |\n|---|\n', 'x')[0].textContent, /No entries/)
  assert.deepEqual(md('a | b\nno table'), [['p', 'a | b no table']])
})

test('bold, code and links inside a line; what is not closed stays as it is', () => {
  const inline = (s) => md(s)[0].slice(1)
  assert.deepEqual(inline('a **b `c`** d'), ['a ', ['b', 'b ', ['code', 'c']], ' d'])
  assert.deepEqual(inline('see [the page](docs/a.md) now'), ['see the page (docs/a.md) now'])
  assert.deepEqual(inline('**open and `open'), ['**open and `open'])
  assert.deepEqual(inline('``a ` b`` \\*x\\*'), [['code', 'a ` b'], ' *x*'])
  assert.deepEqual(inline('[x] [y'), ['[x] [y'])
})

test('no HTML ever, and no text of any shape stops the page', () => {
  const [, text] = md('<script>alert(1)</script> <img src=x onerror=y>')[0]
  assert.equal(text, '<script>alert(1)</script> <img src=x onerror=y>')
  // Each text once more with eight times the length: a way whose time grows with the square of it takes 64 times as long.
  const EIGHT = 8, TOO_LONG = 24
  const lines = (n) => Array.from({ length: n }, (_, i) => ' '.repeat(i) + '- x\n').join('')
  const shapes = [
    ...['`', '**', '[', '](', '[a](', '``` ', '> ', '- ', '|', '<!--', '|-', ' ', '\\', '- - ', '*'].flatMap((s) => [
      [JSON.stringify(s), (times) => s.repeat(25000 * times)], [JSON.stringify(s + '\n'), (times) => (s + '\n').repeat(2500 * times)],
    ]),
    // The text grows with the square of its lines.
    ['a list in a list', (times) => lines(Math.round(1060 * Math.sqrt(times)))],
    ['blanks where a table has its dashes', (times) => 'a|\n' + ' '.repeat(10000 * times) + 'x|'],
    ...['# ', '- ', '1. '].map((s) => [JSON.stringify(s) + ' and blanks', (times) => s + ' '.repeat(50000 * times) + '\r' + 'x\r'.repeat(125 * times)]),
  ]
  for (const [name, text] of shapes) {
    const [short, long] = [text(1), text(EIGHT)]
    // The time that this program computed, not the time that went by: others may have the processor in between. What is left of
    // them, both lengths feel alike, one right after the other, and the best of each counts. Below a millisecond nothing can be told.
    const measure = () => {
      const times = Array.from({ length: 5 }, () => [cost(short), cost(long)])
      return [0, 1].map((i) => Math.max(1, Math.min(...times.map((t) => t[i]))))
    }
    // On a busy computer a good way is above the limit now and then, and one that grows with the square is so every time.
    const seen = []
    do seen.push(measure()); while (seen.at(-1)[1] >= TOO_LONG * seen.at(-1)[0] && seen.length < 4)
    const [few, many] = seen.at(-1)
    const all = seen.map(([f, m]) => `${f} ms, and ${m} ms for eight times the length`).join('; again: ')
    assert.ok(many < TOO_LONG * few, `${name}: ${all}`)
  }
})

// How many milliseconds this program computes to draw a text.
function cost(text) {
  const before = process.cpuUsage()
  md(text)
  const { user, system } = process.cpuUsage(before)
  return (user + system) / 1000
}

const DECISIONS = '# Decisions\n\nIn short.\n\n## Old one (2026-01-02)\n\n- a\n\n## New one (2026-02-03)\n\n- b\n\n## Later that day (2026-02-03)\n\n- c\n'
const doc = (text, over = {}) => ({ '/api/document': (q) => ({ file: { decisions: 'factory/DECISIONS.md', open: 'factory/OPEN.md', wave: 'factory/waves/001-lists.json' }[q.get('key')] || 'x.md', text, changed: 1767600540000, missing: false, ...over }) })
const main = (p) => p.$('large-body').children[1]
const side = (p) => p.$('large-body').children[2]

test('decisions are cards, the newest first, those of this wave marked', async () => {
  const patch = '@@ -1,1 +1,2 @@\n a\n+## New one (2026-02-03)\n'
  const p = await serve({ say: { ...doc(DECISIONS), '/api/changes': (q) => (q.get('file') ? { changes: [change({ agent: null, who: 'desk', path: 'factory/DECISIONS.md', patch })], cut: false }
    : { files: [{ path: 'factory/DECISIONS.md', added: 1, removed: 0, by: ['desk'], open: false }], cut: false }) } })
  await p.show({ view: 'doc', key: 'decisions' })
  assert.deepEqual([...p.all(main(p), { cls: 'decision' })].map((c) => c.children[0].textContent),
    ['Later that day03/02/2026', 'New one03/02/2026new in this wave', 'Old one02/01/2026'])
  assert.match(main(p).textContent, /In short\.$/)
  assert.match(side(p).textContent, /Who changed it.*Desk.*## New one/)
  assert.match(p.$('large-body').children[0].textContent, /Decisionschanged/)
  // Without a date it is no list of decisions, but still a document.
  p.answers['/api/document'] = doc('# Decisions\n\n## No date\n\ntext')['/api/document']
  await p.show({ view: 'tests' })
  await p.show({ view: 'doc', key: 'decisions' })
  assert.deepEqual(main(p).children.map((e) => e.tagName), ['H2', 'H3', 'P'])
})

test('one entry without a date is plain text below the cards', async () => {
  const p = await serve({ say: doc(DECISIONS + '\n## Rules (2026-02-03, changed 2026-02-04)\n\n- d\n') })
  await p.show({ view: 'doc', key: 'decisions' })
  assert.deepEqual([...p.all(main(p), { cls: 'decision' })].map((c) => c.children[0].children[0].textContent), ['03/02/2026', '03/02/2026', '02/01/2026'])
  assert.match(main(p).textContent, /aRules \(2026-02-03, changed 2026-02-04\)dIn short\.$/)
  assert.deepEqual(main(p).children.map((e) => e.tagName), ['H2', 'SECTION', 'SECTION', 'SECTION', 'H3', 'UL', 'DIV'])
})

test('other text in a group does not count as a point', async () => {
  const p = await serve({ say: doc('# Open\n\n## Next\n\nWords before.\n\n- a\n- b\n\n## Later\n\n- c\n') })
  await p.show({ view: 'doc', key: 'open' })
  assert.equal(main(p).textContent, 'Open pointsNext2Words before.abLater1c')
})

test('open points stand in their groups, with their number', async () => {
  const p = await serve({ say: doc('# Open\n\nIntro\n\n## Next\n\n- a\n- b\n\n## Later\n') })
  await p.show({ view: 'doc', key: 'open' })
  assert.equal(main(p).textContent, 'Open pointsNext2abLater0Nothing.Intro')
})

test('a wave’s plan is its goal and its lanes; broken ones are shown as they stand', async () => {
  const plan = { goal: 'Lists work.', lanes: [{ id: 'PA', title: 'parser', text: 'Read <b>lists</b>' }, { id: 'HT', title: 'html', after: 'PA' }, null] }
  const p = await serve({ say: doc(JSON.stringify(plan)) })
  const at = async (text) => {
    p.answers['/api/document'] = doc(text)['/api/document']
    await p.show({ view: 'tests' })
    await p.show({ view: 'doc', key: 'wave' })
    return main(p).textContent
  }
  assert.match(await at(JSON.stringify(plan)), /GoalLists work\..*PAparserat once.*HThtml.*PA.*Read <b>lists<\/b>/)
  assert.match(await at('{ broken'), /no valid JSON.*\{ broken/)
  assert.match(await at('[1]'), /\[1\]/)
  assert.match(await at('{"goal":"g","lanes":[]}'), /Goalg/)
})

test('the plan of a wave that has started does not say that a lane begins which the owner took out', async () => {
  const lanes = [
    { id: 'OU', title: 'Folder', text: 'Make the folder.', spec: ['S4', 'S7'] }, { id: 'DA', title: 'Dark page', text: 'Draw it dark.', off: true },
    { id: 'CO', title: 'Code colors', text: 'Color the code.', after: 'DA', off: true }, { id: 'IX', title: 'Index', after: 'OU', off: false },
  ]
  const p = await serve({ say: doc(JSON.stringify({ goal: 'g', lanes })) })
  await p.show({ view: 'doc', key: 'wave' })
  const rows = [...p.all(main(p), {})].filter((e) => e.tagName === 'TR').slice(1).map((tr) => [...tr.children].map((td) => td.textContent))
  assert.deepEqual(rows, [
    ['OU', 'Folderpoints of the specification: S4, S7', 'at once'], ['DA', 'Dark page', 'Out'], ['CO', 'Code colors', 'Out'], ['IX', 'Index', 'starts after OU'],
  ])
  assert.match(main(p).textContent, /Make the folder\./)
  assert.doesNotMatch(main(p).textContent, /Draw it dark|Color the code/)
})

test('a document that is missing, not readable or changed by nobody says so', async () => {
  const p = await serve({ say: doc('', { missing: true }) })
  await p.show({ view: 'doc', key: 'reds' })
  assert.match(main(p).textContent, /x\.md does not exist in this project/)
  assert.match(side(p).textContent, /Nobody in this wave/)
  p.answers['/api/document'] = () => reply(500)
  await p.click(p.find(p.$('large-body'), { at: 'spec' }))
  assert.match(main(p).textContent, /error 500/)
  assert.equal(p.address(), '#replay=wf_1&open=doc&key=spec')
})

test('a click on a bank opens its document, a machine its view', async () => {
  const p = await serve()
  const click = async (id) => {
    const part = p.get('A.board.L.parts').get(id), v = p.get('WV.view')
    Object.assign(v, { ...v, to: null })
    const [x, y] = [(part.x + part.w / 2 - v.ox) * v.scale, (part.y + part.h / 2 - v.oy) * v.scale]
    p.get('click')({ clientX: x, clientY: y })
  }
  const opens = async (id) => { await click(id); const o = p.get('A.open'); p.get('closeLarge()'); p.get("home(true)"); return o && [o.view, o.key] }
  assert.deepEqual(await opens('b:waves'), ['doc', 'wave'])
  assert.deepEqual(await opens('b:decisions'), ['doc', 'decisions'])
  assert.deepEqual(await opens('m:files'), ['changes', undefined])
  assert.deepEqual(await opens('m:tests'), ['tests', undefined])
  assert.equal(await opens('m:git'), null)
})

test('what is too large to draw at once is drawn in parts, and nothing is lost without a word', () => {
  const count = (e) => 1 + e.children.reduce((n, c) => n + count(c), 0)
  const all = (text) => [...page.get('WV.markdown')(text, 'x')]
  const size = (list) => list.reduce((n, e) => n + count(e), 0)
  // Many rows, also in a table of many columns whose rows are short.
  const [rows] = all('|a|b|\n|-|-|\n' + '|1|2|\n'.repeat(300000))
  assert.ok(count(rows) < 2000, String(count(rows)))
  assert.match(rows.textContent, /show 299,600 more$/)
  const [wide] = all('|' + 'h|'.repeat(900) + '\n|' + '-|'.repeat(900) + '\n' + 'x|\n'.repeat(2000))
  assert.ok(count(wide) < 2000, String(count(wide)))
  assert.match(wide.textContent, /850 more columns are left out/)
  const last = wide.children[0].children[1].children[0].children.at(-1)
  assert.equal(last.attrs.colspan, 49)
  // Many pieces in one paragraph: all of the text is there, the rest of it as it stands.
  const spans = all('`a` '.repeat(130000))
  assert.ok(size(spans) < 2000)
  assert.ok(spans[0].textContent.endsWith('`a` `a`') && spans[0].textContent.length > 390000)
  assert.ok(size(all('**' + '`a` '.repeat(130000) + '**')) < 2000)
  assert.ok(size(all('a ' + '****'.repeat(250000))) < 2000)
  // Many tables, each of them small enough.
  const tables = all(('|a|\n|-|\n' + 'x|\n'.repeat(400) + '\n').repeat(750))
  assert.ok(size(tables) < 12000, String(size(tables)))
  assert.match(tables[3].textContent, /show 100 more$/)
  assert.match(tables[749].textContent, /^ashow 400 more$/)
})

test('a document that the server cut says so', async () => {
  for (const cut of [true, false]) {
    const p = await serve({ say: doc('# Open\n\n## Next\n\n- a\n', { cut }) })
    await p.show({ view: 'doc', key: 'open' })
    assert.equal(main(p).textContent.includes('The document is longer; the rest is left out.'), cut)
  }
})

test('thousands of decisions or open points come in parts', async () => {
  const p = await serve({ say: doc('# Open\n\n## Next\n\n' + '- a\n'.repeat(20000) + '\n## Later\n\n- b\n') })
  const items = () => [...p.all(main(p), {})].filter((e) => e.tagName === 'LI').length
  await p.show({ view: 'doc', key: 'open' })
  assert.equal(items(), 1500)
  assert.match(main(p).textContent, /^Open pointsNext20000a+show 18,500 moreLater1show 1 more$/)
  await p.click(p.find(main(p), { text: 'show 18,500 more' }))
  assert.equal(items(), 2500)
  await p.click(p.find(main(p), { text: 'show 1 more' }))
  assert.equal(items(), 2501)
  const decision = (i) => `## D${i} (2026-01-01)\n\n- x\n`
  p.answers['/api/document'] = doc('# Decisions\n\n' + Array.from({ length: 1000 }, (_, i) => decision(i)).join('\n'))['/api/document']
  await p.show({ view: 'tests' })
  await p.show({ view: 'doc', key: 'decisions' })
  assert.equal([...p.all(main(p), { cls: 'decision' })].length, 300)
  assert.match(main(p).textContent, /show 700 more$/)
  // The tables of all chapters share one budget of rows.
  const table = '|a|\n|-|\n' + 'x|\n'.repeat(400)
  p.answers['/api/document'] = doc('# Decisions\n\n' + Array.from({ length: 20 }, (_, i) => `## D${i} (2026-01-01)\n\n${table}\n`).join('\n'))['/api/document']
  await p.show({ view: 'tests' })
  await p.show({ view: 'doc', key: 'decisions' })
  assert.equal([...p.all(main(p), { cls: 'decision' })].length, 20)
  assert.equal([...p.all(main(p), {})].filter((e) => e.tagName === 'TD').length, 1500)
  const lanes = Array.from({ length: 5000 }, (_, i) => ({ id: 'L' + i, title: 't' }))
  p.answers['/api/document'] = doc(JSON.stringify({ goal: 'g', lanes }))['/api/document']
  await p.show({ view: 'tests' })
  await p.show({ view: 'doc', key: 'wave' })
  assert.match(main(p).textContent, /L299tat onceshow 4,700 more$/)
})

test('who read a document stands beside it, and of a file without a bank nothing is said', async () => {
  const read = { t: 1500, who: 'a1', kind: 'read', dir: 'back', target: 'b:decisions', say: { key: 'act.read', args: {} }, detail: 'factory/DECISIONS.md', size: 1, call: 'c1' }
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  const p = await serve({ say: { '/api/replay': () => ({ run, agents, events: [read], from: 1000, to: 5000, skipped: 0, notes: [] }) } })
  const readers = async (key) => { await p.show({ view: 'doc', key }); return side(p).textContent.split('Read by')[1] }
  assert.equal(await readers('decisions'), 'Checker All-round PA')
  assert.equal(await readers('open'), 'Nobody in this wave.')
  assert.equal(await readers('spec'), undefined)
})
