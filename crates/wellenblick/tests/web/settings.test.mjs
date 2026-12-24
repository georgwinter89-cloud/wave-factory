// The settings page: the warnings, the changes, saving and what can go wrong with it.
import assert from 'node:assert/strict'
import test from 'node:test'
import { settings } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { computer } from './common.mjs'
import { serve } from './served.mjs'

// The page with the settings open; `get` and `post` are what the server says.
async function opened({ get = () => settings(), post = () => reply(500), machine = computer(), lang = 'en' } = {}) {
  const says = { get, post }
  const p = await serve({ live: true, lang, say: { '/api/settings': (q, options) => (options ? says.post(JSON.parse(options.body), options) : says.get()) } })
  p.streams[0].say('machine', machine)
  await p.show({ view: 'settings' })
  const [nav, main, foot] = p.$('large-body').children
  const button = (at) => p.find(p.$('large-body'), { at })
  return Object.assign(p, {
    says, nav, main, foot, button,
    slider: [...p.all(main, {})].find((e) => e.tagName === 'INPUT' && e.attrs.type === 'range'),
    message: () => p.find(main, { cls: 'card' }).textContent,
    deltas: () => [...p.all(foot, { cls: 'delta' })].map((d) => d.textContent),
    news: () => (p.find(foot, { cls: 'card' }) || { textContent: '' }).textContent,
    canSave: () => !('disabled' in button('save').attrs),
    sent: () => p.asked.filter((a) => a.body).map((a) => a.body),
    drag: async (gb) => { const s = [...p.all(main, {})].find((e) => e.attrs.type === 'range'); s.value = String(gb); s.heard.input({ target: s }); await settle() },
  })
}
// The answer to a save that did all of it.
const done = (body, over) => ({
  ...settings(over), said: [], uncommitted: Object.keys(body.project).length > 0,
  done: [...Object.keys(body.machine), ...Object.keys(body.project), ...body.protect, ...body.unprotect],
})
const off = (e) => 'disabled' in e.attrs || e.disabled === true

test('the memory limit: what it means, and both warnings', async () => {
  const p = await opened()
  // 46 GB in all, 20 of them free, 17 used by builds: 9 are used by everything else.
  assert.match(p.message(), /^14 GB always stay .* they use 9 GB/)
  assert.deepEqual([...p.all(p.main, { cls: 'seg' })].map((s) => s.textContent), ['notes11 GB', 'paper boat6 GB', 'still allowed15 GB', 'stays free5 GB', 'Claude, desktop9 GB'])
  await p.drag(10)
  assert.match(p.message(), /The builds use 17 GB at the moment\. With 10 GB a running build will probably be ended/)
  assert.ok(p.find(p.main, { cls: 'warn' }))
  await p.drag(42)
  assert.match(p.message(), /Only 4 GB are left .* they use 9 GB at the moment/)
  await p.drag(34)
  assert.ok(!p.message().startsWith('Only'))
  await p.drag(35)
  assert.match(p.message(), /^Only 11 GB/)
  await p.drag(0)
  assert.deepEqual(p.deltas(), ['Memory: 32 GB → 1 GB'], 'a limit of nothing is none')
  assert.deepEqual([p.slider.attrs['aria-valuetext'], p.slider.attrs['aria-label'], p.slider.max], ['1 GB', 'Memory', 46])
})

test('without a reading of the computer the limit still has its warning', async () => {
  const p = await opened({ machine: null })
  assert.match(p.message(), /^14 GB always stay .* desktop\.$/)
  await p.drag(40)
  assert.match(p.message(), /^Only 6 GB are left for Claude, the browser and the desktop\. Then/)
  const none = await opened({ machine: null, get: () => { const s = settings(); s.machine.total = null; return s } })
  assert.equal(none.find(none.main, { cls: 'top' }).textContent.includes('NaN'), false)
})

