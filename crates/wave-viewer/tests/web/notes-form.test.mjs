// The server's own answers about the notes against the ones the other tests use, which are made by hand: a field that only one
// side knows would leave the page without words while every test stays green.
import assert from 'node:assert/strict'
import test from 'node:test'
import { notes } from './answers.mjs'
import { fixture } from './common.mjs'
import { opened } from './switches.mjs'

// The fields of every object, by the way to it. Of a list all elements count together. A place that is empty on one side
// tells nothing about the fields below it.
function fields(value, at = '', out = new Map()) {
  if (Array.isArray(value)) for (const v of value) fields(v, at + '[]', out)
  else if (value && typeof value === 'object') {
    out.set(at, [...new Set([...(out.get(at) || []), ...Object.keys(value)])].sort())
    for (const [k, v] of Object.entries(value)) fields(v, `${at}.${k}`, out)
  }
  return out
}

test('the answers made by hand have the fields of the server\'s', () => {
  const [mine, its] = [fields(notes()), fields(fixture('notes.json'))]
  const both = [...its.keys()].filter((at) => mine.has(at)).sort()
  assert.deepEqual(both, ['', '.building', '.building.lanes[]', '.open', '.open.groups[]', '.open.groups[].points[]', '.open.groups[].points[].answer', '.rules', '.rules.rules[]', '.spec', '.spec.points[]', '.spec.points[].answer', '.wave', '.wave.agents', '.wave.lanes[]'])
  for (const at of both) assert.deepEqual(mine.get(at), its.get(at), at || 'the whole answer')
  // One that somebody typed into OPEN.md: both have it, and without a date.
  const typed = (v) => v.open.groups.flatMap((g) => g.points).filter((p) => p.answer && p.answer.date === null).length
  assert.deepEqual([notes(), fixture('notes.json')].map(typed), [1, 1])
})

test('every document with switches opens with what the server says, and a click with its answer', async () => {
  const state = fixture('notes.json')
  const p = await opened('spec', { state, post: () => fixture('saved.json') })
  for (const [key, words] of [['open', 'Which font do the pages get?'], ['try', 'Can the pages be read on a phone?'], ['rules', 'An error is one line.'], ['wave', 'Pictures beside the text'], ['spec', 'Pictures stand beside the text.']]) {
    await p.show({ view: 'doc', key })
    assert.ok(p.main().includes(words), key)
    // Two open points keep the demo's wave from starting, and nothing else is said.
    assert.deepEqual(p.warns().map((w) => /cannot start yet\.2 points/.test(w)), key === 'wave' ? [true] : [], key)
  }
  await p.click(p.at('spec:1:S9=true'))
  assert.ok(p.on('spec:1:S9=true'))
  assert.deepEqual(p.warns(), [])
  assert.ok(p.at('undo:spec:Pictures stand beside the text.'))
})

test('the specification is named as the file that is shown, also one without a point', async () => {
  const at = async (over) => { const p = await opened('open', { state: notes(over) }); return p.at('spec').parent.textContent }
  assert.match(await at({ spec: { file: 'factory/SPEC.md', points: [] } }), /factory\/SPEC\.md$/)
  assert.match(await at({ spec: null }), /[^/]SPEC\.md$/)
})

test('an answer that somebody typed without its date counts, says so in both languages, and can be changed', async () => {
  for (const [lang, words] of [['en', 'Which paper?Your answer, without a date: plain change take back'], ['de', 'Which paper?Deine Antwort, ohne Datum: plain ändern zurücknehmen']]) {
    const p = await opened('open', { lang, post: () => notes() })
    assert.ok(p.main().includes(words), p.main())
    assert.equal(p.waits('open'), '2', 'it waits no longer')
    assert.ok(!p.main().includes('null'))
    await p.click(p.at('ask:1:Which paper?:change'))
    await p.type(p.at('ask:1:Which paper?:text'), 'lined')
    await p.click(p.at('ask:1:Which paper?:take'))
    await p.click(p.at('ask:1:Which paper?:clear'))
    assert.deepEqual(p.sent(), ['lined', null].map((text) => ({ do: 'answer', mark: 'm:Which paper?', text })))
  }
})
