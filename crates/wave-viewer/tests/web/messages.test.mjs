// The messages of a wave: the card on the board, its balls, and the page with its two tabs.
import assert from 'node:assert/strict'
import test from 'node:test'
import { noTalk } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { canvas, demoProject, fixture, load, project, wave } from './common.mjs'
import { serve } from './served.mjs'

const MINUTE = 60_000
const START = 1767600540000

// A message `minutes` into the wave, as the server sends it.
const sent = (n, minutes, kind, from, to, over = {}) => {
  const lane = from === 'desk' ? 'desk' : from.split(' ')[1]
  const at = START + minutes * MINUTE
  const msg = { n, at, kind, from, lane, to, re: null, text: `Text ${n}.`, files: [], ...over }
  return { t: at, who: 'talk', kind: 'msg', dir: 'out', target: 'talk', say: { key: 'act.factory', args: { sub: 'talk' } }, detail: '', size: 40, call: 'talk/' + n, msg }
}

// Everything that the page knows: 2 waits for an answer, 6 answers a question that is not there.
const TALK = [
  sent(1, 1, 'ask', 'build PA', 'CL', { text: 'Is `parse` free?\nI need it.' }),
  sent(2, 2, 'ask', 'build CL', 'desk'),
  sent(3, 3, 'answer', 'build CL', 'PA', { re: 1 }),
  sent(4, 4, 'answer', 'fix CL', 'PA', { re: 1 }),
  sent(5, 5, 'tell', 'build HT', 'all'),
  sent(6, 6, 'answer', 'desk', 'HT', { re: 99 }),
  sent(7, 7, 'ask', 'build HT', 'desk'),
  sent(8, 8, 'allow', 'desk', 'HT', { re: 7, files: ['docs/list.svg', 'build.rs'], text: 'Nobody else has it.' }),
]

const FILES = {
  missing: false,
  lanes: [
    { id: 'PA', owned: [{ path: 'crates/core/', changed: true }], shared: [{ path: 'CHANGELOG.md', changed: false, with: ['HT', 'CL'] }], allowed: [] },
    { id: 'HT', owned: [{ path: 'crates/html/', changed: false }], shared: [], allowed: [{ path: 'docs/list.svg', changed: true, n: 8 }, { path: 'build.rs', changed: false, n: 8 }] },
    { id: 'CL', owned: null, shared: null, allowed: [] },
  ],
  foreign: [{ lane: 'PA', path: 'Makefile' }],
}

// A replay of three lanes, ten minutes long, with these messages.
async function replay({ events = TALK, answer = {}, lang = 'en', open_ = '', lanes = 3 } = {}) {
  const { run, agents } = wave({ size: 'full', lanes })
  Object.assign(run, { start: START, end: START + 10 * MINUTE })
  for (const a of agents) Object.assign(a, { label: `${a.role} ${a.lane}`, start: START, end: START + 9 * MINUTE })
  return serve({ lang, open_, say: {
    '/api/runs': () => [run], '/api/messages': () => (typeof answer === 'function' ? answer() : noTalk({ missing: false, ...answer })),
    '/api/replay': () => ({ run, agents, events, from: START - MINUTE, to: START + 20 * MINUTE, skipped: 0, notes: [] }),
  } })
}

const at = (p, minutes) => { p.get(`seek(${START + minutes * MINUTE})`); p.get('drawLarge()') }
const [side, main] = [0, 1].map((i) => (p) => p.$('large-body').children[i])
const cards = (p) => [...p.all(main(p), { cls: 'msg' })]
const numbers = (p) => cards(p).map((c) => c.dataset.k.replace('message', ''))
const messages = (o = {}) => ({ view: 'messages', tab: '', show: '', with: '', n: '', ...o })

test('a waiting question stands on top, and below it the course with the newest first', async () => {
  const p = await replay()
  await p.show(messages())
  at(p, 8.5)
  assert.deepEqual(numbers(p), ['2', '7', '6', '5', '1'])
  assert.match(main(p).textContent, /^Waiting for an answer.*Course, the newest first/s)
  const [open] = p.all(main(p), { cls: 'open' })
  assert.match(open.textContent, /Builder CL asks Desk.*Text 2\..*waiting for 6 min 30 s/s)
  assert.equal(p.text('large-info'), 'MessagesFiles8 messages1 question waits')
  // Time goes on, and the list is not built again.
  at(p, 9)
  assert.equal([...p.all(main(p), { cls: 'open' })][0], open)
  assert.match(open.textContent, /waiting for 7 min 0 s/)
})

