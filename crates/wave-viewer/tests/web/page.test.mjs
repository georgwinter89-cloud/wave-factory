// The whole page: its start, the two modes, the slider, the notes and the panels.
import assert from 'node:assert/strict'
import test from 'node:test'
import { open, settle } from './browser.mjs'
import { computer, demoProject, fixture, project, read, scripts, wave } from './common.mjs'

const demo = fixture('demo.json')
const events = (n, to = 5000) => Array.from({ length: n }, (_, i) => ({
  t: 1000 + ((to - 1000) * i) / n, who: 'a1', target: 'm:tests', kind: 'test', dir: 'out', call: 'c' + i, size: 10,
  detail: 'cargo test', say: { key: 'act.tests', args: {} },
}))
const say = (key, args = {}) => ({ key, args })

// A server with two waves, `wf_1` and `wf_2`, the newer first.
function server({ info = {}, replay } = {}) {
  const of = (id) => {
    const { run, agents } = wave({ size: 'small', lanes: 1 })
    return { run: { ...run, id, wave: id }, agents, events: events(40), from: 1000, to: 9000, skipped: 0, notes: [] }
  }
  return (url) => {
    if (url === '/api/info') return { ...project(), ...info }
    if (url === '/api/runs') return [of('wf_2').run, of('wf_1').run]
    if (url.startsWith('/api/replay')) {
      const id = url.match(/run=([^&]+)/)[1]
      return replay ? replay(id, of(id)) : of(id)
    }
    return url.startsWith('/api/agent') ? [] : undefined
  }
}
// With one program more, so that there is a panel for one even when the demo runs none.
const demoInfo = demoProject()
demoInfo.programs.push({ name: 'Blender', note: 'draws pictures' })
const demoServer = (url) => {
  if (url.startsWith('/api/replay')) return demo
  // Asked for when a finished agent's panel is opened.
  if (url.startsWith('/api/report')) return { kind: 'map', earlier: false, data: { map: 'The lists begin in lists.rs.' }, findings_for: null }
  return { '/api/info': { ...project(), ...demoInfo, demo: true }, '/api/runs': [demo.run] }[url]
}
const notes = (p) => p.$('notes').children.map((n) => n.textContent)
const applied = (p) => p.get('A.replay.next')

test('index.html loads every script there is', async () => {
  const p = await open(demoServer)
  assert.deepEqual([...p.scripts].filter((s) => !s.includes('/')).sort(), [...scripts].sort())
  assert.deepEqual(p.scripts.filter((s) => s.includes('/')), ['lang/en.js', 'lang/en-notes.js', 'lang/en-messages.js', 'lang/de.js', 'lang/de-notes.js', 'lang/de-messages.js'])
})

test('no two scripts have a function of the same name: the later one would take the place of the other', () => {
  const names = scripts.flatMap((s) => [...read(s).matchAll(/^(?:async )?(?:function|const|let|class) (\w+)/gm)].map((m) => m[1]))
  assert.deepEqual(names.filter((n, i) => names.indexOf(n) !== i), [])
})

test('the demo plays by itself, and begins again after its end', async () => {
  const p = await open(demoServer)
  assert.equal(p.get('A.replay.playing'), true)
  p.frames(100)
  const early = applied(p)
  assert.ok(early > 0)
  p.get('seek(A.replay.data.to)')
  assert.equal(applied(p), demo.events.length)
  p.frames(20, 100)
  assert.equal(applied(p), demo.events.length, 'it stays at the end for a moment')
  p.frames(40, 100)
  assert.ok(p.get('A.replay.playing') && applied(p) < demo.events.length)
})

test('a replay stops at its end, and plays from the start when asked again', async () => {
  const p = await open(server(), { hash: '#replay=wf_1' })
  assert.equal(p.get('A.board.run.id'), 'wf_1')
  p.frames(100)
  assert.deepEqual([p.get('A.replay.playing'), applied(p)], [false, 40])
  p.$('rp-play').onclick()
  assert.deepEqual([p.get('A.replay.playing'), p.get('A.replay.t')], [true, 1000])
})

