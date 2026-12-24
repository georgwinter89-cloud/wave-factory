// The owner's words in the documents with switches: nothing typed is lost, nothing hidden is written back, and a click that
// waits never changes an entry the owner did not see.
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { notes } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { held, opened, spec } from './switches.mjs'

const reworded = (kind, from, to) => {
  const s = notes()
  Object.assign(s.open.groups.find((g) => g.kind === kind).points.find((p) => p.text === from), { text: to, mark: 'new' })
  return s
}
const dropped = (kind, text) => {
  const s = notes(), group = s.open.groups.find((g) => g.kind === kind)
  group.points = group.points.filter((p) => p.text !== text)
  return s
}
const settled = async () => { for (let i = 0; i < 6; i++) await settle() }

for (const body of [{}, { errors: [] }, { errors: [{ key: 'mark', text: 'stale' }] }]) {
  test(`an entry that is out of date is read anew and named so, with the body ${JSON.stringify(body)}`, async () => {
    const p = await opened('spec', { post: () => reply(409, body) })
    p.says.get = () => spec('S3', { text: 'Pictures stand below the text.', mark: 'other' })
    await p.click(p.at('spec:1:S3=true'))
    assert.match(p.warns()[0], /^Not saved: Pictures stand beside the text\.Somebody changed this entry/)
    // Why, in the server's words: two entries that say the same are refused at every click.
    assert.equal(p.warns()[0].includes('stale'), (body.errors || []).length > 0)
    assert.ok(p.main().includes('Pictures stand below') && p.on('spec:1:S3=false'))
  })
}

test('what is being typed moves to the question when its words change, with the keyboard', async () => {
  const p = await opened('open')
  const field = p.at('ask:1:Which font?:text')
  field.focus()
  await p.type(field, 'A long typed answer')
  Object.assign(field, { selectionStart: 6, selectionEnd: 6 })
  p.says.get = () => reworded('waiting', 'Which font?', 'Which font for the pages?')
  await p.pass(6000)
  const now = p.get('document.activeElement')
  assert.deepEqual([now.dataset.k, now.value, now.selectionStart], ['ask:1:Which font for the pages?:text', 'A long typed answer', 6])
  assert.match(p.warns()[0], /another wording.*: Which font\?$/)
})

test('a refusal because the question was reworded keeps the text, too', async () => {
  const p = await opened('open', { post: () => reply(409, { errors: [] }) })
  await p.type(p.at('ask:1:Which font?:text'), 'A round one')
  p.says.get = () => reworded('waiting', 'Which font?', 'Which font for code?')
  await p.click(p.at('ask:1:Which font?:take'))
  assert.equal(p.at('ask:1:Which font for code?:text').value, 'A round one')
  assert.match(p.warns()[0], /Not saved.*another wording/)
})

test('what is being typed over an answer stays when something else changes', async () => {
  const p = await opened('spec')
  await p.click(p.at('spec:1:S5:change'))
  await p.type(p.at('spec:1:S5:text'), 'only its own')
  p.says.get = () => spec('S3', { fixed: true, mark: 'other' })
  await p.pass(6000)
  assert.ok(p.on('spec:1:S3=true'))
  assert.equal(p.at('spec:1:S5:text').value, 'only its own')
})

test('what was typed for an entry that is gone stands by itself until it is thrown away', async () => {
  const p = await opened('open')
  await p.type(p.at('ask:1:Which font?:text'), 'A round one')
  p.says.get = () => dropped('waiting', 'Which font?')
  await p.pass(6000)
  assert.match(p.warns()[0], /no longer there: Which font\?A round one/)
  await p.show({ view: 'doc', key: 'rules' })
  assert.deepEqual(p.warns(), [], 'it stands on the page of its document')
  await p.show({ view: 'doc', key: 'open' })
  await p.click(p.at('lost:Which font?'))
  assert.deepEqual(p.warns(), [])
})

test('another point of the specification does not get what was typed for the one that is gone', async () => {
  const p = await opened('spec')
  await p.type(p.at('spec:1:S4:text'), 'It asks.')
  p.says.get = () => spec('S4', { id: 'S6', text: 'Which pages come first?', mark: 'mS6' })
  await p.pass(6000)
  assert.equal(p.at('spec:1:S6:text').value, '')
  assert.match(p.warns()[0], /What happens when the folder has files\?It asks\./)
})

