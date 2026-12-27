// The large view itself: opening, closing, the address, the keys; and that every view stands in both languages.
import assert from 'node:assert/strict'
import test from 'node:test'
import { change, files, notes } from './answers.mjs'
import { settle } from './browser.mjs'
import { serve } from './served.mjs'

test('Escape closes the large view first, then goes back one step at a time', async () => {
  const p = await serve()
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  await p.show({ view: 'tests' })
  p.press('Escape')
  assert.deepEqual([p.isOpen(), p.get('A.focus.type')], [false, 'agent'])
  p.press('Escape')
  assert.equal(p.get('A.focus.type'), 'rack')
  p.press('Escape')
  assert.equal(p.get('A.focus.type'), 'board')
})

test('a click beside it and its button close it, and the board runs on behind', async () => {
  const p = await serve()
  await p.show({ view: 'changes', file: '', by: '' })
  p.get('seek(1000);setPlaying(true)')
  const t = p.get('A.replay.t')
  p.frames(5)
  assert.ok(p.get('A.replay.t') > t && p.isOpen())
  await p.click(p.$('large-veil'))
  assert.equal(p.isOpen(), false)
  await p.show({ view: 'changes', file: '', by: '' })
  await p.click(p.$('large-close'))
  assert.equal(p.isOpen(), false)
  assert.equal(p.$('large-body').children.length, 0)
})

test('keys and the space bar do not reach the board while it is open', async () => {
  const p = await serve()
  const playing = () => p.get('A.replay.playing')
  await p.show({ view: 'tests' })
  assert.equal(p.press(' ', { tagName: 'INPUT' }), false, 'a space can be typed')
  p.press(' ')
  assert.equal(playing(), false)
  p.press('Escape')
  p.get('seek(1000)')
  assert.equal(p.press(' '), true)
  assert.equal(playing(), true)
})

test('the keyboard goes into the view and back to where it was', async () => {
  const p = await serve()
  p.$('mode-settings').focus()
  await p.click(p.$('mode-settings'))
  assert.equal(p.get('document.activeElement'), p.$('large-sheet'))
  p.press('Escape')
  assert.equal(p.get('document.activeElement'), p.$('mode-settings'))
})

test('the address leads back to the same place, whatever is in the file’s name', async () => {
  const p = await serve()
  await p.show({ view: 'changes', file: 'crates/core/src/a b&c.rs', by: 'a0' })
  const address = p.address()
  assert.match(address, /^#replay=wf_1&open=changes&file=[^ ]+&by=a0$/)
  const again = await serve({ hash: address })
  const o = again.get('A.open')
  assert.deepEqual([o.view, o.file, o.by], ['changes', 'crates/core/src/a b&c.rs', 'a0'])
  assert.equal(again.address(), address)
  again.press('Escape')
  assert.equal(again.address(), '#replay=wf_1')
  // Live, and an address that wants what is not there.
  const live = await serve({ live: true, open_: '#open=tests' })
  assert.deepEqual([live.isOpen(), live.address()], [true, '#open=tests'])
  for (const bad of ['nothing', 'toString', '__proto__', '']) assert.equal((await serve({ open_: '&open=' + bad })).isOpen(), false, bad)
})

test('another wave closes what was open of this one', async () => {
  const p = await serve()
  await p.show({ view: 'tests' })
  p.get("setMode('live')")
  await settle()
  assert.equal(p.isOpen(), false)
})

test('nothing is asked for before a view is opened, and once while it stays open', async () => {
  const p = await serve()
  p.frames(50)
  await settle()
  const views = ['/api/changes', '/api/tests', '/api/document', '/api/settings', '/api/report', '/api/messages']
  assert.deepEqual(views.map(p.count), [0, 0, 0, 0, 0, 0])
  await p.show({ view: 'tests' })
  p.frames(50)
  await settle()
  assert.deepEqual(views.map(p.count), [0, 1, 0, 0, 0, 0])
})

test('live, an open view asks again when an agent’s state changes, and when asked to', async () => {
  const p = await serve({ live: true })
  await p.show({ view: 'tests' })
  p.streams[0].say('agents', p.agents.map((a) => ({ ...a, tools: 9 })))
  p.frames(20)
  await settle()
  assert.equal(p.count('/api/tests'), 1)
  p.streams[0].say('agents', p.agents.map((a) => ({ ...a, state: 'lost' })))
  p.frames(20)
  await settle()
  assert.equal(p.count('/api/tests'), 2)
  await p.click(p.find(p.$('large-info'), { text: 'Refresh' }))
  assert.equal(p.count('/api/tests'), 3)
})

test('without a wave the views say so, and the settings work', async () => {
  const p = await serve({ live: true, say: { '/api/runs': () => [] } })
  p.streams[0].say('snapshot', { run: null, agents: [], events: [], locks: [], skipped: 0, notes: [], machine: null })
  // Of the documents only the plan is one of a wave.
  for (const view of ['changes', 'tests', 'doc', 'messages']) {
    await p.show({ view, file: '', by: '', key: 'wave' })
    assert.match(p.text(), /There is no wave here yet/, view)
  }
  await p.show({ view: 'settings' })
  assert.match(p.text(), /Memory for all builds together/)
})

test('every view is in words, in both languages', async () => {
  for (const lang of ['en', 'de']) {
    const p = await serve({ lang, say: { '/api/notes': () => notes({ wrong: ['factory/OPEN.md:3: no group'], changes: [{ file: 'f', kind: 'lane', text: 'OU', from: { in: true }, to: { in: false }, undo: null }] }) } })
    const keys = Object.keys(p.get('WV.words.en'))
    const views = [
      ...p.agents.map((a) => ({ view: 'report', agent: a.id })), { view: 'changes', file: '', by: '' }, { view: 'changes', file: '', by: 'a0' }, { view: 'tests' },
      ...['agents', 'spec', 'wave', 'open', 'try', 'rules'].map((key) => ({ view: 'doc', key })), { view: 'messages' }, { view: 'messages', tab: 'files' }, { view: 'settings' },
    ]
    for (const o of views) {
      await p.show(o)
      const text = p.$('large-title').textContent + p.text('large-info') + p.text()
      assert.ok(text.length > 40, JSON.stringify(o))
      assert.deepEqual(keys.filter((k) => k.includes('.') && new RegExp(`(^|[^\\w./])${k.replaceAll('.', '\\.')}($|[^\\w.])`).test(text)), [], lang + JSON.stringify(o))
      assert.ok(!/undefined|NaN|\[object|\{[a-z]+\}/.test(text), lang + JSON.stringify(o) + text)
    }
    p.get("updateSettings({ tab: 'project' })")
    assert.match(p.text(), lang === 'de' ? /Dein Ja bleibt Pflicht\./ : /Your yes stays required\./)
  }
})

test('what cannot be drawn says so, once, and the page goes on', async () => {
  const p = await serve({ say: { '/api/changes': (q) => (q.get('file') ? { changes: [change({ patch: 7 })], cut: false } : files) } })
  const errors = []
  p.onError = (e) => errors.push(e)
  await p.show({ view: 'changes', file: '', by: '' })
  p.frames(50)
  assert.match(p.text(), /This cannot be shown/)
  assert.equal(errors.length, 1)
  await p.show({ view: 'tests' })
  assert.match(p.text(), /case_0001/)
})
