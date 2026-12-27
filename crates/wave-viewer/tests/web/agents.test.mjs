// What a point says to agents alone is folded away in every group, and the owner reads the rest.
import assert from 'node:assert/strict'
import test from 'node:test'
import { notes } from './answers.mjs'
import { reply } from './browser.mjs'
import { serve } from './served.mjs'
import { opened } from './switches.mjs'

const WORDS = 'For the next wave: `src/a.rs`,\nsince wave 3'
// The first point of every group has such words.
const state = () => {
  const s = notes()
  for (const g of s.open.groups) if (g.kind !== 'rules') g.points[0].for_agents = WORDS
  return s
}
const folds = (p) => [...p.all(p.$('large-body').children[1], {})].filter((e) => e.tagName === 'DETAILS')
const isOpen = (e) => 'open' in e.attrs
const text = '# Open\n\n## Later\n\n- no\n\n## Ideas\n\n- A dark page.\n  - with stars\n  For agents: `src/b.rs`,\n  since\n  wave 3\n\n  - a list\n\n- Another\n  one.\n\n  ```\n  For agents: code\n  ```\n  For agents:\n  - c.rs\n- Nothing for agents: here.\n\nAt the margin.\n'
const document = (words = text) => ({ '/api/document': () => ({ file: 'factory/OPEN.md', text: words, changed: 1, missing: false, cut: false }) })

test('in every group they are closed, below what the owner reads, with a title in both languages', async () => {
  for (const [lang, title] of [['en', 'For agents'], ['de', 'Für Agenten']]) {
    const p = await opened('open', { lang, state: state(), say: { '/api/document': () => reply(500) } })
    const all = folds(p)
    // One each: waiting, next, later, and a group of the project's own.
    assert.equal(all.length, 4)
    for (const e of all) {
      assert.ok(!isOpen(e))
      assert.equal(e.children[0].tagName, 'SUMMARY')
      assert.equal(e.children[0].textContent, title)
      assert.equal(e.textContent, title + 'For the next wave: src/a.rs, since wave 3')
      assert.equal(e.parent.children.at(-1), e, 'nothing of the owner\'s stands behind it')
    }
    assert.match(p.main(), new RegExp('Titles get lost\\.' + title))
    await p.show({ view: 'doc', key: 'try' })
    assert.deepEqual(folds(p).map((e) => [isOpen(e), e.children[0].textContent]), [[false, title]])
  }
})

test('one that does not work has them among the points of the next wave, too', async () => {
  const s = notes()
  s.open.groups.find((g) => g.kind === 'try').points[2].for_agents = 'src/table.rs'
  const p = await opened('open', { state: s })
  assert.match(folds(p)[0].parent.textContent, /Read it on a phone\..*the table is cut off.*For agentssrc\/table\.rs$/)
})

test('a point without them has nothing to fold', async () => {
  const p = await opened('open')
  assert.deepEqual(folds(p), [])
})

test('what the owner opened stays open when the page is drawn anew, and the keyboard stays on it', async () => {
  const p = await opened('open', { state: state() })
  const its = () => p.at('agents:point:1:Titles get lost.')
  its().focus()
  p.fold(its().parent, true)
  const old = its()
  p.says.get = () => { const s = state(); s.open.groups[1].points.push({ ...s.open.groups[1].points[0], text: 'From the desk.', mark: 'x' }); return s }
  await p.pass(6000)
  assert.ok(p.main().includes('From the desk.'))
  assert.notEqual(its(), old, 'it was drawn anew')
  assert.equal(p.get('document.activeElement'), its())
  assert.deepEqual(folds(p).filter(isOpen), [its().parent])
  p.fold(its().parent, false)
  p.says.get = state
  await p.pass(6000)
  assert.ok(!p.main().includes('From the desk.'))
  assert.deepEqual(folds(p).filter(isOpen), [])
})

test('in the groups of the project\'s own they are folded out of the document\'s text', async () => {
  const p = await opened('open', { say: document() })
  const [first, second, ...more] = folds(p)
  assert.deepEqual(more, [])
  assert.equal(first.textContent, 'For agentssrc/b.rs, since wave 3a list')
  assert.equal(first.parent.textContent, 'A dark page.with stars' + first.textContent)
  assert.equal(second.textContent, 'For agentsc.rs')
  assert.match(p.main(), /Another one\. *For agents: code *For agentsc\.rsNothing for agents: here\.At the margin\.$/)
  // It is known by the point's words: what somebody writes above it moves nothing.
  p.fold(first, true)
  p.answers['/api/document'] = document(text.replace('- A dark', '- One more.\n- A dark'))['/api/document']
  const s = notes()
  s.open.groups[0].points[0].text = 'Reworded.'
  p.says.get = () => s
  await p.pass(6000)
  assert.ok(p.main().includes('One more.'))
  assert.deepEqual(folds(p).map(isOpen), [true, false])
})

test('a file with nothing but groups of the project\'s own folds them as well', async () => {
  const p = await serve({ say: document() })
  await p.show({ view: 'doc', key: 'open' })
  assert.equal(folds(p).length, 2)
})

test('while the notes cannot be read, no words of the owner are folded away with them', async () => {
  const waiting = '# Open\n\n## Waiting for the owner\n\n- Which?\n  For agents: a.rs\n  Answer (2027-03-04): green\n\n## Later\n\n- b\n  For agents: b.rs\n\n## Proposed build rules\n\n- **c** d\n  For agents: c.rs\n'
  const p = await serve({ say: { ...document(waiting), '/api/notes': () => reply(500) } })
  await p.show({ view: 'doc', key: 'open' })
  assert.deepEqual(folds(p).map((e) => e.textContent), ['For agentsb.rs'])
  assert.match(p.text(), /Answer \(2027-03-04\): green/)
})

test('what is at the margin or below no point is not folded away', async () => {
  const p = await opened('open', { say: document('## Ideas\n\nWords.\n  For agents: none\n\n- a\n  For agents: b.rs\nat the margin\n- c\n') })
  assert.deepEqual(folds(p).map((e) => e.textContent), ['For agentsb.rs'])
  assert.match(p.main(), /Words\.For agents: none.*at the margin/)
})

test('many long ones share the room of the page', async () => {
  const point = (i) => `- p${i}\n  For agents:\n${'  - x\n'.repeat(300)}`
  const p = await opened('open', { say: document('## Ideas\n\n' + Array.from({ length: 300 }, (_, i) => point(i)).join('')) })
  const items = [...p.all(p.$('large-body').children[1], {})].filter((e) => e.tagName === 'LI')
  assert.ok(items.length <= 1500, String(items.length))
  assert.match(folds(p).at(-1).textContent, /show 300 more$/)
})