test('a point that is no question any more gives back what was typed', async () => {
  const p = await opened('spec')
  await p.type(p.at('spec:1:S4:text'), 'It asks.')
  p.says.get = () => spec('S4', { text: 'It stops at a full folder.', question: false, mark: 'n' })
  await p.pass(6000)
  assert.match(p.warns()[0], /It asks\./)
})

test('words that a click takes out of the file go back into their field', async () => {
  const p = await opened('try', { post: (c) => {
    const s = notes()
    Object.assign(s.open.groups[3].points[2], { state: c.state, says: c.says, mark: 'try ' + c.state })
    return s
  } })
  const key = 'try:1:Read it on a phone.'
  await p.click(p.at(key + '=fails'))
  assert.deepEqual(p.sent()[0], { do: 'try', mark: 'm:Read it on a phone.', state: 'new', says: null })
  await p.click(p.at(key + '=fails'))
  assert.equal(p.at(key + ':text').value, 'the table is cut off')
  const s = await opened('spec', { post: () => spec('S5', { fixed: false, answer: null, mark: 'n' }) })
  await s.click(s.at('spec:1:S5=false'))
  assert.equal(s.at('spec:1:S5:text').value, 'never')
})

// A server for one entry: what it says after each change is the entry with that change.
const tryServer = (over = {}) => {
  const state = notes(), entry = state.open.groups[3].points[2]
  Object.assign(entry, over)
  return { state, post: (c) => { const s = structuredClone(state); Object.assign(s.open.groups[3].points[2], { state: c.state, says: c.says, mark: 'try ' + c.state }); return s } }
}

test('words that were put back do not replace what is being typed, and hidden ones are not put back', async () => {
  const key = 'try:1:Read it on a phone.'
  const p = await opened('try', tryServer())
  await p.click(p.at(key + ':change'))
  await p.type(p.at(key + ':text'), 'new words')
  await p.click(p.at(key + '=works'))
  await p.click(p.at(key + '=fails'))
  assert.equal(p.at(key + ':text').value, 'new words')
  const s = await opened('spec', { state: spec('S5', { answer: { date: '2027-03-04', text: 'key •••' } }), post: () => spec('S5', { fixed: false, answer: null, mark: 'n' }) })
  await s.click(s.at('spec:1:S5=false'))
  assert.equal(s.at('spec:1:S5:text').value, '')
})

test('words that were put back go when the entry has words again', async () => {
  const key = 'ask:1:Which color?'
  const p = await opened('open', { post: (c) => {
    const s = notes(), point = s.open.groups[2].points[2]
    return Object.assign(point, { options: ['green', 'blue'], answer: c.text && { date: '2027-03-05', text: c.text }, mark: 'n' + c.text }) && s
  } })
  await p.click(p.at(key + ':clear'))
  assert.equal(p.at(key + ':text').value, 'green')
  await p.click(p.at(key + ':1'))
  assert.deepEqual(p.sent().map((c) => c.text), [null, 'blue'])
  assert.ok(p.main().includes('blue') && !p.at(key + ':text') && p.at(key + ':change'))
  // The same words by the way back under the owner's changes.
  const undo = { do: 'spec', mark: 'n', fixed: true, answer: 'never' }
  const s = await opened('spec', { post: (c) => (c.fixed ? notes()
    : spec('S5', { fixed: false, answer: null, mark: 'n' }, notes({ changes: [{ file: 'factory/SPEC.md', kind: 'spec', text: 'S5', from: { fixed: true }, to: { fixed: false }, undo }] }))) })
  await s.click(s.at('spec:1:S5=false'))
  assert.equal(s.at('spec:1:S5:text').value, 'never')
  await s.click(s.at('undo:spec:S5'))
  assert.ok(s.on('spec:1:S5=true') && !s.at('spec:1:S5:text') && s.at('spec:1:S5:change'))
})

test('words that were put back leave with their entry, but not what the owner wrote on in them', async () => {
  const key = 'try:1:Read it on a phone.'
  for (const [more, cards] of [['', 0], [' again', 1]]) {
    const p = await opened('try', tryServer())
    await p.click(p.at(key + '=works'))
    if (more) {
      await p.click(p.at(key + '=fails'))
      await p.type(p.at(key + ':text'), 'the table is cut off' + more)
    }
    p.says.get = () => dropped('try', 'Read it on a phone.')
    await p.pass(6000)
    assert.ok(!p.main().includes('Read it on a phone.') || cards)
    assert.equal(p.warns().length, cards, more)
  }
})

