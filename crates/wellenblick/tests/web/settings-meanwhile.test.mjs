// The settings page when the files change under it: what stays of the owner's input, and what is put on top of what.
import assert from 'node:assert/strict'
import test from 'node:test'
import { settings } from './answers.mjs'
import { reply } from './browser.mjs'
import { done, opened } from './settings.mjs'

test('when somebody else changed the files, it says what, and keeps the input', async () => {
  const p = await opened({ post: () => reply(409, { error: 'changed' }) })
  await p.drag(24)
  await p.click(p.button('tab.project'))
  await p.click(p.button('precheck.1'))
  await p.type(p.button('edit.text'), 'mine')
  p.says.get = () => settings({ machine: { slots: 8 }, project: { precheck: [{ name: 'clippy', run: 'cargo clippy' }] }, seen: { machine: 'm2', project: 'p2' } })
  await p.click(p.button('save'))
  assert.match(p.news(), /changed the settings in the meantime.*Places: 20 → 8.*format: cargo fmt --check → –.*your input is still here/)
  assert.deepEqual(p.deltas(), ['Memory: 32 GB → 24 GB'])
  await p.click(p.find(p.main, { text: 'Take over' }))
  assert.deepEqual(p.deltas().at(-1), 'Quick checks: clippy: cargo clippy → clippy: mine', 'the entry is found again where it stands now')
  p.says.post = (body) => done(body, { machine: { slots: 8, ...body.machine }, project: body.project })
  await p.click(p.button('save'))
  assert.deepEqual(p.sent()[1].seen, { machine: 'm2', project: 'p2' })
  assert.match(p.news(), /^Saved/)
})

// The page after a save that was refused because the file has changed: `old` stood in it, the owner did `act`, `now` stands there.
async function meanwhile(old, act, now) {
  const p = await opened({ get: () => settings({ project: { programs: old } }), post: () => reply(409, { error: 'changed' }) })
  await p.click(p.button('tab.project'))
  const edit = async (at, field, text) => { await p.click(p.button(at)); await p.type(p.button('edit.' + field), text) }
  const take = () => p.click(p.find(p.main, { text: 'Take over' }))
  await act({ ...p, edit, take })
  p.says.get = () => settings({ project: { programs: now }, seen: { machine: 'm1', project: 'p2' } })
  await p.click(p.button('save'))
  return Object.assign(p, { take, again: async () => { await p.click(p.button('save')); return p.sent().at(-1).project.programs } })
}

test('a list that somebody else changed too keeps their changes: only what the owner changed is put on top', async () => {
  const blender = { name: 'Blender', note: 'draws pictures', command: 'blender' }, jq = { name: 'jq', note: '' }
  const five = { ...blender, command: 'blender-5' }, rg = { name: 'rg', note: 'searches' }
  // Another entry was edited.
  const p = await meanwhile([blender, jq], async ({ edit, take }) => { await edit('programs.1', 'text', 'reads JSON'); await take() }, [five, jq, rg])
  assert.match(p.news(), /Programs: Blender: draws pictures \(command: blender\) → Blender: draws pictures \(command: blender-5\)/)
  assert.deepEqual(p.deltas(), ['Programs: jq → jq: reads JSON'])
  assert.deepEqual(await p.again(), [five, { name: 'jq', note: 'reads JSON' }, rg])
  // The same entry, also under another name.
  const same = await meanwhile([blender, jq], async ({ edit, take }) => { await edit('programs.0', 'text', 'renders'); await take(); await edit('programs.0', 'name', 'Blender 5'); await take() }, [five, jq])
  assert.deepEqual(await same.again(), [{ name: 'Blender 5', note: 'renders', command: 'blender-5' }, jq])
  // Both changed one field: the owner's words count, and the foot says what they replace.
  const both = await meanwhile([blender], async ({ edit, take }) => { await edit('programs.0', 'text', 'mine'); await take() }, [{ ...five, note: 'theirs' }])
  assert.deepEqual(both.deltas(), ['Programs: Blender: theirs → Blender: mine'])
  // Taken out, by the owner and by somebody else.
  const out = await meanwhile([blender, jq], async (page) => { await page.click(page.button('programs.0')); await page.click(page.find(page.main, { text: 'Remove' })) }, [five, jq, rg])
  assert.deepEqual(await out.again(), [jq, rg])
  const gone = await meanwhile([blender, jq], async ({ edit, take }) => { await edit('programs.1', 'text', 'reads JSON'); await take() }, [rg])
  assert.deepEqual(await gone.again(), [rg, { name: 'jq', note: 'reads JSON' }], 'what the owner wrote is not lost, and Blender does not come back')
  // Both entered the same program: what the owner left empty is no change.
  const twice = await meanwhile([jq], async ({ edit, take }) => { await edit('programs.add', 'name', 'Blender'); await take(); await edit('programs.add', 'name', 'rg'); await take() }, [jq, five])
  assert.deepEqual(await twice.again(), [jq, five, { name: 'rg', note: '' }])
})