test('the slider goes both ways and shows what was known then', async () => {
  const p = await open(server(), { hash: '#replay=wf_1&at=2' })
  // Two seconds into a wave that began at 1000.
  assert.deepEqual([p.get('A.replay.t'), applied(p), p.get('A.replay.playing')], [3000, 21, false])
  assert.equal(p.address(), '#replay=wf_1&at=2')
  p.get('seek(4000)')
  assert.equal(applied(p), 31)
  p.get('seek(2000)')
  assert.deepEqual([applied(p), p.get('A.board.machines.tests.uses')], [11, 11], 'nothing of later is left')
  p.$('rp-slider').oninput({ target: { value: 1000 } })
  assert.deepEqual([p.get('A.replay.t'), applied(p)], [9000, 40])
  p.get('seek(-5)')
  assert.equal(p.get('A.replay.t'), 1000)
})

test('a slow answer does not replace the wave chosen after it', async () => {
  const open_ = {}
  const replay = (id, data) => new Promise((done) => { open_[id] = () => done(data) })
  const p = await open(server({ replay }), { hash: '#replay=wf_1' })
  p.$('run-pick').value = 'wf_2'
  p.$('run-pick').onchange()
  await settle()
  open_.wf_2()
  await settle()
  assert.equal(p.get('A.board.run.id'), 'wf_2')
  open_.wf_1()
  await settle()
  assert.deepEqual([p.get('A.board.run.id'), p.address()], ['wf_2', '#replay=wf_2'])
})

test('an address with a run nobody knows says so and shows the live board', async () => {
  const p = await open(server(), { hash: '#replay=wf_77&at=3' })
  assert.equal(p.get('A.mode'), 'live')
  assert.match(notes(p).join(), /wf_77/)
  await p.goTo('#replay=wf_2')
  assert.deepEqual([p.get('A.mode'), notes(p)], ['replay', []])
  await p.goTo('#replay=<b>x</b>')
  assert.match(notes(p).join(), /<b>x<\/b>/, 'as text')
})

test('the language is the command line’s, else the stored, else the browser’s, else English', async () => {
  const lang = async (info, options) => (await open(server({ info: { lang: info } }), options)).get('WV.lang')
  assert.equal(await lang('de', { stored: 'en' }), 'de')
  assert.equal(await lang('', { stored: 'de', languages: ['en-GB'] }), 'de')
  assert.equal(await lang('', { languages: ['fr-FR', 'de-AT', 'en-GB'] }), 'de')
  assert.equal(await lang('', { languages: ['fr-FR'], stored: 'fr' }), 'en')
  const p = await open(server())
  p.$('lang-de').onclick()
  assert.deepEqual([p.get('WV.lang'), p.store.get('wave-viewer.lang')], ['de', 'de'])
  assert.equal(p.$('mode-replay').textContent, p.get("WV.words.de['top.replay']"))
})

test('live, the board follows every message of the server', async () => {
  const p = await open(server())
  const s = p.streams[0]
  assert.equal(s.url, '/api/live')
  const { run, agents } = wave({ size: 'small', lanes: 1, live: true })
  const locks = (state) => [{ id: 'gate', state, who: state === 'held' ? 'gate a' : '' }]
  s.onopen()
  s.say('snapshot', { run: null, agents: [], events: [], locks: [], skipped: 0, notes: [] })
  assert.ok(!p.$('empty').classList.contains('hidden'))
  s.say('snapshot', { run, agents, events: events(30), locks: locks('unknown'), skipped: 2, notes: [say('note.no_git', { error: 'x' })] })
  p.frames(10)
  assert.ok(p.$('empty').classList.contains('hidden'))
  assert.equal(p.get('A.board.machines.tests.uses'), 30)
  assert.equal(p.get('A.board.locks()[0].state'), 'unknown')
  assert.equal(notes(p).length, 2)

  s.say('events', events(3).map((e) => ({ ...e, call: 'new' + e.call, t: Date.now() })))
  assert.equal(p.get('A.board.machines.tests.uses'), 33)
  s.say('locks', locks('held'))
  assert.equal(p.get('A.board.locks()[0].who'), 'gate a')
  s.say('notes', [])
  s.say('skipped', 3)
  assert.equal(notes(p).length, 1)

  s.say('agents', agents.map((a) => ({ ...a, state: 'lost' })))
  assert.equal(p.get('A.board.count(true).lost'), agents.length)
  s.say('agents', [...agents, { ...agents[1], id: 'a99', retry: true }])
  assert.equal(p.get('A.board.agents.size'), agents.length + 1)
  assert.equal(p.get('A.board.machines.tests.uses'), 33, 'a new board knows what came before')
  s.say('run', { ...run, tokens: 7e6 })
  p.frames(10)
  assert.equal(p.$('st-tokens').textContent, '7 M')

  s.say('reload', null)
  p.later()
  assert.deepEqual([p.streams.length, s.closed], [2, true])
  p.$('run-pick').value = 'wf_2'
  p.$('run-pick').onchange()
  await settle()
  assert.ok(p.streams[1].closed)
  p.streams[1].say('events', events(5))
  assert.equal(p.get('A.board.run.id'), 'wf_2', 'a late message does not reach a replay')
})

