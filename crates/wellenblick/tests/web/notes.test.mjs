// The switches in the project's documents: what each one sends, and what the page shows until the server has answered, when
// it refuses, and when somebody else wrote in the same file.
import assert from 'node:assert/strict'
import test from 'node:test'
import { noNotes, notes } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { serve } from './served.mjs'
import { held, opened, spec, without } from './switches.mjs'

test('a specification shows its points with their state, by area and by filter', async () => {
  const p = await opened('spec')
  assert.match(p.main(), /All5Fixed3Open2Not built yet4Goal✓The program writes one page.*S1 · built.*S2 · in work, wave 003-lists.*Pages○Pictures/)
  assert.match(p.main(), /S3 · not built yet · a proposal that you have not confirmed/)
  assert.match(p.main(), /S4 · not built yet · answer it, then it is fixed/)
  assert.match(p.main(), /May a page hold a script\?S5 · not built yetYour answer: never change/)
  assert.deepEqual(['S1', 'S2', 'S3', 'S4', 'S5'].map((id) => p.on(`spec:1:${id}=true`)), [true, true, false, false, true])
  await p.click(p.at('filter:open'))
  assert.ok(p.main().includes('Pictures') && !p.main().includes('The program') && !p.main().includes('Goal'))
  assert.equal(p.at('filter:open').attrs['aria-pressed'], 'true')
  await p.click(p.at('filter:unbuilt'))
  assert.ok(p.main().includes('A thousand') && !p.main().includes('The program'))
})

test('fixed and open: what is sent, and nothing shows as saved before the server says so', async () => {
  const [answer, done] = held()
  const p = await opened('spec', { post: () => answer })
  await p.click(p.at('spec:1:S3=true'))
  assert.deepEqual(p.sent(), [{ do: 'spec', mark: 'mS3', fixed: true, answer: null }])
  assert.deepEqual([p.on('spec:1:S3=true'), p.on('spec:1:S3=false')], [false, true])
  assert.equal(p.at('spec:1:S3=true').parent.attrs['aria-busy'], 'true')
  // The switch waits, and only this one.
  await p.click(p.at('spec:1:S3=true'))
  assert.equal(p.sent().length, 1)
  assert.ok(!p.at('spec:1:S1=false').attrs['aria-disabled'])
  done(spec('S3', { fixed: true, mark: 'new' }))
  await settle()
  await settle()
  assert.deepEqual([p.on('spec:1:S3=true'), p.waits('spec')], [true, '1'])
  // A click on what holds already sends nothing.
  await p.click(p.at('spec:1:S3=true'))
  assert.equal(p.sent().length, 1)
  await p.click(p.at('spec:1:S3=false'))
  assert.deepEqual(p.sent()[1], { do: 'spec', mark: 'new', fixed: false, answer: null })
})

test('a question is fixed by its answer, which can be changed; open takes it away', async () => {
  const p = await opened('spec', { post: (c) => spec('S4', { fixed: c.fixed, answer: c.fixed ? { date: '2027-03-05', text: c.answer } : null, mark: 'm' + c.answer }) })
  assert.ok('disabled' in p.at('spec:1:S4=true').attrs)
  await p.click(p.at('spec:1:S4:take'))
  assert.deepEqual(p.sent(), [], 'nothing was written')
  await p.type(p.at('spec:1:S4:text'), '  It stops. ')
  await p.click(p.at('spec:1:S4:take'))
  assert.deepEqual(p.sent(), [{ do: 'spec', mark: 'mS4', fixed: true, answer: 'It stops.' }])
  assert.ok(p.on('spec:1:S4=true') && p.main().includes('Your answer: It stops.') && !p.at('spec:1:S4:text'))
  await p.click(p.at('spec:1:S4:change'))
  assert.equal(p.at('spec:1:S4:text').value, 'It stops.')
  await p.click(p.at('spec:1:S4:cancel'))
  assert.ok(!p.at('spec:1:S4:text'))
  await p.click(p.at('spec:1:S4:change'))
  await p.type(p.at('spec:1:S4:text'), 'It asks.')
  await p.click(p.at('spec:1:S4:take'))
  assert.deepEqual(p.sent()[1], { do: 'spec', mark: 'mIt stops.', fixed: true, answer: 'It asks.' })
  await p.click(p.at('spec:1:S4=false'))
  assert.deepEqual(p.sent()[2], { do: 'spec', mark: 'mIt asks.', fixed: false, answer: null })
})