test('each answer stands below its question, with the time that it took', async () => {
  const p = await replay()
  await p.show(messages())
  at(p, 9)
  const [ask] = cards(p).filter((c) => c.dataset.k === 'message1')
  const replies = [...p.all(ask, { cls: 'reply' })].map((r) => r.textContent)
  assert.equal(replies.length, 2)
  assert.match(replies[0], /Builder CL.*after 2 min 0 s.*Text 3\./s)
  assert.match(replies[1], /Fixer CL.*after 3 min 0 s.*Text 4\./s)
  assert.match(ask.textContent, /Builder PA asks Lane CLanswered/)
  // One without its question stands alone.
  const [alone] = cards(p).filter((c) => c.dataset.k === 'message6')
  assert.match(alone.textContent, /Desk answers Lane HT.*It answers question 99, which is not in the record\./s)
  const [leave] = cards(p).filter((c) => c.dataset.k === 'message7')
  assert.match(leave.textContent, /files allowed.*Leave: Lane HT may change docs\/list\.svg, build\.rs\. Nobody else has it\./s)
  assert.ok(leave.classList.contains('free'))
})

test('the choices show what they say, each with its count', async () => {
  const p = await replay()
  await p.show(messages())
  at(p, 9)
  const count = () => [...p.all(side(p), { cls: 'show' })].map((b) => b.textContent)
  assert.deepEqual(count(), ['All8', 'Waiting for an answer1', 'Questions3', 'Information1', 'Leaves1',
    ' PA · Work of PA4', ' HT · Work of HT4', ' CL · Work of CL5', 'Integrator1', ' Desk5'].map((t) => (t === 'Integrator1' ? ' ' + t : t)))
  const pick = async (key) => { await p.click(p.find(side(p), { at: key })); return numbers(p) }
  assert.deepEqual(await pick('show:open'), ['2'])
  assert.deepEqual(await pick('show:ask'), ['2', '7', '1'])
  assert.deepEqual(await pick('show:tell'), ['5'])
  assert.deepEqual(await pick('show:allow'), ['7'], 'a leave with its question')
  assert.match(p.address(), /open=messages&show=allow/)
  assert.deepEqual(await pick('with:PA'), [])
  assert.match(main(p).textContent, /No message fits this choice/)
  assert.deepEqual(await pick('show:'), ['5', '1'])
  assert.deepEqual(await pick('with:desk'), ['2', '7', '6', '5'], 'what is for everybody is for the desk, too')
  assert.deepEqual(await pick('with:desk'), ['2', '7', '6', '5', '1'], 'pressed again it is off')
})

test('a text stays a text, and only words in backticks are set as code', async () => {
  const text = '<img src=x onerror=alert(1)> `a <b> c` ``\nsee www.example.org, [a](b) and *this*'
  const p = await replay({ events: [sent(1, 1, 'tell', 'build PA', 'CL', { text })] })
  await p.show(messages())
  const [body] = p.all(main(p), { cls: 'txt' })
  assert.equal(body.textContent, text.replace('`a <b> c`', 'a <b> c'))
  assert.deepEqual(body.children.map((c) => [c.tagName, c.textContent]), [['CODE', 'a <b> c']])
})

test('a replay shows what had been said by then, and going back takes it away again', async () => {
  const p = await replay({ answer: FILES })
  await p.show(messages())
  assert.equal(numbers(p).length, 5)
  at(p, 1.5)
  assert.deepEqual(numbers(p), ['1'])
  assert.ok(cards(p)[0].classList.contains('open'))
  assert.deepEqual(p.get('WV.talkLine(A.board)').text, '1 question waits: PA asks CL, for 30 s')
  at(p, 0)
  assert.deepEqual(numbers(p), [])
  assert.match(main(p).textContent, /Nobody has written anything yet\./)
  assert.equal(p.get('WV.talkLine(A.board)').text, 'No messages to show.')
  // Before the leave the file was not allowed yet.
  await p.show(messages({ tab: 'files' }))
  at(p, 7.5)
  assert.ok(!main(p).textContent.includes('docs/list.svg'))
  at(p, 8.5)
  assert.ok(main(p).textContent.includes('docs/list.svg'))
})