test('a server that starts again under an open page fills the board anew', async () => {
  const p = await open(server())
  const { run, agents } = wave({ size: 'small', lanes: 1, live: true })
  const snapshot = { run, agents, events: events(30), locks: [], skipped: 0, notes: [say('note.live_broke')] }
  const s = p.streams[0]
  s.onopen()
  s.say('snapshot', snapshot)
  s.onerror()
  assert.equal(p.get('A.connected'), false)
  p.later()
  assert.equal(p.streams.length, 1, 'a stream that the browser still holds is left to it')
  // Mostly the browser opens the same stream again, and the server begins it with everything.
  s.onopen()
  s.say('snapshot', { ...snapshot, notes: [] })
  assert.deepEqual([p.get('A.connected'), p.streams.length, notes(p)], [true, 1, []])
  assert.equal(p.get('A.board.machines.tests.uses'), 30, 'nothing is counted twice')
  // A browser that has given up is asked to try once more, for as long as it takes.
  for (let n = 1; n < 4; n++) {
    const last = p.streams.at(-1)
    last.readyState = 2
    last.onerror()
    p.later()
    assert.equal(p.streams.length, n + 1)
  }
  p.streams.at(-1).say('snapshot', snapshot)
  assert.equal(p.get('A.board.machines.tests.uses'), 30)
  // An answer that comes late to a stream already replaced opens nothing.
  p.streams[0].onerror()
  p.later()
  assert.equal(p.streams.length, 4)
})

test('a long wave is counted in full, whenever the page is opened', async () => {
  const p = await open(server())
  const { run, agents } = wave({ size: 'small', lanes: 1, live: true })
  p.streams[0].say('snapshot', { run, agents, events: events(8990), locks: [], skipped: 0, notes: [] })
  p.streams[0].say('events', events(20).map((e) => ({ ...e, call: 'new' + e.call })))
  p.streams[0].say('agents', agents.slice(1))
  assert.equal(p.get('A.board.machines.tests.uses'), 9010)
})

test('every panel of the demo is in words, in both languages', async () => {
  const p = await open(demoServer)
  p.get('setPlaying(false)')
  p.streams[0].say('snapshot', { machine: computer() })
  const shown = new Set()
  for (const lang of ['en', 'de']) {
    p.$('lang-' + lang).onclick()
    for (const part of [0, 0.3, 0.6, 1]) {
      p.get(`seek(A.replay.data.from + ${part} * (A.replay.data.to - A.replay.data.from))`)
      p.frames(2)
      const wanted = [
        { type: 'board' },
        ...p.get('[...A.board.L.parts.values()].map((x) => [x.type, x.id])').filter(([type]) => type !== 'slot')
          .map(([type, id]) => ({ type: type === 'rack' ? 'rack' : 'part', id })),
        ...demo.agents.map((a) => ({ type: 'agent', id: a.id })),
      ]
      for (const f of wanted) {
        p.get(`setFocus(${JSON.stringify(f)})`)
        const panel = p.$('panel')
        shown.add(panel.wbName)
        assert.ok(panel.textContent.length > 3, `${f.id} says nothing`)
        for (const text of words(panel)) {
          assert.doesNotMatch(text, /undefined|NaN|\[object|\{\w+\}|^[a-z]+\.[a-z_]+$/, `${lang} ${f.id}: ${text}`)
        }
      }
    }
  }
  assert.deepEqual([...shown].sort(), Object.keys(p.get('PANELS')).sort())
})

const words = (n) => (n.nodeType === 3 ? [n.textContent] : n.childNodes.flatMap(words))

test('a step that leaves no trace says that it cannot be seen', async () => {
  const p = await open(demoServer)
  const said = (id) => { p.get(`setFocus({ type: 'part', id: '${id}' })`); return p.$('panel').textContent }
  const unseen = p.get("WV.t('panel.unseen')")
  for (const id of ['x:try', 'x:mistake', 'x:rule']) assert.ok(said(id).includes(unseen), id)
  assert.ok(!said('r:dry').includes(unseen))
})
