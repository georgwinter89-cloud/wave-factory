// What a visitor sees first: the demo says what it is, the list of the documents is tidy, and a phone shows the board.
import assert from 'node:assert/strict'
import test from 'node:test'
import { files } from './answers.mjs'
import { read } from './common.mjs'
import { serve } from './served.mjs'
import { opened } from './switches.mjs'

test('the panel says that the demo\'s wave is invented, and what one can click', async () => {
  for (const [lang, invented, click] of [['en', /This wave is invented\..*plays it/, /Click any card/], ['de', /Diese Welle ist erfunden\..*spielt sie ab/, /Klick auf eine Karte/]]) {
    const said = (await serve({ demo: true, lang })).text('panel')
    assert.match(said, invented)
    assert.match(said, click)
    // On a low screen only the beginning is in sight.
    assert.ok(said.search(invented) < said.search(click) && said.search(click) < said.search(/At the top are|Oben sitzen/), said)
    // A wave of one's own is not called invented.
    const own = (await serve({ lang })).text('panel')
    assert.doesNotMatch(own, invented)
    assert.match(own, click)
  }
})

test('a document\'s mark and its number stand in one piece at the end of the row', async () => {
  const p = await opened('try', { say: { '/api/changes': () => ({ ...files, files: ['factory/OPEN.md', 'factory/CONTRACTS.md'].map((path) => ({ ...files.files[0], path })) }) } })
  const row = (doc) => p.at(doc).children.map((c) => (c.classList.contains('marks') ? c.children.map((m) => m.textContent) : c.tagName))
  assert.deepEqual(row('try'), ['B', ['changed', p.waits('try')]])
  assert.deepEqual(row('open'), ['B', ['changed', p.waits('open')]])
  assert.deepEqual(row('contracts'), ['B', ['changed']])
  assert.deepEqual(row('spec'), ['B', [p.waits('spec')]])
  assert.deepEqual(row('upkeep'), ['B'])
  // Without these 16 pixels more than before, "To try by hand" and its two marks do not fit in English.
  assert.equal(+read('style.css').match(/#large-body\.doc \{ grid-template-columns: (\d+)px/)[1], 266)
  const css = read('notes.css')
  assert.match(css, /\.doc \.f \.n \{ flex-wrap: nowrap; \}/)
  assert.match(css, /\.f \.n > \.marks \{ display: flex; flex: none;/)
})

test('on a phone the panel lies below the board and not beside it', () => {
  const [, phone] = read('narrow.css').match(/@media \(max-width: 700px\) \{((?:[^{}]*\{[^{}]*\})*)/)
  assert.match(phone, /main \{ flex-direction: column; \}/)
  assert.match(phone, /aside#side \{ width: auto;/)
})