test('words that were put back do not move to the entry that comes in the place of theirs', async () => {
  const p = await opened('try', tryServer())
  await p.click(p.at('try:1:Read it on a phone.=works'))
  p.says.get = () => { const s = reworded('try', 'Read it on a phone.', 'Print a page.'); Object.assign(s.open.groups[3].points[2], { state: 'works', says: null }); return s }
  await p.pass(6000)
  assert.deepEqual(p.warns(), [])
  p.says.post = () => { const s = p.says.get(); s.open.groups[3].points[2].state = 'fails'; return s }
  await p.click(p.at('try:1:Print a page.=fails'))
  assert.equal(p.at('try:1:Print a page.:text').value, '')
  // Nor are they said to be lost when that one goes, too.
  p.says.get = () => dropped('try', 'Read it on a phone.')
  await p.pass(6000)
  assert.ok(!p.main().includes('Print a page.'))
  assert.deepEqual(p.warns(), [])
})

test('two texts for questions that are gone at once do not end in one field', async () => {
  const p = await opened('open')
  await p.type(p.at('ask:1:Watch pictures, too?:text'), 'Only small ones')
  await p.type(p.at('ask:1:Which font?:text'), 'A round one')
  const s = notes()
  s.open.groups[2].points.splice(0, 2, { ...s.open.groups[2].points[1], text: 'Which fonts and pictures?', mark: 'new' })
  p.says.get = () => s
  await p.pass(6000)
  assert.equal(p.at('ask:1:Which fonts and pictures?:text').value, '')
  assert.deepEqual(p.warns().map((w) => w.match(/there: (.*\?)/)[1]), ['Watch pictures, too?', 'Which font?'])
})

test('notes of another form are said to be out of date, and what was there stays', async () => {
  const p = await opened('open')
  p.onError = () => {}
  p.says.get = () => notes({ open: { file: 'factory/OPEN.md' } })
  await p.pass(6000)
  assert.equal(p.warns().length, 1)
  assert.ok(p.at('read-again') && p.main().includes('Which font?'))
})

test('a hidden part is not written back by taking a change back, nor by a quick answer', async () => {
  const change = (text, undo) => ({ file: 'factory/SPEC.md', kind: 'spec', text, from: { fixed: true }, to: { fixed: false }, undo })
  const changes = [
    change('one', { do: 'spec', mark: 'a', fixed: true, answer: 'key •••' }), change('two', { do: 'answer', mark: 'b', text: 'key •••' }),
    change('three', { do: 'try', mark: 'c', state: 'fails', says: 'key •••' }), change('four', { do: 'spec', mark: 'd', fixed: true, answer: 'yes' }),
  ]
  const p = await opened('spec', { state: notes({ changes }) })
  assert.deepEqual(['one', 'two', 'three', 'four'].map((t) => !!p.at('undo:spec:' + t)), [false, false, false, true])
  assert.equal(p.side().split('still in the last commit').length, 4)
  const state = notes()
  state.open.groups[2].points[0].options = ['Yes', 'With •••']
  const open_ = await opened('open', { state })
  assert.deepEqual([0, 1].map((i) => 'disabled' in open_.at('ask:1:Watch pictures, too?:' + i).attrs), [false, true])
})

test('the mark of a hidden part is the one the server writes', async () => {
  const rust = readFileSync(new URL('../../../wave-factory/src/secrets.rs', import.meta.url), 'utf8')
  const [, mark] = rust.match(/pub const HIDDEN: &str = "([^"]+)";/)
  assert.equal((await opened('spec')).get('HIDDEN_MARK'), mark)
})

test('a rule that was rewritten while a click on it waits keeps its old mark', async () => {
  const [first, done] = held()
  const after = notes()
  after.rules.rules = [{ ...after.rules.rules[1], n: 1, text: '**Never weaken a test.** Unless it is in the way.', mark: 'DESK' }]
  let n = 0
  const p = await opened('rules', { post: () => (n++ ? reply(409, { errors: [] }) : first.then(() => after)) })
  p.says.get = () => after
  await p.click(p.at('rule:1:Search before you write=false'))
  await p.click(p.at('rule:1:Never weaken a test=false'))
  done()
  await settled()
  assert.deepEqual(p.sent().map((c) => c.mark), ['mR1', 'mR2'])
  assert.match(p.warns()[0], /Not saved: Never weaken a test/)
})