test('nothing is written before Save, and every change stands in the foot', async () => {
  const p = await opened()
  assert.equal(p.canSave(), false)
  assert.match(p.foot.textContent, /Limit and places hold at once/)
  await p.drag(24)
  await p.click(p.button('slots-1'))
  await p.click(p.button('reserve_gb1'))
  await p.click(p.button('project./home/x/trial'))
  await p.click(p.button('project./home/x/paper boat'))
  await p.type(p.button('folder'), ' ~/projects/new ')
  await p.click(p.button('folder.add'))
  await p.click(p.button('tab.project'))
  assert.equal(p.deltas().length, 6)
  await p.click(p.button('sizefull'))
  await p.click(p.button('jobs4'))
  await p.click(p.button('scout_modelhaiku'))
  await p.click(p.button('min_free_gb1'))
  assert.deepEqual(p.deltas(), [
    'Memory: 32 GB → 24 GB', 'Places: 20 → 19', 'Reserve: 2 GB → 3 GB', 'Suggested size: lean → full', 'Model of the scouts: as the session → Haiku',
    'Cores for each agent: automatic → 4', 'Free space on the disk: 10 GB → 15 GB', 'trial: without protection → protected',
    'new: without protection → protected', 'paper boat: protected → without protection',
  ])
  assert.deepEqual(p.sent(), [])
  p.says.post = (body) => done(body, { machine: body.machine, project: body.project })
  await p.click(p.button('save'))
  assert.deepEqual(p.sent(), [{
    seen: { machine: 'm1', project: 'p1' }, machine: { memory_gb: 24, slots: 19, reserve_gb: 3 }, project: { size: 'full', jobs: 4, scout_model: 'haiku', min_free_gb: 15 },
    protect: ['/home/x/trial', '~/projects/new'], unprotect: ['/home/x/paper boat'],
  }])
  assert.match(p.news(), /^Saved\..*from the next wave on.*next start/)
  assert.deepEqual([p.deltas(), p.canSave()], [[], false])
})

test('a change taken back is none, and Reset takes back all', async () => {
  const p = await opened()
  await p.click(p.button('slots1'))
  await p.click(p.button('slots-1'))
  assert.deepEqual([p.deltas(), p.canSave()], [[], false])
  await p.click(p.button('project./home/x/notes'))
  await p.drag(20)
  assert.equal(p.deltas().length, 2)
  await p.click(p.button('reset'))
  assert.deepEqual([p.deltas(), p.slider.value], [[], 32])
})

test('commands and devices are changed, added and removed as whole lists', async () => {
  const p = await opened()
  await p.click(p.button('tab.project'))
  await p.click(p.button('precheck.1'))
  await p.type(p.button('edit.text'), 'cargo clippy --all-targets')
  await p.click(p.find(p.main, { text: 'Take over' }))
  await p.click(p.button('precheck.0'))
  await p.click(p.find(p.find(p.main, { cls: 'edit' }), { text: 'Remove' }))
  await p.click(p.button('devices.add'))
  await p.click(p.find(p.main, { text: 'Take over' }))
  assert.ok(p.find(p.main, { cls: 'edit' }), 'without a name there is nothing to take')
  await p.type(p.button('edit.name'), 'pi')
  await p.type(p.button('edit.text'), 'on the shelf')
  await p.click(p.find(p.main, { text: 'Take over' }))
  assert.deepEqual(p.deltas(), [
    'Quick checks: format: cargo fmt --check → –', 'Quick checks: clippy: cargo clippy → clippy: cargo clippy --all-targets', 'Test devices: – → pi: on the shelf',
  ])
  await p.click(p.button('save'))
  assert.deepEqual(p.sent()[0].project, { precheck: [{ name: 'clippy', run: 'cargo clippy --all-targets' }], devices: [{ name: 'pi', note: 'on the shelf' }] })
})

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

test('a value the server refuses is named, and nothing is lost', async () => {
  const p = await opened({ post: () => reply(422, { errors: [{ key: 'memory_gb', text: 'at most 46' }, { key: 'precheck[0].run', text: '<b>empty</b>' }, { key: '/home/x/trial', text: 'no git folder' }] }) })
  await p.drag(45)
  await p.click(p.button('save'))
  assert.equal(p.news(), 'Nothing was saved:Memory: at most 46Quick checks: <b>empty</b>trial: no git folder')
  assert.deepEqual([p.deltas(), p.canSave()], [['Memory: 32 GB → 45 GB'], true])
  await p.drag(40)
  assert.equal(p.news(), '', 'the message goes with the next change')
  p.says.post = () => { throw new Error('gone') }
  await p.click(p.button('save'))
  assert.match(p.news(), /not certain.*does not answer/)
  assert.equal(p.canSave(), true)
})