test('after the wave nobody waits any more', async () => {
  const p = await replay()
  await p.show(messages())
  at(p, 15)
  assert.match(main(p).textContent, /^Never answered.*not answered/s)
  assert.deepEqual([[...p.all(main(p), { cls: 'open' })].length, [...p.all(main(p), { cls: 'wait' })].length], [0, 0])
  const line = p.get('WV.talkLine(A.board)')
  assert.deepEqual([line.hot, line.text], [false, '1 question never got an answer'])
})

test('the files of each lane, with the way to the message that allowed one', async () => {
  const p = await replay({ answer: { ...FILES, cut: true } })
  await p.show(messages({ tab: 'files' }))
  const [pa, ht, cl] = [...p.all(main(p), { cls: 'lane-files' })].map((e) => e.textContent)
  assert.match(pa, /PA · Work of PA.*Belongs to the lane.*crates\/core\/changed.*Shared, small changes only.*CHANGELOG\.mdwith HT, CL/s)
  assert.match(ht, /crates\/html\/Allowed by the desk.*docs\/list\.svgchanged.*to the message.*build\.rs/s)
  assert.match(cl, /No plan says which files belong here/)
  assert.match(main(p).textContent, /Not everything is listed.*Changed without belonging to the lane or being allowed.*Lane PAMakefile/s)
  assert.equal(p.count('/api/messages'), 1)
  await p.click(p.find(main(p), { at: 'allow:8:docs/list.svg' }))
  assert.equal(p.get('document.activeElement').dataset.k, 'message8')
  assert.ok(numbers(p).includes('7'))
})

// Of a long course only the newest are on the page until somebody asks for more.
test('a link to a message leads there, however many newer ones there are', async () => {
  const later = Array.from({ length: 80 }, (_, i) => sent(i + 3, 3, 'tell', 'build CL', 'PA'))
  const events = [sent(1, 1, 'allow', 'desk', 'HT', { files: ['build.rs'] }), sent(2, 2, 'tell', 'build PA', 'CL'), ...later]
  const lanes = [{ id: 'HT', owned: [], shared: [], allowed: [{ path: 'build.rs', changed: false, n: 1 }] }]
  const p = await replay({ events, answer: { lanes, foreign: [] } })
  await p.show(messages())
  assert.equal(numbers(p).length, 60)
  await p.show(messages({ tab: 'files' }))
  await p.click(p.find(main(p), { at: 'allow:1:build.rs' }))
  assert.equal(p.get('document.activeElement').dataset.k, 'message1')
  assert.deepEqual([numbers(p).length, p.get('A.open.n')], [82, ''])

  // The next message does not push it off the page, neither as the last of many nor as the last of the usual number.
  for (const n of [80, 58]) {
    const next = sent(90, 9, 'tell', 'build CL', 'PA')
    const read = await replay({ events: [...events.slice(0, 2 + n), next], open_: '&open=messages&n=1' })
    at(read, 8)
    assert.equal(numbers(read).length, 2 + n)
    at(read, 9.5)
    assert.deepEqual([numbers(read).length, numbers(read)[0], numbers(read).at(-1)], [3 + n, '90', '1'])
    assert.equal(read.get('document.activeElement').dataset.k, 'message1')
  }

  // An answer stands below its question: the question is what has to be there.
  const asked = [sent(1, 1, 'ask', 'build PA', 'CL'), sent(2, 2, 'answer', 'build CL', 'PA', { re: 1 }), ...later]
  const linked = await replay({ events: asked, open_: '&open=messages&n=2' })
  assert.equal(linked.get('A.open.n'), '2', 'not said yet: the link waits')
  at(linked, 9)
  assert.equal(linked.get('document.activeElement').dataset.k, 'message2')

  // A choice that leaves the message out ends the way there.
  const out = await replay({ events, open_: '&open=messages&show=ask&n=1' })
  at(out, 9)
  assert.equal(out.get('A.open.n'), '')
})

