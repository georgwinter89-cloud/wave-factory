// The bins of the points: what a click sends, what the page asks before, and the way back of what was taken out.
import assert from 'node:assert/strict'
import test from 'node:test'
import { goneEntry, gonePoint, notes } from './answers.mjs'
import { settle } from './browser.mjs'
import { fixture } from './common.mjs'
import { held, opened, spec } from './switches.mjs'

const take = (file, mark, over) => ({ do: 'take', file, mark, lose: false, program: null, ...over })
const keyboard = (p) => p.get('document.activeElement').dataset.k

// The notes without these points of the specification, which are gone since the commit.
function without(state, ...ids) {
  for (const id of ids) {
    const at = state.spec.points.findIndex((x) => x.id === id), [x] = state.spec.points.splice(at, 1)
    state.spec.gone.push(gonePoint(x.id, x.area, x.text, at, { fixed: x.fixed, built: x.built }))
  }
  return state
}
function withoutEntry(state, kind, text) {
  const { points } = state.open.groups.find((g) => g.kind === kind), at = points.findIndex((x) => x.text === text)
  points.splice(at, 1)
  state.open.gone.push(goneEntry(kind, text, at))
  return state
}
const row = (p, k) => { let e = p.at(k); while (!e.classList.contains('point')) e = e.parent; return e }

test('a point that is not built goes with one click, is struck through at its old place, and comes back', async () => {
  const p = await opened('spec', { post: (c) => (c.do === 'take' ? without(notes(), 'S3') : notes()) })
  p.at('spec:1:S3:bin').focus()
  await p.click(p.at('spec:1:S3:bin'))
  assert.deepEqual(p.sent(), [take('spec', 'mS3')])
  assert.ok(!p.at('spec:1:S3=true') && !p.at('spec:1:S3:bin'))
  assert.match(p.main(), /Pages–Pictures stand beside the text\.S3 · will be taken out, and its number is not given againUndo○What happens/)
  assert.ok(row(p, 'spec:1:S3:back').classList.contains('gone'))
  assert.equal(p.find(row(p, 'spec:1:S3:back'), { cls: 'struck' }).textContent, 'Pictures stand beside the text.')
  assert.equal(keyboard(p), 'spec:1:S3:back')
  await p.click(p.at('spec:1:S3:back'))
  assert.deepEqual(p.sent()[1], { do: 'back', file: 'spec', mark: 'gS3' })
  assert.ok(p.at('spec:1:S3=true') && !p.at('spec:1:S3:back'))
  assert.equal(keyboard(p), 'spec:1:S3:bin')
})

test('nothing shows as gone before the server says so, and nothing is sent twice', async () => {
  const [answer, done] = held()
  const p = await opened('open', { post: () => answer })
  await p.click(p.at('point:1:Titles get lost.:bin'))
  await p.click(p.at('point:1:Titles get lost.:bin'))
  assert.deepEqual(p.sent(), [take('open', 'm:Titles get lost.')])
  assert.equal(p.at('point:1:Titles get lost.:bin').attrs['aria-disabled'], 'true')
  assert.ok(!p.main().includes('will be taken out'))
  done(withoutEntry(notes(), 'next', 'Titles get lost.'))
  await settle()
  await settle()
  assert.match(p.main(), /For the next wave2✗Read it on a phone\..*–Titles get lost\.will be taken outUndo•Two files/)
})

test('every kind of open point has a bin, a rule and a group of the project’s own have none', async () => {
  const p = await opened('open', { post: () => notes() })
  for (const [key, mark] of [['point:1:A search over all pages.', 'A search over all pages.'], ['ask:1:Which font?', 'Which font?'], ['ask:1:Which color?', 'Which color?']]) {
    await p.click(p.at(key + ':bin'))
    assert.deepEqual(p.sent().at(-1), take('open', 'm:' + mark))
  }
  assert.ok(!p.at('try:1:Read it on a phone.:bin'), 'it is taken out on its own page')
  const bins = [...p.all(p.$('large-body'), { cls: 'bin' })].map((b) => b.dataset.k)
  assert.ok(bins.length === 7 && !bins.some((k) => k.includes('A dark page')), bins.join())
  const q = await opened('try', { post: () => withoutEntry(notes(), 'try', 'Change a file.') })
  await q.click(q.at('try:1:Change a file.:bin'))
  assert.deepEqual(q.sent(), [take('open', 'm:Change a file.')])
  assert.match(q.main(), /1 of 2 tried.*–Change a file\.will be taken outUndo✗Read it/)
  const r = await opened('rules')
  assert.equal([...r.all(r.$('large-body'), { cls: 'bin' })].length, 0)
})