test('a point that no longer fits the filter stays until the filter or the document changes', async () => {
  const p = await opened('spec', { post: () => spec('S3', { fixed: true, mark: 'n' }) })
  await p.click(p.at('filter:open'))
  await p.click(p.at('spec:1:S3=true'))
  assert.ok(p.on('spec:1:S3=true'))
  await p.click(p.at('filter:open'))
  assert.ok(!p.at('spec:1:S3=true'))
  const q = await opened('spec', { post: () => spec('S3', { fixed: true, mark: 'n' }) })
  await q.click(q.at('filter:open'))
  await q.click(q.at('spec:1:S3=true'))
  q.says.get = () => spec('S3', { fixed: true, mark: 'n' })
  await q.show({ view: 'doc', key: 'rules' })
  await q.show({ view: 'doc', key: 'spec' })
  assert.ok(!q.at('spec:1:S3=true') && q.at('spec:1:S4=true'))
})

test('open points: answers, own words, and the group; a failed try stands among those for the next wave', async () => {
  const text = '# Open points\n\n## Later\n\n- A search.\n\n## Ideas\n\nSome words.\n\n- A dark page.\n'
  const p = await opened('open', { post: () => notes(), say: { '/api/document': () => ({ file: 'factory/OPEN.md', text, changed: 1, missing: false, cut: false }) } })
  assert.match(p.main(), /Waiting for you3.*Which color\?Your answer: green change take back.*For the next wave3✗Read it on a phone\.Your words: the table is cut off.*Later1.*Ideas1Some words\.A dark page\.$/)
  await p.click(p.at('ask:1:Watch pictures, too?:1'))
  await p.type(p.at('ask:1:Which font?:text'), 'A round one')
  await p.click(p.at('ask:1:Which font?:take'))
  await p.click(p.at('ask:1:Which color?:clear'))
  await p.click(p.at('point:1:Titles get lost.=later'))
  await p.click(p.at('point:1:A search over all pages.=next'))
  assert.deepEqual(p.sent(), [
    { do: 'answer', mark: 'm:Watch pictures, too?', text: 'No' }, { do: 'answer', mark: 'm:Which font?', text: 'A round one' },
    { do: 'answer', mark: 'm:Which color?', text: null }, { do: 'point', mark: 'm:Titles get lost.', to: 'later' },
    { do: 'point', mark: 'm:A search over all pages.', to: 'next' },
  ])
  assert.ok(!p.at('try:1:Read it on a phone.=works'), 'its switch is on the page of the tries')
  await p.click(p.at('open:try:1:Read it on a phone.'))
  assert.equal(p.get('A.open.key'), 'try')
})

test('a quick answer leaves what was typed in the field', async () => {
  const p = await opened('open', { post: () => reply(422, { errors: [{ key: 'text', text: 'no' }] }) })
  await p.type(p.at('ask:1:Watch pictures, too?:text'), 'Only small ones')
  await p.click(p.at('ask:1:Watch pictures, too?:0'))
  assert.equal(p.at('ask:1:Watch pictures, too?:text').value, 'Only small ones')
})