test('a record that is not whole accuses no lane without a warning', async () => {
  const says = async (answer) => {
    const p = await replay({ answer: { ...FILES, ...answer } })
    await p.show(messages({ tab: 'files' }))
    return main(p).textContent
  }
  const lost = /A leave may be missing here, so a file below may have been allowed\..*Belongs to the lane/s
  for (const [answer, why] of [
    [{ skipped: 1 }, /^1 line of the record cannot be read/], [{ more: true }, /^The record goes on/], [{ unreadable: true, foreign: null }, /^The record of the messages cannot be read/],
  ]) {
    const text = await says(answer)
    assert.match(text, why)
    assert.match(text, lost)
  }
  assert.doesNotMatch(await says({}), /may be missing/)
})

test('no file that belongs to nobody, and one that nobody can tell, are not the same', async () => {
  for (const [foreign, says] of [[[], /being allowed: nothing/], [null, /is not known\./]]) {
    const p = await replay({ answer: { ...FILES, foreign } })
    await p.show(messages({ tab: 'files' }))
    assert.match(main(p).textContent, says)
  }
})

test('what is wrong with the record is said', async () => {
  const says = async (answer, events = []) => {
    const p = await replay({ answer, events })
    await p.show(messages())
    return main(p).textContent
  }
  assert.match(await says({ missing: true }), /^This wave has no messages: nobody wrote one/)
  assert.match(await says({}), /^Nobody has written anything yet\.$/)
  // Whole texts: a record that lacks something does not say that nobody wrote.
  assert.equal(await says({ skipped: 1 }), '1 line of the record cannot be read and is left out.')
  assert.match(await says({ skipped: 3, more: true }, TALK), /3 lines of the record cannot be read.*only its beginning is shown/)
  assert.equal(await says({ unreadable: true }), 'The record of the messages cannot be read.')
  assert.equal(await says({ more: true }), 'The record goes on; only its beginning is shown.')
  assert.doesNotMatch(await says(() => reply(500)), /Nobody has written/)
  // The messages came with the replay: an answer that fails takes none of them away.
  assert.match(await says(() => reply(500), TALK), /error 500.*Text 2\./s)
})

test('the address leads to a tab, a choice and a message, whatever it holds', async () => {
  const p = await replay({ open_: '&open=messages&show=ask&with=CL&n=1' })
  assert.ok(p.isOpen())
  at(p, 9)
  assert.deepEqual(numbers(p), ['2', '1'])
  assert.equal(p.get('document.activeElement').dataset.k, 'message1')
  const files = await replay({ open_: '&open=messages&tab=files', answer: FILES })
  assert.equal([...files.all(main(files), { cls: 'lane-files' })].length, 3)
  const odd = await replay({ open_: '&open=messages&tab=toString&show=__proto__&with=%3Cb%3E&n=x' })
  at(odd, 9)
  assert.deepEqual([numbers(odd).length, odd.get('A.open.with')], [5, ''])
})

test('the page opens from the panels, too, and Escape brings the keyboard back', async () => {
  const p = await replay()
  const button = [...p.all(p.$('panel'), { text: 'Open' })][0]
  button.focus()
  await p.click(button)
  assert.deepEqual([p.isOpen(), p.get('A.open.view')], [true, 'messages'])
  p.press('Escape')
  assert.equal(p.get('document.activeElement'), button)
  p.get("setFocus({ type: 'part', id: 'talk' })")
  assert.match(p.text('panel'), /Messages.*8.*1.*Open/s)
  // A click on the card.
  p.get("const card = A.board.L.parts.get('talk'), v = WV.view; Object.assign(v, { to: null })")
  const [x, y] = p.get('[(card.cx - v.ox) * v.scale, (card.cy - v.oy) * v.scale]')
  p.get('click')({ clientX: x, clientY: y })
  assert.deepEqual([p.isOpen(), p.get('A.open.view')], [true, 'messages'])
})