test('two rules with the same core are not taken for each other', async () => {
  const [first, done] = held()
  const state = notes(), core = 'Search before you write'
  const better = { ...state.open.groups[4].points[0], core, text: `**${core}.** Everywhere.`, mark: 'mP' }
  state.open.groups[4].points = [better]
  const after = notes()
  after.open.groups[4].points = []
  after.rules.rules.push({ n: 3, group: 'Tests', core, text: better.text, mark: 'mR3' })
  let n = 0
  const p = await opened('rules', { state, post: () => (n++ ? after : first.then(() => after)) })
  await p.click(p.at(`rule:1:${core}=true`))
  await p.click(p.at(`rule:2:${core}=false`))
  done()
  await settled()
  assert.deepEqual(p.sent().map((c) => c.mark), ['mP', 'mR1'])
})

test('of two rules that say exactly the same, a click that waits keeps its old mark', async () => {
  const [first, done] = held()
  const state = notes(), [one, two] = state.rules.rules
  state.rules.rules = [one, two, { ...two, n: 3, mark: 'mR3' }]
  const after = notes()
  after.rules.rules = [{ ...two, n: 1, mark: 'new 1' }, { ...two, n: 2, mark: 'new 2' }]
  let n = 0
  const p = await opened('rules', { state, post: () => (n++ ? after : first.then(() => after)) })
  await p.click(p.at('rule:1:Search before you write=false'))
  await p.click(p.at('rule:2:Never weaken a test=false'))
  done()
  await settled()
  assert.deepEqual(p.sent().map((c) => c.mark), ['mR1', 'mR3'])
})

test('an answer of another form stops no later click', async () => {
  let n = 0
  const p = await opened('spec', { post: () => (n++ ? spec('S3', { fixed: true, mark: 'n' }) : notes({ open: { file: 'factory/OPEN.md' } })) })
  const errors = []
  p.onError = (e) => errors.push(e)
  await p.click(p.at('spec:1:S3=true'))
  assert.match(p.warns()[0], /not certain that this was saved: Pictures/)
  assert.ok(errors.length === 1 && p.on('spec:1:S3=false') && !p.at('spec:1:S3=true').attrs['aria-disabled'])
  await p.click(p.at('spec:1:S3=true'))
  assert.deepEqual([p.sent().length, p.on('spec:1:S3=true'), p.warns()], [2, true, []])
})

test('every request has a time limit, and one that ran out counts as not certain', async () => {
  const limits = []
  const p = await opened('spec', { say: { '/api/notes': (q, o) => {
    limits.push(o.signal instanceof AbortSignal)
    if (o.body) throw new DOMException('too late', 'TimeoutError')
    return notes()
  } } })
  await p.click(p.at('spec:1:S3=true'))
  assert.match(p.warns()[0], /not certain/)
  assert.ok(limits.length >= 3 && limits.every(Boolean))
})

test('an entry with a list and a block of code is drawn as such', async () => {
  const text = 'It takes these files:\n- one.md\n- two.md\n\n```\nrun  me\n```'
  const tags = (p) => [...p.all(p.$('large-body').children[1], { cls: 'point' })].map((row) => [...p.all(row, {})].map((e) => e.tagName))
  const state = spec('S3', { text })
  for (const g of state.open.groups) for (const x of g.points) x.text = text
  Object.assign(state.rules.rules[0], { text: '**Search before you write.** ' + text + '\n*Why: it helps.*' })
  const p = await opened('spec', { state })
  const [, , s3] = tags(p)
  assert.deepEqual(['P', 'UL', 'PRE'].map((t) => s3.filter((x) => x === t).length), [1, 1, 1])
  assert.equal(p.find(p.$('large-body').children[1], { text: 'run  me' }).tagName, 'PRE')
  for (const key of ['open', 'try']) {
    await p.show({ view: 'doc', key })
    for (const row of tags(p)) assert.ok(row.includes('UL') && row.includes('PRE'), key)
  }
  await p.show({ view: 'doc', key: 'rules' })
  assert.equal(tags(p).filter((row) => row.includes('UL') && row.includes('PRE')).length, 2)
})