test('while it is being saved, nothing can be changed or saved twice', async () => {
  let done
  const p = await opened({ post: () => new Promise((d) => { done = d }) })
  await p.drag(24)
  await p.click(p.button('save'))
  assert.ok(p.foot.textContent.includes('Saving') && !p.canSave() && off(p.button('slots1')) && off(p.slider))
  await p.click(p.button('save'))
  p.get('saveSettings()')
  assert.equal(p.sent().length, 1)
  done({ ...settings({ machine: { memory_gb: 24 } }), done: [] })
  await settle()
  await settle()
  assert.match(p.news(), /^Saved/)
  assert.ok(!off(p.button('slots1')))
})

test('while it is being saved, no other control loses or hides a change', async () => {
  let done
  const p = await opened({ post: () => new Promise((d) => { done = d }) })
  await p.drag(24)
  await p.click(p.button('tab.project'))
  await p.click(p.button('precheck.1'))
  await p.type(p.button('edit.text'), 'mine')
  await p.click(p.button('save'))
  const edit = p.find(p.main, { cls: 'edit' })
  for (const word of ['Take over', 'Cancel', 'Remove']) assert.ok(off(p.find(edit, { text: word })), word)
  assert.ok(off(p.button('reset')) && off(p.button('edit.name')) && off(p.button('edit.text')) && off(p.button('gate_a.0')) && off(p.button('sizefull')))
  // Not even past the controls.
  p.get("takeEntry(false);takeEntry(true);resetSettings();change('machine', 'slots', 3);protect('/x', true);editEntry('gate_a', null);S.folder = '/y';addFolder()")
  assert.deepEqual(p.deltas(), ['Memory: 32 GB → 24 GB'])
  assert.equal(p.get('S.folder'), '/y')
  done({ ...settings({ machine: { memory_gb: 24 } }), done: [] })
  await settle()
  await settle()
  assert.match(p.news(), /^Saved/)
  assert.equal(p.button('edit.text').value, 'mine')
  await p.click(p.find(p.main, { text: 'Take over' }))
  assert.deepEqual(p.deltas(), ['Quick checks: clippy: cargo clippy → clippy: mine'])
})

test('what cannot be written can be read, with the reason', async () => {
  const why = async (why_not) => {
    const p = await opened({ get: () => settings({ writable: false, why_not }) })
    assert.ok(!p.canSave() && off(p.button('slots1')) && off(p.button('folder')) && off(p.slider) && off(p.button('project./home/x/notes')))
    assert.match(p.main.textContent, /paper boat/)
    return p.foot.textContent
  }
  assert.match(await why('agent'), /an agent started this Wellenblick/)
  assert.match(await why('settings.file'), /cannot be read or written/)
  assert.match(await why('settings.broken'), /are broken/)
  assert.match(await why('something new'), /Nothing can be changed here at the moment/)
  const p = await opened({ get: () => { const s = settings(); s.project.locked = ['gate_a[0]', 'size']; return s } })
  await p.click(p.button('tab.project'))
  assert.deepEqual(['gate_a.0', 'gate_a.add', 'sizefull', 'gate_b.add', 'jobs4'].map((k) => off(p.button(k))), [true, true, true, false, false])
  assert.match(p.main.textContent, /only be changed in wave-factory\.toml itself: gate_a\[0\], size\./)
})

test('what was typed is still there after the view was closed', async () => {
  const p = await opened()
  await p.drag(24)
  p.press('Escape')
  await p.show({ view: 'settings' })
  assert.deepEqual([...p.all(p.$('large-body'), { cls: 'delta' })].map((d) => d.textContent), ['Memory: 32 GB → 24 GB'])
})