test('an open point of each kind stays in view with its way back, also as the last one of its group', async () => {
  const without = (kind, ...texts) => texts.reduce((state, text) => withoutEntry(state, kind, text), notes())
  for (const [doc, name, state, texts] of [
    ['open', 'ask', without('waiting', 'Which font?'), ['Which font?']],
    ['open', 'point', without('later', 'A search over all pages.'), ['A search over all pages.']],
    ['try', 'try', without('try', 'Make a site of your notes.', 'Change a file.', 'Read it on a phone.'), ['Make a site of your notes.', 'Change a file.', 'Read it on a phone.']],
  ]) {
    const p = await opened(doc, { state, post: () => notes() })
    for (const text of texts) {
      const its = row(p, `${name}:1:${text}:back`)
      assert.ok(its.classList.contains('gone') && its.textContent.includes(text + 'will be taken out'), text)
    }
    await p.click(p.at(`${name}:1:${texts[0]}:back`))
    assert.deepEqual(p.sent(), [{ do: 'back', file: 'open', mark: 'g:' + texts[0] }])
    assert.ok(p.at(`${name}:1:${texts[0]}:bin`) && !p.at(`${name}:1:${texts[0]}:back`), texts[0])
  }
})

test('neighbours, the last one of an area and all of a group stand where they stood', async () => {
  const p = await opened('spec', { state: without(notes(), 'S5', 'S3', 'S4') })
  // Each was taken out while the ones before it were gone.
  assert.match(p.main(), /All2.*Goal✓The program.*A thousand.*Pages–.*–.*–/)
  for (const id of ['S3', 'S4', 'S5']) assert.ok(p.at(`spec:1:${id}:back`), id)
  assert.equal([...p.main().matchAll(/Pages/g)].length, 1)
  assert.ok(p.main().indexOf('Pages') > p.main().indexOf('A thousand'))
  let state = notes()
  for (const text of ['Titles get lost.', 'Two files of one name.']) state = withoutEntry(state, 'next', text)
  const q = await opened('open', { state })
  assert.match(q.main(), /For the next wave1✗.*–Titles get lost\..*–Two files of one name\..*Later1/)
  // With no point left the document still has its page, or nobody could bring one back.
  const all = await opened('spec', { state: without(notes(), 'S1', 'S2', 'S3', 'S4', 'S5') })
  assert.ok(all.at('spec:1:S1:back') && all.at('spec:1:S5:back'))
})

test('a point that the filter hid before is not there because it is gone, and one that goes stays in view', async () => {
  // The commit has S3 as fixed, so that is what the page gets once it is gone.
  const p = await opened('spec', { state: without(notes(), 'S2'), post: () => without(spec('S3', { fixed: true }), 'S2', 'S3') })
  await p.click(p.at('filter:open'))
  assert.ok(!p.at('spec:1:S2:back') && p.at('spec:1:S3:bin'))
  await p.click(p.at('spec:1:S3:bin'))
  assert.ok(p.at('spec:1:S3:back'))
  await p.click(p.at('filter:open'))
  assert.ok(!p.at('spec:1:S3:back'), 'the filter counts again')
})