test('an entry that is still being typed goes on from what the file holds by then', async () => {
  const blender = { name: 'Blender', note: 'draws pictures', command: 'blender' }, now = { name: 'Blender', note: 'draws', command: 'blender-5' }
  const p = await meanwhile([blender], async ({ edit, click, button }) => {
    await click(button('jobs4'))
    await edit('programs.0', 'name', 'Blender 5')
  }, [now])
  assert.deepEqual([p.button('edit.name').value, p.button('edit.text').value], ['Blender 5', 'draws'])
  await p.take()
  assert.deepEqual(await p.again(), [{ name: 'Blender 5', note: 'draws', command: 'blender-5' }])
})

test('the open entry stays the one it is, also when its old name belongs to another one after saving', async () => {
  const p = await opened({ get: () => settings({ project: { programs: [{ name: 'A', note: 'first' }] } }) })
  await p.click(p.button('tab.project'))
  const take = () => p.click(p.find(p.main, { text: 'Take over' }))
  await p.click(p.button('programs.0'))
  await p.type(p.button('edit.name'), 'C')
  await take()
  await p.click(p.button('programs.add'))
  await p.type(p.button('edit.name'), 'A')
  await take()
  await p.click(p.button('programs.0'))
  await p.type(p.button('edit.text'), 'for C')
  p.says.post = (body) => done(body, { project: body.project })
  await p.click(p.button('save'))
  assert.deepEqual([p.button('edit.name').value, p.button('edit.text').value], ['C', 'for C'])
  await take()
  await p.click(p.button('save'))
  assert.deepEqual(p.sent().at(-1).project.programs, [{ name: 'C', note: 'for C' }, { name: 'A', note: '' }])
})

test('a list that cannot be read for a while keeps what the owner changed in it', async () => {
  const blender = { name: 'Blender', note: 'draws pictures', command: 'blender' }, jq = { name: 'jq', note: 'reads' }
  const five = { ...blender, command: 'blender-5' }
  const acts = {
    removed: [async (p) => p.click(p.find(p.main, { text: 'Remove' })), [jq]],
    renamed: [async (p) => { await p.type(p.button('edit.name'), 'B'); await p.take() }, [{ ...five, name: 'B' }, jq]],
    emptied: [async (p) => { await p.type(p.button('edit.text'), ''); await p.take() }, [{ ...five, note: '' }, jq]],
    typed: [async (p) => p.type(p.button('edit.text'), 'mine'), [{ ...five, note: 'mine' }, jq]],
  }
  for (const [what, [act, wanted]] of Object.entries(acts)) {
    for (const hidden of [[], null]) {
      const p = await opened({ get: () => settings({ project: { programs: [blender, jq] } }), post: () => reply(409, { error: 'changed' }) })
      p.take = () => p.click(p.find(p.main, { text: 'Take over' }))
      await p.click(p.button('tab.project'))
      await p.click(p.button('jobs4'))
      await p.click(p.button('programs.0'))
      await act(p)
      p.says.get = () => { const s = settings({ project: { programs: hidden } }); s.project.locked = ['programs']; return s }
      await p.click(p.button('save'))
      assert.doesNotMatch(p.news(), /Programs/, 'nobody knows what the list is now')
      p.says.get = () => settings({ project: { programs: [five, jq] } })
      await p.click(p.button('save'))
      assert.match(p.news(), /Programs: Blender.*command: blender-5/)
      if (what === 'typed') await p.take()
      await p.click(p.button('save'))
      assert.deepEqual(p.sent().at(-1).project, { jobs: 4, programs: wanted }, what)
    }
  }
})

test('a list that the owner has emptied stays empty while it cannot be read', async () => {
  // The server says an empty list then, which looks like the owner's own.
  const jq = { name: 'jq', note: 'reads' }
  const p = await opened({ get: () => settings({ project: { programs: [jq] } }), post: () => reply(409, { error: 'changed' }) })
  await p.click(p.button('tab.project'))
  await p.click(p.button('jobs4'))
  await p.click(p.button('programs.0'))
  await p.click(p.find(p.main, { text: 'Remove' }))
  p.says.get = () => { const s = settings({ project: { programs: [] } }); s.project.locked = ['programs']; return s }
  await p.click(p.button('save'))
  p.says.get = () => settings({ project: { programs: [jq] } })
  await p.click(p.button('save'))
  await p.click(p.button('save'))
  assert.deepEqual(p.sent().at(-1).project, { jobs: 4, programs: [] })
})

test('what somebody else has set to the same meanwhile is no change any more', async () => {
  const p = await opened({ post: () => reply(409, { error: 'changed' }) })
  await p.drag(24)
  await p.click(p.button('slots-1'))
  await p.click(p.button('project./home/x/trial'))
  await p.click(p.button('project./home/x/paper boat'))
  await p.click(p.button('project./home/x/notes'))
  p.says.get = () => {
    const s = settings({ machine: { memory_gb: 24 }, seen: { machine: 'm2', project: 'p1' } })
    const [, boat, trial] = s.machine.projects
    Object.assign(trial, { protected: true })
    Object.assign(boat, { protected: false })
    return s
  }
  await p.click(p.button('save'))
  assert.deepEqual(p.deltas(), ['Places: 20 → 19', 'notes: protected → without protection'])
  await p.click(p.button('reserve_gb1'))
  await p.click(p.button('save'))
  assert.deepEqual(p.sent()[1], { seen: { machine: 'm2', project: 'p1' }, machine: { slots: 19, reserve_gb: 3 }, project: {}, protect: [], unprotect: ['/home/x/notes'] })
})