test('live, a message appears by itself on both tabs, and what it changes is asked for', async () => {
  const p = await serve({ live: true, say: { '/api/messages': () => noTalk({ missing: false }) } })
  await p.show(messages())
  assert.equal(p.count('/api/messages'), 1)
  const now = Date.now(), one = sent(1, 0, 'ask', 'build PA', 'desk')
  Object.assign(one, { t: now }); one.msg.at = now
  p.streams[0].say('events', [one])
  assert.deepEqual([...p.get('A.balls.list.map((b) => b.color)')], ['#ffb347'], 'a ball runs in the colour of a question')
  // So do the trace that it leaves and its line in the list of events.
  p.get('WV.trace = (ctx, pts, color) => { WV.traced = [...(WV.traced || []), color] }')
  p.frames(20)
  await settle()
  assert.ok(p.get('WV.traced').includes('#ffb347'))
  assert.match(p.$('ticker').children[0].style.cssText, /#ffb347/)
  assert.deepEqual([numbers(p), p.count('/api/messages')], [['1'], 2])
  await p.show(messages({ tab: 'files' }))
  const leave = sent(2, 0, 'allow', 'desk', 'PA', { re: 1, files: ['build.rs'] })
  leave.t = leave.msg.at = now + 1
  p.answers['/api/messages'] = () => noTalk({ missing: false, lanes: [{ id: 'PA', owned: [], shared: [], allowed: [{ path: 'build.rs', changed: false, n: 2 }] }], foreign: [] })
  p.streams[0].say('events', [leave])
  p.frames(20)
  await settle()
  p.frames(20)
  assert.match(main(p).textContent, /Allowed by the desk.*build\.rs/)
  assert.doesNotMatch(main(p).textContent, /changed/)
  // A commit is no message, and changes the files.
  const before = p.count('/api/messages')
  p.answers['/api/messages'] = () => noTalk({ missing: false, lanes: [{ id: 'PA', owned: [], shared: [], allowed: [{ path: 'build.rs', changed: true, n: 2 }] }], foreign: [] })
  p.streams[0].say('events', [{ t: now + 2, who: 'git', kind: 'git', dir: 'out', target: 'rail:PA', say: { key: 'act.commit_on', args: { what: 'lane/PA' } }, detail: '', size: 200, call: 'a81c3f0', ok: true }])
  p.frames(20)
  await settle()
  p.frames(20)
  assert.equal(p.count('/api/messages'), before + 1)
  assert.match(main(p).textContent, /build\.rschanged/)
})

// A part whose type has no entry in the page's own table would stay an empty place without a word.
test('the page draws every part of the board, the card too', async () => {
  for (const p of [await replay(), await serve({ live: true })]) {
    const without = p.get('[...new Set([...A.board.L.parts.values()].map((x) => x.type))].filter((type) => !DRAW[type])')
    assert.deepEqual([...without], ['slot'], 'only the slots, which their rack draws')
    p.get('WV.drawTalk = (ctx, part) => { WV.drawn = part.id }')
    p.frames(1)
    assert.equal(p.get('WV.drawn'), 'talk')
  }
})

test('each lane has a colour of its own', () => {
  const { WV, b } = boardOf({ size: 'full', lanes: 3 })
  assert.equal(new Set(['PA', 'HT', 'CL', 'IN', 'desk'].map((id) => WV.laneColor(b, id))).size, 5)
})

const boardOf = (options, WV = load()) => {
  const { run, agents } = wave(options)
  run.end = START + 30 * MINUTE
  return { WV, b: new WV.Board(agents, run, project()) }
}

test('a ball runs from the sender over the card to the receiver, in the colour of its kind', () => {
  const { WV, b } = boardOf({ size: 'full', lanes: 5 })
  const card = b.L.parts.get('talk'), near = ([x, y], p) => x >= p.x - 1 && x <= p.x + p.w + 1 && y >= p.y - 1 && y <= p.y + p.h + 1
  const run = (e) => b.apply(e, true)
  const [ask] = run(sent(1, 1, 'ask', 'build PA', 'CL'))
  const [pa, cl, desk, integ] = ['rack:PA', 'rack:CL', 'desk', 'rack:IN'].map((id) => b.L.parts.get(id))
  assert.ok(near(ask.pts[0], pa) && near(ask.pts.at(-1), cl) && ask.pts.some((x) => near(x, card)))
  assert.equal(ask.color, '#ffb347')
  const [answer] = run(sent(2, 2, 'answer', 'build CL', 'PA', { re: 1 }))
  assert.deepEqual([...answer.pts].map(String), [...ask.pts].map(String).reverse())
  const all = run(sent(3, 3, 'tell', 'build HT', 'all'))
  assert.equal(all.length, 4, 'one to each other lane')
  const [leave] = run(sent(4, 4, 'allow', 'desk', 'PA', { files: ['build.rs', 'a.md'] }))
  assert.ok(near(leave.pts[0], desk) && near(leave.pts.at(-1), pa) && leave.color === '#ffd84a')
  const [joined] = run(sent(5, 5, 'tell', 'build IN', 'desk'))
  assert.ok(near(joined.pts[0], integ) && near(joined.pts.at(-1), desk))
  assert.equal(run(sent(6, 6, 'tell', 'build ZZ', 'PA')).length, 0, 'a lane that is not on the board')
  assert.equal(b.apply(sent(7, 7, 'tell', 'build HT', 'all'), false).length, 0)
  WV.lang = 'en'
  assert.equal(WV.eventLine(b.ticker[0].e, b.ticker[0].ag), 'build PA asks Lane CL: Text 1.')
  const line = b.ticker.find(({ e }) => e.msg.kind === 'allow')
  const said = WV.eventLine(line.e, line.ag)
  assert.ok(said.includes('build.rs, a.md') && !said.includes('Text 4.'), said)
})

test('the card says who waits for whom, of several the first, and is quiet without a message', () => {
  for (const lang of ['en', 'de']) {
    for (const options of [{ size: 'small', lanes: 1 }, { size: 'full', lanes: 3 }, { size: 'full', lanes: 10 }]) {
      const { WV, b } = boardOf(options)
      WV.lang = lang
      const card = b.L.parts.get('talk')
      const says = (waits) => {
        const { ctx, texts, strokes } = canvas()
        WV.drawTalk(ctx, card, b, 0)
        // Orange while somebody waits, and only then.
        assert.deepEqual([strokes.includes('#ffb347'), texts.at(-1).color === '#ffd89a'], [waits, waits])
        for (const { t, x, w, align } of texts) {
          const left = align === 'right' ? x - w : x
          assert.ok(left >= card.x && left + w <= card.x + card.w, `${t} sticks out`)
        }
        return texts.map((x) => x.t)
      }
      assert.deepEqual(says(false), lang === 'en' ? ['Messages', 'No messages to show.'] : ['Nachrichten', 'Keine Nachrichten zu zeigen.'])
      b.apply(sent(1, 1, 'ask', 'build PA', 'desk'), false)
      b.t = START + 3 * MINUTE
      assert.deepEqual(says(true), lang === 'en' ? ['Messages', '1 message', '1 question waits: PA asks Desk, for 2 min 0 s']
        : ['Nachrichten', '1 Nachricht', '1 Frage wartet: PA fragt Leitstand, seit 2 Min. 0 s'])
      b.apply(sent(2, 3, 'ask', 'build HT', 'PA'), false)
      assert.match(says(true)[2], lang === 'en' ? /^2 questions wait, the first for 2 min 0 s: PA/ : /^2 Fragen warten, die erste seit 2 Min\. 0 s: PA/)
      b.apply(sent(3, 4, 'answer', 'desk', 'PA', { re: 1 }), false)
      b.apply(sent(4, 4, 'allow', 'desk', 'HT', { re: 2, files: ['a'] }), false)
      assert.equal(says(false)[2], lang === 'en' ? 'Nobody waits for an answer.' : 'Niemand wartet auf eine Antwort.')
    }
  }
})

test('in the demo a question waits for a while, and in the end none is open', () => {
  const WV = load(), demo = fixture('demo.json')
  const b = new WV.Board(demo.agents, demo.run, WV.withPrograms(demoProject(), demo.noticed, demo.events))
  let longest = 0
  for (const e of demo.events) {
    b.apply(e, false)
    for (const m of WV.waiting(b)) longest = Math.max(longest, e.t - m.at)
    if (e.msg) assert.ok(b.ticker.at(-1).e === e && (e.msg.from === 'desk' || b.ticker.at(-1).ag), 'the page knows who wrote it')
  }
  assert.ok(longest >= 2 * MINUTE, String(longest))
  assert.deepEqual([...b.talk.open()], [])
})