test('to try by hand: works, does not work with a sentence, and back to new', async () => {
  const p = await opened('try', { post: () => notes() })
  assert.ok(p.main().includes('2 of 3 tried') && p.main().includes('tried on 2027-03-02'))
  assert.ok(!p.at('try:1:Make a site of your notes.:text'), 'nothing is asked before it was tried')
  await p.click(p.at('try:1:Make a site of your notes.=fails'))
  await p.click(p.at('try:1:Change a file.=works'))
  await p.click(p.at('try:1:Read it on a phone.:change'))
  await p.type(p.at('try:1:Read it on a phone.:text'), 'the table is gone')
  await p.click(p.at('try:1:Read it on a phone.:take'))
  assert.deepEqual(p.sent(), [
    { do: 'try', mark: 'm:Make a site of your notes.', state: 'fails', says: null }, { do: 'try', mark: 'm:Change a file.', state: 'new', says: null },
    { do: 'try', mark: 'm:Read it on a phone.', state: 'fails', says: 'the table is gone' },
  ])
  assert.match((await opened('try', { state: without({ open: { file: 'factory/OPEN.md', groups: [] } }) })).main(), /nothing to try/)
})

test('build rules: a proposal comes into force and goes back, and each rule is shown with the number of the file', async () => {
  const p = await opened('rules', { post: () => ({ ...notes(), said: ['It is rule 5.'] }) })
  assert.match(p.main(), /Proposals1\?Every error names its line\. Also a warning\.nobody wants to search\..*In force2Code✓1\. Search before you write\. Look around\.two versions drift apart\..*Tests✓4\. Never/)
  await p.click(p.at('rule:1:Every error names its line=true'))
  assert.ok(p.main().includes('It is rule 5.'))
  await p.click(p.at('rule:1:Search before you write=false'))
  assert.deepEqual(p.sent(), [{ do: 'rule', mark: 'm:**Every error names its line.** Also a warning. *Why: nobody wants to search.*', holds: true }, { do: 'rule', mark: 'mR1', holds: false }])
})

test('a proposal that was in force says which number it had and gets back', async () => {
  const state = (was) => { const s = notes(); s.open.groups.find((g) => g.kind === 'rules').points[0].was = was; return s }
  const line = (n, lang) => ({ en: `was rule ${n} and gets this number back`, de: `war Regel ${n} und bekommt diese Nummer wieder` }[lang])
  for (const lang of ['en', 'de']) assert.ok((await opened('rules', { state: state(3), lang })).main().includes(line(3, lang)))
  assert.doesNotMatch((await opened('rules', { state: state(null) })).main(), /this number back/)
  // A server from before does not know the field.
  assert.doesNotMatch((await opened('rules', { state: state(undefined) })).main(), /this number back/)
})

test('while a wave is built, the page of the rules says from when on a click holds', async () => {
  const about = async (over) => /Wave 003-lists has started.*Its rules are fixed: what you switch here holds from the next wave on/.test((await opened('rules', { state: notes(over) })).main())
  assert.deepEqual([await about({}), await about({ building: null }), await about({ writable: false, why_not: 'why.agent' })], [true, false, false])
})

test('the waiting wave: lanes, size, and what keeps it from starting', async () => {
  const p = await opened('wave', { state: notes({ building: null }), post: () => notes() })
  assert.ok(!p.asked.some((a) => a.path === '/api/document' && a.query.get('key') === 'wave'), 'that one is the plan of the wave on the board')
  assert.match(p.main(), /start it in the chat.*004-pagesPages that are nice to read\.✓OU The folderpoints of the specification: S4.*CO Colors for codebuilds on DA: take in DA first/)
  assert.match(p.main(), /6 to 12 agents · not with this number of lanes: small.*One point of the specification is still open:S4 What happens when the folder has files\?To the open points/)
  assert.ok('disabled' in p.at('lane:CO=true').attrs && 'disabled' in p.at('size=small').attrs)
  await p.click(p.at('lane:DA=true'))
  await p.click(p.at('size=full'))
  assert.deepEqual(p.sent(), [{ do: 'lane', wave: '004-pages', mark: 'mW', id: 'DA', in: true }, { do: 'size', wave: '004-pages', mark: 'mW', size: 'full' }])
  await p.click(p.at('wave:open'))
  assert.deepEqual([p.get('A.open.key'), p.at('filter:open').attrs['aria-pressed']], ['spec', 'true'])
})