test('of a built point the page asks what the program shall do', async () => {
  const p = await opened('spec', { post: () => without(notes(), 'S1') })
  const bin = () => p.at('spec:1:S1:bin') || p.at('spec:1:S1:asked')
  assert.equal(bin().attrs['aria-expanded'], 'false')
  bin().focus()
  await p.click(bin())
  assert.deepEqual(p.sent(), [], 'nothing goes before the answer')
  assert.equal(bin().attrs['aria-expanded'], 'true')
  assert.match(p.main(), /The program can do this already\. What shall happen\?Take it out of the program as wellTake only the point outCancel/)
  assert.equal(keyboard(p), 'spec:1:S1:choice:0')
  await p.click(p.at('spec:1:S1:choice:2'))
  assert.ok(!p.main().includes('What shall happen?') && keyboard(p) === 'spec:1:S1:bin')
  // A second click on the bin closes it, too.
  await p.click(bin())
  await p.click(bin())
  assert.ok(!p.at('spec:1:S1:choice:0'))
  await p.click(bin())
  await p.click(p.at('spec:1:S1:choice:0'))
  assert.deepEqual(p.sent(), [take('spec', 'mS1', { program: true })])
  assert.equal(keyboard(p), 'spec:1:S1:back')
  const q = await opened('spec', { post: () => without(notes(), 'S1') })
  await q.click(q.at('spec:1:S1:bin'))
  await q.click(q.at('spec:1:S1:choice:1'))
  assert.deepEqual(q.sent(), [take('spec', 'mS1', { program: false })])
})

test('Escape closes the question and not the view', async () => {
  const p = await opened('spec')
  await p.click(p.at('spec:1:S1:bin'))
  let stopped = 0
  const box = p.at('spec:1:S1:choice:0').parent.parent
  const press = async (key) => { (box.onkeydown || box.heard.keydown)({ key, stopPropagation: () => { stopped++ } }); await settle() }
  await press('Tab')
  assert.ok(p.at('spec:1:S1:choice:0') && stopped === 0)
  await press('Escape')
  assert.ok(!p.at('spec:1:S1:choice:0') && stopped === 1 && p.isOpen())
})

test('what the commit cannot give back is said before it is lost', async () => {
  const state = spec('S3', { bin: 'changed' })
  state.changes = [{ kind: 'spec', text: 'Pictures stand beside the text.', file: 'factory/SPEC.md', from: { fixed: true }, to: { fixed: false }, undo: { do: 'spec', mark: 'mS3', fixed: true, answer: null } }]
  const p = await opened('spec', { state, post: () => notes() })
  await p.click(p.at('spec:1:S3:bin'))
  assert.match(p.main(), /changed since the last commit\. “Undo” brings it back only as it stands there\. This would be lost:Fixed → OpenTake it out all the sameCancel/)
  await p.click(p.at('spec:1:S3:choice:0'))
  assert.deepEqual(p.sent(), [take('spec', 'mS3', { lose: true })])
  // What no switch changes stands in no list, and is said beside what does.
  Object.assign(state.spec.points.find((x) => x.id === 'S3'), { more: true })
  const both = await opened('spec', { state })
  await both.click(both.at('spec:1:S3:bin'))
  assert.match(both.main(), /This would be lost:Fixed → Openwhat else is different since then in its words or its placeTake it out all the same/)
  // Where nobody can say what: that there is something. And both questions in one, where it is built as well.
  const q = await opened('spec', { state: spec('S1', { bin: 'changed' }), post: () => notes() })
  await q.click(q.at('spec:1:S1:bin'))
  assert.match(q.main(), /This would be lost:what else is different since then in its words or its placeThe program can do this already\./)
  await q.click(q.at('spec:1:S1:choice:0'))
  assert.deepEqual(q.sent(), [take('spec', 'mS1', { lose: true, program: true })])
})

test('an open question and a thing to try ask and say why as the points do', async () => {
  for (const [doc, name, kind, text] of [['open', 'ask', 'waiting', 'Which font?'], ['try', 'try', 'try', 'Change a file.']]) {
    const key = `${name}:1:${text}`, state = notes(), its = state.open.groups.find((g) => g.kind === kind).points.find((x) => x.text === text)
    its.bin = 'changed'
    const p = await opened(doc, { state, post: () => notes() })
    await p.click(p.at(key + ':bin'))
    assert.deepEqual(p.sent(), [], text)
    assert.match(row(p, key + ':asked').textContent, /changed since the last commit/, text)
    await p.click(p.at(key + ':choice:0'))
    assert.deepEqual(p.sent(), [take('open', 'm:' + text, { lose: true })])
    its.bin = 'new'
    const q = await opened(doc, { state })
    assert.match(row(q, key + ':bin').textContent, /can be taken out once the desk has committed it/, text)
  }
})