test('the answer to a save counts, also when the view was closed and opened again meanwhile', async () => {
  // Saves 24 GB, closes the view, opens it again, and only then lets the save be answered.
  const saved = async (answer) => {
    let done
    const p = await opened({ post: () => new Promise((d) => { done = d }) })
    await p.drag(24)
    await p.click(p.button('save'))
    const reads = p.count('/api/settings')
    p.press('Escape')
    await p.show({ view: 'settings' })
    assert.equal(p.count('/api/settings'), reads, 'nothing is read while it is being saved')
    done(answer)
    await settle()
    await settle()
    const [, , foot] = p.$('large-body').children
    return [p.find(foot, { cls: 'card' }).textContent, [...p.all(foot, { cls: 'delta' })].map((d) => d.textContent), p.get('S.data.seen.machine')]
  }
  assert.deepEqual(await saved(reply(422, { errors: [{ key: 'memory_gb', text: 'at most 20' }] })), ['Nothing was saved:Memory: at most 20', ['Memory: 32 GB → 24 GB'], 'm1'])
  const now = settings({ machine: { memory_gb: 24 }, seen: { machine: 'm2', project: 'p1' } })
  assert.deepEqual(await saved({ ...now, done: ['memory_gb'] }), ['Saved.', [], 'm2'])
})

test('a reading from before a save does not bring the old state back', async () => {
  const p = await opened()
  await p.drag(24)
  let late
  p.says.get = () => new Promise((d) => { late = d })
  p.press('Escape')
  await p.show({ view: 'settings' })
  p.says.post = () => ({ ...settings({ machine: { memory_gb: 24 }, seen: { machine: 'm2', project: 'p1' } }), done: [] })
  await p.click([...p.all(p.$('large-body'), { at: 'save' })][0])
  late(settings())
  await settle()
  await settle()
  assert.deepEqual([p.get("chosen('machine', 'memory_gb')"), p.get('S.data.seen.machine'), p.get('changesToSave().length')], [24, 'm2', 0])
})

test('what is typed into an entry is not lost by looking elsewhere, and the foot says that it is still open', async () => {
  const p = await opened()
  await p.drag(24)
  await p.click(p.button('tab.project'))
  await p.click(p.button('precheck.1'))
  assert.ok(!p.foot.textContent.includes('Not taken over yet'), 'nothing is typed yet')
  await p.type(p.button('edit.text'), 'mine')
  assert.match(p.foot.textContent, /Not taken over yet: .*“Quick checks”.*not saved with the rest/)
  await p.click(p.button('tab.machine'))
  assert.match(p.foot.textContent, /Not taken over yet/)
  // Saving the rest leaves it open and still says so.
  p.says.post = () => ({ ...settings({ machine: { memory_gb: 24 } }), done: [] })
  await p.click(p.button('save'))
  assert.deepEqual(p.sent()[0].project, {})
  assert.match(p.foot.textContent, /Saved\..*Not taken over yet/)
  await p.click(p.button('tab.project'))
  assert.equal(p.button('edit.text').value, 'mine')
  // Another entry takes it over first; one that cannot be taken over stays open.
  await p.click(p.button('precheck.0'))
  assert.deepEqual(p.deltas(), ['Quick checks: clippy: cargo clippy → clippy: mine'])
  assert.equal(p.button('edit.name').value, 'format')
  await p.type(p.button('edit.name'), ' ')
  await p.click(p.button('gate_a.0'))
  assert.deepEqual([p.button('edit.name').value, p.button('edit.text').value], [' ', 'cargo fmt --check'])
  await p.click(p.find(p.main, { text: 'Cancel' }))
  assert.ok(!p.foot.textContent.includes('Not taken over yet'))
})

test('a build that starts or ends does not touch the field somebody types in', async () => {
  const p = await opened()
  const field = p.button('folder'), lights = () => [...p.all(p.find(p.main, { cls: 'lights' }), {})].map((l) => l.style.cssText || l.className).filter(Boolean)
  await p.type(field, '~/projects/ne')
  const [mine, theirs] = ['notes', 'paper boat'].map((name) => 'background:' + p.get('WB.projectColor')(name))
  assert.deepEqual(lights(), [mine, theirs, 'w'])
  p.streams[0].say('machine', computer({ holding: computer().holding.slice(1), waiting: [] }))
  p.frames(10)
  assert.deepEqual(lights(), [theirs])
  assert.equal(p.button('folder'), field, 'the same element, with its cursor')
})