test('a wave that may start says so, and one without a lane does not', async () => {
  const wave = (over) => ({ state: notes({ wave: { ...notes().wave, blocked_by: [], ...over } }) })
  assert.match((await opened('wave', wave({}))).main(), /All points of this wave are fixed\./)
  assert.match((await opened('wave', wave({ lanes: [{ id: 'A', title: 'a', after: null, in: true, spec: [] }] }))).main(), /names no point/)
  assert.match((await opened('wave', wave({ problems: ['two lanes own src/'] }))).main(), /cannot start yet\.two lanes own src\//)
  const none = await opened('wave', wave({ lanes: notes().wave.lanes.map((l) => ({ ...l, in: false })) }))
  assert.ok(none.main().includes('Without a lane') && !none.main().includes('are fixed'))
})

test('two quick clicks go one after the other, and the second knows the mark the first one made', async () => {
  const [first, done] = held()
  let n = 0
  const p = await opened('wave', { post: (c) => {
    if (n++) return notes({ wave: { ...notes().wave, mark: 'w3' } })
    return first.then(() => { const s = notes(); Object.assign(s.wave, { mark: 'w2' }); s.wave.lanes.find((l) => l.id === c.id).in = c.in; return s })
  } })
  await p.click(p.at('lane:DA=true'))
  await p.click(p.at('lane:OU=false'))
  assert.equal(p.sent().length, 1, 'the second one waits for its turn')
  done()
  for (let i = 0; i < 4; i++) await settle()
  assert.deepEqual(p.sent().map((c) => [c.id, c.mark]), [['DA', 'mW'], ['OU', 'w2']])
})

test('a rule that moves gives the others new marks, and a click that waits follows its own', async () => {
  const [first, done] = held()
  // A server from before gives the rules behind the moved one new numbers.
  const after = notes()
  after.rules.rules = [{ ...after.rules.rules[1], n: 1, mark: 'mR2-as-1' }]
  let n = 0
  const p = await opened('rules', { post: () => (n++ ? notes() : first.then(() => after)) })
  await p.click(p.at('rule:1:Search before you write=false'))
  await p.click(p.at('rule:1:Never weaken a test=false'))
  done()
  for (let i = 0; i < 4; i++) await settle()
  assert.deepEqual(p.sent().map((c) => c.mark), ['mR1', 'mR2-as-1'])
})

test('a refusal goes back, says why, and keeps what was typed', async () => {
  const p = await opened('spec', { post: () => reply(422, { errors: [{ key: 'answer', text: 'This looks like a secret.' }] }) })
  await p.type(p.at('spec:1:S4:text'), 'mine')
  await p.click(p.at('spec:1:S4:take'))
  assert.deepEqual(p.warns(), ['Not saved: What happens when the folder has files?This looks like a secret.'])
  assert.deepEqual([p.on('spec:1:S4=false'), p.at('spec:1:S4:text').value], [true, 'mine'])
  // Another document and back: the text is still there, and the message has been seen.
  await p.show({ view: 'doc', key: 'rules' })
  await p.show({ view: 'doc', key: 'spec' })
  assert.deepEqual([p.warns(), p.at('spec:1:S4:text').value], [[], 'mine'])
  // What was refused is not said any more once a later click was saved.
  await p.click(p.at('spec:1:S4:take'))
  assert.equal(p.warns().length, 1)
  p.says.post = () => spec('S4', { fixed: true, answer: { date: '2027-03-05', text: 'mine' }, mark: 'n' })
  await p.click(p.at('spec:1:S4:take'))
  assert.deepEqual([p.warns(), p.on('spec:1:S4=true')], [[], true])
})

test('after a click the document and who changed it are asked for again', async () => {
  const p = await opened('spec', { post: () => spec('S3', { fixed: true, mark: 'n' }) })
  const before = ['/api/document', '/api/changes'].map(p.count)
  await p.click(p.at('spec:1:S3=true'))
  assert.deepEqual(['/api/document', '/api/changes'].map((x, i) => p.count(x) > before[i]), [true, true])
})

test('a switch and a field have a name for a screen reader', async () => {
  const p = await opened('spec')
  const { attrs } = p.at('spec:1:S3=true').parent
  assert.deepEqual([attrs.role, attrs['aria-label']], ['group', 'S3: fixed or open'])
  assert.equal(p.at('spec:1:S4:text').attrs['aria-label'], 'Your answer')
})

test('without an answer nobody claims that it was saved, or that it was not', async () => {
  const p = await opened('spec', { post: () => { throw new Error('gone') } })
  await p.click(p.at('spec:1:S3=true'))
  assert.match(p.warns()[0], /It is not certain that this was saved: Pictures/)
  assert.ok(p.on('spec:1:S3=false'))
  p.says.post = () => reply(500)
  await p.click(p.at('spec:1:S3=true'))
  assert.match(p.warns()[0], /not certain.*500/)
})

test('a new state comes in every few seconds and leaves what is being typed', async () => {
  const p = await opened('open')
  const field = p.at('ask:1:Which font?:text')
  field.focus()
  Object.assign(field, { selectionStart: 2, selectionEnd: 2 })
  await p.type(field, 'half a sent')
  p.says.get = () => { const s = notes(); s.open.groups[0].points.push({ ...s.open.groups[0].points[0], text: 'Found by the desk.', mark: 'x' }); return s }
  const before = p.count('/api/notes')
  await p.pass(1000)
  assert.equal(p.count('/api/notes'), before)
  await p.pass(6000)
  assert.ok(p.count('/api/notes') > before && p.main().includes('Found by the desk.'))
  const now = p.get('document.activeElement')
  assert.deepEqual([now.dataset.k, now.value, now.selectionStart], ['ask:1:Which font?:text', 'half a sent', 2])
  assert.notEqual(now, field, 'it was drawn anew')
  // Nothing is read for a view without switches.
  await p.show({ view: 'tests' })
  const then = p.count('/api/notes')
  await p.pass(9000)
  assert.equal(p.count('/api/notes'), then)
})

test('an answer from before a change does not undo it', async () => {
  const [old, done] = held()
  const p = await opened('spec', { post: () => spec('S3', { fixed: true, mark: 'n' }) })
  p.says.get = () => old
  p.get('loadNotes')()
  await p.click(p.at('spec:1:S3=true'))
  done(notes())
  await settle()
  await settle()
  await p.click(p.at('filter:fixed'))
  assert.ok(p.on('spec:1:S3=true'))
  // None is begun either while a change is on its way: it would be from before that one, and come after it.
  const [saved, save] = held()
  p.says.post = () => saved
  await p.click(p.at('spec:1:S3=false'))
  const before = p.count('/api/notes')
  await p.pass(6000)
  assert.equal(p.count('/api/notes'), before)
  save(notes())
  await p.pass(6000)
  assert.ok(p.on('spec:1:S3=false') && p.count('/api/notes') > before)
})

test('the keyboard stays on the switch', async () => {
  const p = await opened('spec', { post: () => spec('S3', { fixed: true, mark: 'n' }) })
  p.at('spec:1:S3=true').focus()
  await p.click(p.at('spec:1:S3=true'))
  assert.equal(p.get('document.activeElement').dataset.k, 'spec:1:S3=true')
})

test('two entries that say the same are switched one by one', async () => {
  const state = notes()
  state.open.groups[0].points = [{ ...state.open.groups[0].points[0], mark: 'a' }, { ...state.open.groups[0].points[0], mark: 'b' }]
  const p = await opened('open', { state, post: () => state })
  await p.click(p.at('point:2:Titles get lost.=later'))
  assert.equal(p.sent()[0].mark, 'b')
})

test('a hidden part of an answer is not written back', async () => {
  const p = await opened('spec', { state: spec('S5', { answer: { date: '2027-03-04', text: 'the key ••• works' } }), post: () => notes() })
  assert.ok(p.main().includes('the key ••• works'))
  await p.click(p.at('spec:1:S5:change'))
  assert.equal(p.at('spec:1:S5:text').value, '')
  await p.click(p.at('spec:1:S5:cancel'))
  const open_ = await opened('spec', { state: spec('S5', { fixed: false, answer: { date: '2027-03-04', text: 'the key •••' } }), post: () => notes() })
  await open_.click(open_.at('spec:1:S5=true'))
  assert.deepEqual(open_.sent(), [{ do: 'spec', mark: 'mS5', fixed: true, answer: null }])
})

test('text from the files stays text', async () => {
  const bad = '<img src=x onerror=alert(1)>'
  const state = spec('S3', { text: bad, area: bad })
  state.wrong = ['factory/SPEC.md:3: ' + bad]
  state.changes = [{ file: bad, kind: 'spec', text: bad, from: { answer: bad }, to: { answer: null }, undo: null }]
  const p = await opened('spec', { state })
  assert.equal(p.main().split(bad).length, 4)
  assert.equal(p.side().split(bad).length, 4)
  assert.ok(![...p.all(p.$('large-body'), {})].some((e) => e.tagName === 'IMG'))
})

test('the owner’s changes stand beside the document, each with a way back', async () => {
  const undo = { do: 'spec', mark: 'mS3', fixed: false, answer: null }
  const changes = [
    { file: 'factory/SPEC.md', kind: 'spec', text: 'Pictures', from: { fixed: false, answer: null }, to: { fixed: true, answer: null }, undo },
    { file: 'factory/OPEN.md', kind: 'try', text: 'Read it', from: { state: 'new', says: null }, to: { state: 'fails', says: 'cut off' }, undo: { do: 'try', mark: 'q', state: 'new', says: null } },
    { file: 'factory/OPEN.md', kind: 'answer', text: 'Which color?', from: { answer: 'red' }, to: { answer: { date: '2027-03-05', text: 'green' } }, undo: { do: 'answer', mark: 'w', text: 'red' } },
    { file: 'factory/waves/004-pages.json', kind: 'size', text: '', from: { size: 'lean' }, to: { size: 'full' }, undo: null },
  ]
  const p = await opened('spec', { state: notes({ changes }), post: () => notes() })
  assert.match(p.side(), /Open → FixedPicturesfactory\/SPEC\.mdTake back/)
  assert.match(p.side(), /not tried yet → Does not workYour words: cut offRead it.*Your answer: red → greenWhich color\?.*lean → fullSizefactory\/waves\/004-pages\.json/)
  assert.ok(!p.side().includes('null'))
  p.at('undo:spec:Pictures').focus()
  await p.click(p.at('undo:spec:Pictures'))
  assert.deepEqual(p.sent(), [undo])
  assert.ok(p.side().includes('None yet.'))
  assert.equal(p.get('document.activeElement').dataset.k, 'changes', 'the row is gone, the keyboard stays near it')
})

test('the list says how much waits for the owner', async () => {
  const p = await opened('spec')
  assert.deepEqual(['spec', 'open', 'try', 'rules', 'wave', 'decisions'].map(p.waits), ['2', '2', '1', '1', '', ''])
  assert.equal(p.find(p.at('try'), { cls: 'waiting' }).attrs['aria-label'], '1 waiting for you')
})

test('files that cannot be written have no switch that works, and the page says why', async () => {
  const changes = [{ file: 'factory/SPEC.md', kind: 'spec', text: 'Pictures', from: { fixed: false }, to: { fixed: true }, undo: { do: 'spec', mark: 'mS3', fixed: false, answer: null } }]
  const p = await opened('spec', { state: notes({ changes, writable: false, why_not: 'why.agent' }) })
  assert.ok('disabled' in p.at('spec:1:S3=true').attrs && !p.at('spec:1:S4:text') && !p.at('spec:1:S5:change'))
  assert.deepEqual(p.warns(), [p.get("WB.t('set.why.agent')")])
  assert.ok(p.side().includes('Open → Fixed') && !p.at('undo:spec:Pictures'))
  const why = async (why_not) => (await opened('spec', { state: notes({ writable: false, why_not }) })).warns()[0]
  assert.match(await why('why.file'), /one of these files cannot be read or written/)
  assert.match(await why('why.broken'), /settings of this computer are broken/)
  assert.equal(await why('why.new'), p.get("WB.t('set.why.other')"))
})

test('a document without entries reads as before, and lines nobody can read are named', async () => {
  const say = { '/api/document': () => ({ file: 'factory/SPEC.md', text: '# Our spec\n\nWords only.\n', changed: 1, missing: false, cut: false }) }
  const p = await opened('spec', { state: noNotes({ wrong: ['factory/SPEC.md:7: no number'] }), say })
  assert.ok(p.main().includes('Words only.') && !p.at('filter:all'))
  assert.match(p.warns()[0], /factory\/SPEC\.md:7: no number/)
  await p.show({ view: 'doc', key: 'rules' })
  assert.deepEqual(p.warns(), [], 'it stands on the page of its file')
  await p.show({ view: 'doc', key: 'try' })
  assert.ok(p.main().includes('Words only.'))
})

test('without the switches the documents still open, and nothing pretends to be up to date', async () => {
  const p = await opened('spec', { say: { '/api/document': () => ({ file: 'factory/SPEC.md', text: '# S\n\nThe words.\n', changed: 1, missing: false, cut: false }) } })
  p.says.get = () => reply(500)
  await p.pass(6000)
  assert.match(p.warns()[0], /may be out of date/)
  assert.ok(p.at('spec:1:S3=true'))
  const none = await opened('spec', { state: null, say: { '/api/notes': () => reply(500), '/api/document': () => ({ file: 'factory/SPEC.md', text: '# S\n\nThe words.\n', changed: 1, missing: false, cut: false }) } })
  assert.match(none.main(), /The switches cannot be shown.*The words\./)
})

test('a replay says that these are the files of today', async () => {
  const p = await opened('spec', { live: false })
  assert.ok(p.main().includes('These are the files of today'))
  assert.ok(!(await opened('spec')).main().includes('These are the files of today'))
})

test('the switches work before the first wave', async () => {
  const p = await serve({ live: true, say: { '/api/runs': () => [], '/api/notes': () => notes() } })
  p.streams[0].say('snapshot', { run: null, agents: [], events: [], locks: [], skipped: 0, notes: [], machine: null })
  await p.show({ view: 'doc', key: 'spec' })
  assert.ok(p.find(p.$('large-body'), { at: 'spec:1:S3=true' }))
})

test('every word of the switches is there in German, too', async () => {
  const p = await opened('spec', { lang: 'de' })
  assert.match(p.main(), /Alles5Fest3Offen2/)
  await p.show({ view: 'doc', key: 'open' })
  assert.match(p.main(), /Wartet auf dich.*Nächste WelleSpäter/)
  await p.show({ view: 'doc', key: 'try' })
  assert.match(p.main(), /GehtGeht nicht/)
  await p.show({ view: 'doc', key: 'rules' })
  assert.match(p.main(), /VorschlagGilt/)
  await p.show({ view: 'doc', key: 'wave' })
  assert.match(p.main(), /DabeiNicht dabei/)
  const english = Object.values(p.get('WB.words').en).filter((t) => t.length > 12)
  for (const t of english) assert.ok(!p.main().includes(t) || Object.values(p.get('WB.words').de).includes(t), t)
})