test('a bin that is off says why, in both languages', async () => {
  const state = spec('S4', { bin: 'new' }, spec('S5', { bin: 'unsure' }, spec('S1', { bin: 'building', wave: '002-old' })))
  state.open.groups[1].points[0].bin = 'twice'
  for (const [lang, old, now, fresh, unsure, twice] of [
    ['en', 'wave 002-old is building it, so it can be taken out only afterwards', 'can be taken out only afterwards', 'can be taken out once the desk has committed it', 'nobody can tell whether a wave is building it', 'stands there twice'],
    ['de', 'Welle 002-old baut daran, entfernen geht erst danach', 'entfernen geht erst danach', 'entfernen geht erst, wenn der Leitstand diesen Punkt eingetragen hat', 'nicht feststellen lässt, ob eine Welle daran baut', 'steht zweimal da'],
  ]) {
    const p = await opened('spec', { lang, state })
    for (const [id, words] of [['S1', old], ['S2', now], ['S4', fresh], ['S5', unsure]]) {
      const bin = p.at(`spec:1:${id}:bin`)
      assert.ok('disabled' in bin.attrs && bin.attrs.title.includes(words), `${lang} ${id}: ${bin.attrs.title}`)
      assert.ok(row(p, `spec:1:${id}:bin`).textContent.includes(words), `${lang} ${id}`)
      await p.click(bin)
    }
    await p.show({ view: 'doc', key: 'open' })
    assert.ok(row(p, 'point:1:A search over all pages.:bin').textContent.includes(twice), lang)
    assert.deepEqual(p.sent(), [])
  }
})

test('in German, too', async () => {
  const p = await opened('spec', { lang: 'de', state: without(notes(), 'S3') })
  assert.match(p.main(), /S3 · wird entfernt, die Nummer wird nicht neu vergebenRückgängig/)
  await p.click(p.at('spec:1:S1:bin'))
  assert.match(p.main(), /Das Programm kann das schon\. Was soll passieren\?Auch aus dem Programm ausbauenNur den Punkt entfernenAbbrechen/)
  assert.equal(p.at('spec:1:S1:asked').attrs['aria-label'], 'Entfernen: The program writes one page for each file.')
})

test('where nothing can be saved, and with a server from before, no bin works', async () => {
  const p = await opened('spec', { state: without(notes({ writable: false, why_not: 'settings.agent' }), 'S3') })
  for (const k of ['spec:1:S1:bin', 'spec:1:S4:bin', 'spec:1:S3:back']) assert.ok('disabled' in p.at(k).attrs, k)
  const state = notes()
  delete state.spec.gone
  delete state.open.gone
  for (const x of [...state.spec.points, ...state.open.groups.flatMap((g) => g.points)]) delete x.bin
  const q = await opened('spec', { state })
  assert.ok(q.at('spec:1:S3=true') && !q.at('spec:1:S3:bin'))
  await q.show({ view: 'doc', key: 'open' })
  assert.equal([...q.all(q.$('large-body'), { cls: 'bin' })].length, 0)
})

test('what was taken out stands among the changes of the owner, with a way back', async () => {
  const state = without(notes(), 'S3'), undo = { do: 'back', file: 'spec', mark: 'gS3' }
  state.changes = [{ kind: 'gone', text: 'Pictures stand beside the text.', file: 'factory/SPEC.md', from: { out: false }, to: { out: true }, undo }]
  const p = await opened('spec', { state, post: () => notes() })
  assert.match(p.side(), /there → taken outPictures stand beside the text\./)
  await p.click(p.at('undo:gone:Pictures stand beside the text.'))
  assert.deepEqual(p.sent(), [undo])
})

test('the invented project has a bin of each kind to try', async () => {
  const p = await opened('spec', { state: fixture('notes.json') })
  assert.ok('disabled' in p.at('spec:1:S8:bin').attrs && !('disabled' in p.at('spec:1:S9:bin').attrs))
  await p.click(p.at('spec:1:S1:bin'))
  assert.ok(p.at('spec:1:S1:choice:0'))
  await p.show({ view: 'doc', key: 'open' })
  assert.ok('disabled' in p.at('point:1:The first line of a page could be its title.:bin').attrs)
})
