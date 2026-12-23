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
  p.says.post = (body) => ({ ...settings({ machine: body.machine, project: body.project }), done: [] })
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
  p.says.post = (body) => ({ ...settings({ machine: { slots: 8, ...body.machine }, project: body.project }), done: [] })
  await p.click(p.button('save'))
  assert.deepEqual(p.sent()[1].seen, { machine: 'm2', project: 'p2' })
  assert.match(p.news(), /^Saved/)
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

test('what cannot be written can be read, with the reason', async () => {
  const why = async (why_not) => {
    const p = await opened({ get: () => settings({ writable: false, why_not }) })
    assert.ok(!p.canSave() && off(p.button('slots1')) && off(p.button('folder')) && off(p.slider) && off(p.button('project./home/x/notes')))
    assert.match(p.main.textContent, /paper boat/)
    return p.foot.textContent
  }
  assert.match(await why('agent'), /an agent started this Wellenblick/)
  assert.match(await why('set.why.file'), /files cannot be written/)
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

test('settings that cannot be read say so and can be asked for again', async () => {
  const p = await opened({ get: () => reply(500) })
  assert.match(p.main.textContent, /error 500/)
  p.says.get = () => settings()
  await p.click(p.find(p.main, { text: 'Try again' }))
  assert.match(p.main.textContent, /Protected projects/)
})

test('a missing value and a zero mean the default, and the reserve may be nothing', async () => {
  const p = await opened({ get: () => settings({ machine: { memory_gb: null, slots: 0, reserve_gb: 0 } }) })
  assert.match(p.main.textContent, /Memory for all builds together.*32of 46 GB/)
  assert.equal(p.find(p.main, { cls: 'step' }).textContent, '−20+')
  assert.match(p.main.textContent, /−0 GB\+/)
})