test('the automatic number of cores is the one the server names, and without one the page names none', async () => {
  const about = async (auto) => {
    const p = await opened({ get: () => { const s = settings(); s.project.auto_jobs = auto; return s } })
    await p.click(p.button('tab.project'))
    return p.main.textContent.match(/Automatic means a quarter of the cores[^.]*\./)[0]
  }
  assert.match(await about(5), /, here 5\.$/)
  assert.match(await about(7), /, here 7\.$/)
  assert.match(await about(undefined), /cores\.$/)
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

test('when the new state cannot be read, that is said and the known one stays', async () => {
  const p = await opened({ post: () => reply(409, { error: 'changed' }) })
  await p.drag(24)
  p.says.get = () => reply(500)
  await p.click(p.button('save'))
  assert.match(p.news(), /error 500/)
  assert.deepEqual(p.deltas(), ['Memory: 32 GB → 24 GB'])
  assert.match(p.main.textContent, /Protected projects/)
})

test('settings that cannot be read say so and can be asked for again', async () => {
  const p = await opened({ get: () => reply(500) })
  assert.match(p.main.textContent, /error 500/)
  p.says.get = () => settings()
  await p.click(p.find(p.main, { text: 'Try again' }))
  assert.match(p.main.textContent, /Protected projects/)
})

test('why nothing was saved is said, and what the owner should hear about what was', async () => {
  const p = await opened({ post: () => reply(403, { errors: [{ key: '', text: 'settings.broken' }] }) })
  await p.drag(24)
  await p.click(p.button('save'))
  assert.match(p.news(), /^Nothing was saved:.*the settings of this computer are broken/)
  p.says.post = () => reply(500, { errors: [{ key: 'memory_gb', text: 'the disk is full' }] })
  await p.click(p.button('save'))
  assert.equal(p.news(), 'Saving failed:Memory: the disk is full')
  assert.deepEqual([p.deltas(), p.canSave()], [['Memory: 32 GB → 24 GB'], true])
  p.says.post = () => ({ ...settings({ machine: { memory_gb: 24 } }), done: ['memory_gb'], said: ['the builds that run keep the old limit'], uncommitted: false })
  await p.click(p.button('save'))
  assert.equal(p.news(), 'Saved.the builds that run keep the old limit')
})

test('what was saved is what the server says, not what was asked for', async () => {
  const p = await opened()
  const save = async (over) => {
    await p.click(p.button('tab.project'))
    await p.click(p.button('jobs4'))
    await p.click(p.button('tab.machine'))
    await p.click(p.button('project./home/x/trial'))
    p.says.post = (body) => ({ ...done(body), ...over })
    await p.click(p.button('save'))
    return p.news()
  }
  assert.match(await save({}), /^Saved\..*from the next wave on.*next start/)
  assert.equal(await save({ done: [], uncommitted: false }), 'Saved.')
})

test('a value above the page’s end can be lowered step by step and raised again', async () => {
  const p = await opened({ get: () => { const s = settings({ machine: { reserve_gb: 40 } }); s.machine.total = 64 * 2 ** 30; return s } })
  assert.ok(off(p.button('reserve_gb1')))
  await p.click(p.button('reserve_gb-1'))
  assert.deepEqual(p.deltas(), ['Reserve: 40 GB → 39 GB'])
  await p.click(p.button('reserve_gb1'))
  assert.deepEqual(p.deltas(), [])
})

test('the keyboard stays on the button that was pressed', async () => {
  const p = await opened()
  const button = p.button('slots1')
  button.focus()
  await p.click(button)
  const now = p.button('slots1')
  assert.ok(now !== button, 'the page was drawn anew')
  assert.equal(p.get('document.activeElement'), now)
})

test('a missing value and a zero mean the default, and the reserve may be nothing', async () => {
  const p = await opened({ get: () => settings({ machine: { memory_gb: null, slots: 0, reserve_gb: 0 } }) })
  assert.match(p.main.textContent, /Memory for all builds together.*32of 46 GB/)
  assert.equal(p.find(p.main, { cls: 'step' }).textContent, '−20+')
  assert.match(p.main.textContent, /−0 GB\+/)
})
