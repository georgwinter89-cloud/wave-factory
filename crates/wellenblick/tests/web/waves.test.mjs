// The page of the wave plans: the wave that runs and the one that waits.
import assert from 'node:assert/strict'
import test from 'node:test'
import { noNotes, notes } from './answers.mjs'
import { opened } from './switches.mjs'

const PLAN = JSON.stringify({ goal: 'Lists that hold lists.', size: 'full', lanes: [{ id: 'PA', title: 'The parser', text: 'Read lists in lists.' }] })
const plan = { '/api/document': (q) => ({ file: q.get('key') === 'wave' ? 'factory/waves/001-lists.json' : 'x.md', text: PLAN, changed: 1, missing: false, cut: false }) }

test('the wave that runs stands above the one that waits, each with its name, goal, size and lanes', async () => {
  const p = await opened('wave')
  assert.match(p.main(), /003-listsrunningLists that hold lists\.✓PA The parserpoints of the specification: S2.*✓HT The pagesbuilds on PA.*○CL The command.*Out.*Sizefull.*004-pageswaitingPages that are nice to read\.This wave has not started.*✓OU The folder/)
  assert.equal(p.main().split('This wave has not started').length, 2, 'said once, of the waiting one')
  // Only the waiting one has switches.
  assert.ok(p.at('lane:OU=true') && p.at('size=full') && !p.at('lane:PA=true'))
  assert.equal([...p.all(p.$('large-body'), { cls: 'pick' })].length, 4, 'three lanes and the size')
  await p.click(p.at('lane:DA=true'))
  assert.equal(p.sent()[0].wave, '004-pages')
  const de = await opened('wave', { lang: 'de' })
  assert.match(de.main(), /003-listsläuft.*Nicht dabei.*Größevoll.*004-pageswartet.*Aufgabe zeigen/)
})

test('a lane’s task opens on a click, for each wave by itself, and stays open while the notes are read anew', async () => {
  const state = notes()
  state.wave.lanes[0].id = 'PA'
  const p = await opened('wave', { state })
  assert.doesNotMatch(p.main(), /Read lists in lists|Ask before a file/)
  const button = p.at('task:003-lists:PA')
  assert.deepEqual([button.attrs['aria-expanded'], button.attrs['aria-label']], ['false', 'Lane PA: Show the task'])
  button.focus()
  await p.click(button)
  assert.match(p.main(), /Hide the taskRead lists in lists\./)
  assert.doesNotMatch(p.main(), /Ask before a file/)
  assert.deepEqual([p.at('task:003-lists:PA').attrs['aria-expanded'], p.get('document.activeElement').dataset.k], ['true', 'task:003-lists:PA'])
  p.says.get = () => { const s = notes(); s.wave.goal = 'Another goal.'; return s }
  await p.pass(6000)
  assert.match(p.main(), /Another goal\./)
  assert.match(p.main(), /Read lists in lists\./)
  await p.click(p.at('task:003-lists:PA'))
  assert.doesNotMatch(p.main(), /Read lists in lists/)
})

test('a wave that waits alone looks as before, with its goal and tasks', async () => {
  const p = await opened('wave', { state: notes({ building: null }) })
  assert.match(p.main(), /This wave has not started.*004-pagesPages that are nice to read\./)
  assert.doesNotMatch(p.main(), /004-pageswaiting/)
  await p.click(p.at('task:004-pages:OU'))
  assert.match(p.main(), /Ask before a file is lost\./)
})

test('a wave that runs alone is the plan of the wave on the board', async () => {
  const p = await opened('wave', { state: notes({ wave: null }), say: plan })
  assert.match(p.main(), /GoalLists that hold lists\.Lanes.*The parser/)
  assert.ok(!p.at('task:003-lists:PA'))
})

test('a server from before names the running wave only, and the page is the one of before', async () => {
  const state = notes({ building: { wave: '003-lists', points: ['S2'] } })
  delete state.wave.goal
  for (const l of state.wave.lanes) delete l.text
  const p = await opened('wave', { state })
  assert.match(p.main(), /This wave has not started.*004-pages✓OU The folder/)
  assert.doesNotMatch(p.main(), /003-lists|undefined|Show the task/)
})

test('plans are outside input: what is no text or no list breaks nothing', async () => {
  const odd = { wave: '003-lists', goal: 7, size: null, lanes: [{ id: 'PA', title: null, after: null, in: true, spec: null, text: ['x'] }] }
  const p = await opened('wave', { state: notes({ building: { points: [], ...odd } }) })
  await p.click(p.at('task:003-lists:PA'))
  assert.match(p.main(), /004-pages/)
  assert.doesNotMatch(p.main(), /undefined|cannot be shown/)
  const none = await opened('wave', { state: noNotes({ building: { wave: 'x', points: [], lanes: null } }), say: plan })
  assert.match(none.main(), /The parser/)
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
