// The Markdown reader and the project's documents.
import assert from 'node:assert/strict'
import test from 'node:test'
import { change } from './answers.mjs'
import { reply } from './browser.mjs'
import { serve } from './served.mjs'

const page = await serve()
// Elements as [tag, …children], strings as they are.
const tree = (e) => (e.nodeType === 3 ? e.textContent : [e.tagName.toLowerCase(), ...e.childNodes.map(tree)])
const md = (text) => [...page.get('WB.markdown')(text, 'x')].map(tree)

test('headings, paragraphs, code, quotes and rules', () => {
  assert.deepEqual(md('# One\n\ntwo lines\nof text\n\n```rust\nlet a = "<b>";\n\n# no heading\n```\n> said\n> so\n\n---\n#### Four'), [
    ['h2', 'One'], ['p', 'two lines of text'], ['pre', 'let a = "<b>";\n\n# no heading'], ['blockquote', 'said so'], ['h5', 'Four'],
  ])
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
  assert.match(page.get('WB.markdown')('| A |\n|---|\n', 'x')[0].textContent, /No entries/)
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
  const start = performance.now()
  for (const s of ['`', '**', '[', '](', '[a](', '``` ', '> ', '- ', '|', '<!--', '|-', ' ', '\\', '- - ', '*']) {
    md(s.repeat(200000))
    md((s + '\n').repeat(20000))
  }
  for (let i = 0, s = ''; i < 3000; i++) { s += ' '.repeat(i) + '- x\n'; if (i === 2999) md(s) }
  assert.ok(performance.now() - start < 20000, 'time grows with the length alone')
})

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
    const part = p.get('A.board.L.parts').get(id), v = p.get('WB.view')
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
