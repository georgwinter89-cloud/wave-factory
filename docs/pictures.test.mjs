// What of the pictures needs no browser, against stand-ins: node docs/pictures.test.mjs. plugin/tests/files.mjs runs it.
import test from 'node:test'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { PassThrough } from 'node:stream'
import { IMAGES, PICTURES, readArgs } from './pictures.mjs'
import { BROWSERS, Pipe, findBrowser } from './pictures/browser.mjs'
import { pngSize } from './pictures/page.mjs'
import { Computer } from './pictures/standins.mjs'
import { within } from './pictures/started.mjs'
import { addressOf, builtProgram, firstLine } from './pictures/viewer.mjs'

// Runs `act` with a computer that is gone afterwards.
const on = (options, act) => async () => {
  const computer = new Computer(options)
  try { await act(computer) } finally { computer.remove() }
}
const old = (computer, ...names) => { for (const name of names) fs.writeFileSync(path.join(computer.images, name + '.png'), 'old ' + name) }
const files = (computer) => Object.fromEntries(fs.readdirSync(computer.images).map((f) => [f, fs.readFileSync(path.join(computer.images, f))]))
const texts = (computer) => Object.fromEntries(Object.entries(files(computer)).map(([f, bytes]) => [f, bytes.toString()]))
const roles = (computer) => [...new Set(computer.started.map((s) => s.role))].sort()

test('the list has each picture once, with the size its file has', () => {
  assert.deepEqual(Object.fromEntries(PICTURES.map((p) => [p.name, p.size.join('x')])), {
    viewer: '2400x1500', report: '2400x1350', changes: '2010x1149', tests: '2010x1089', spec: '2010x1149', plan: '2010x1149',
    settings: '2010x1299', messages: '2010x1149',
  })
  assert.equal(new Set(PICTURES.map((p) => p.name)).size, PICTURES.length)
  for (const { name, size } of PICTURES) {
    const file = path.join(IMAGES, name + '.png')
    // Whether the file is there at all is a question of files.mjs.
    if (fs.existsSync(file)) assert.deepEqual(pngSize(fs.readFileSync(file)), size, name)
  }
})

test('--list prints the names and starts nothing', on({ browsers: [] }, async (computer) => {
  const { out, err, code } = await computer.run(['--list'])
  assert.deepEqual([out.trim().split('\n'), err, code], [PICTURES.map((p) => p.name), '', 0])
  assert.deepEqual([computer.started, computer.left], [[], []])
}))

test('what was typed wrong is told, and nothing starts', on({}, async (computer) => {
  for (const [args, says] of [[['viewr'], /no picture viewr; there are viewer, report/], [['--to'], /--to needs a value/], [['--browser', '--list'], /--browser needs a value/], [['--all'], /unknown argument --all/]]) {
    const { err, code } = await computer.run(args)
    assert.match(err, says)
    assert.equal(code, 2)
  }
  assert.deepEqual([computer.started, computer.left], [[], []])
}))

test('the arguments stand in any order, and paths count from where one is', () => {
  const args = readArgs(['spec', '--to', 'there', 'plan', '--browser', 'bin/mine'])
  assert.deepEqual(args, { list: false, to: path.resolve('there'), browser: path.resolve('bin/mine'), names: ['spec', 'plan'] })
  assert.equal(readArgs([]).to, IMAGES)
})

test('each usual name of a browser is found, the first one first, and only a program counts', on({ browsers: [] }, async (computer) => {
  const { top, bin } = computer
  const other = path.join(top, 'other')
  fs.mkdirSync(other)
  for (const name of [...BROWSERS].reverse()) {
    computer.put(name, 'browser')
    assert.equal(findBrowser(null, [other, bin]), path.join(bin, name))
  }
  // A folder and a file that cannot be started have the first name, in a folder that is looked through before.
  fs.mkdirSync(path.join(other, BROWSERS[0]))
  fs.writeFileSync(path.join(top, BROWSERS[0]), '', { mode: 0o644 })
  assert.equal(findBrowser(null, [other, top, bin]), path.join(bin, BROWSERS[0]))
  assert.equal(findBrowser(path.join(bin, 'brave'), [bin]), path.join(bin, 'brave'))
}))

test('without a browser, or with one that is not there, it says so before it builds', on({ browsers: [] }, async (computer) => {
  const none = await computer.run([])
  assert.match(none.err, /no browser of the Chromium family found: none of chromium, chromium-browser, google-chrome, google-chrome-stable, brave is in PATH. Name one with --browser <path>/)
  const wrong = await computer.run(['--browser', 'nowhere'])
  assert.match(wrong.err, /nowhere is no program that can be started/)
  assert.deepEqual([none.code, wrong.code, computer.started, computer.left], [1, 1, [], []])
}))

test('the program is where cargo says, whatever else it built', () => {
  const line = (name, executable) => JSON.stringify({ reason: 'compiler-artifact', target: { name }, executable })
  assert.equal(builtProgram([line('wave-viewer', null), line('wave-factory', '/t/wave-factory'), line('wave-viewer', '/t/wave-viewer'), '{"reason":"build-finished"}', ''].join('\n')), '/t/wave-viewer')
  assert.equal(builtProgram(line('wave-factory', '/t/wave-factory')), null)
})

test('the address is the whole first line, in however many pieces', async () => {
  const say = async (...pieces) => {
    const stream = new PassThrough(), line = firstLine(stream)
    for (const p of pieces) stream.write(p)
    stream.end()
    return addressOf(await line)
  }
  assert.equal(await say('wave-viewer: http://127.0', '.0.1:8790/\nmore'), 'http://127.0.0.1:8790')
  await assert.rejects(say('wave-viewer: http://example.org:80/\n'), /did not say its address, but: "wave-viewer: http:\/\/example.org:80\/"/)
  await assert.rejects(say('wave-viewer: http://127.0.0.1:87'), /ended before its first line was complete/)
  await assert.rejects(say('x'.repeat(5000)), /did not say its address/)
})

test('a wait ends, and names what it waited for', async () => {
  await assert.rejects(within(10, 'the moon', new Promise(() => {})), /the moon: nothing after 0.01 s/)
  assert.equal(await within(1000, 'the sun', Promise.resolve('up')), 'up')
})

test('messages of the browser come in pieces and several at once', async () => {
  const to = new PassThrough(), from = new PassThrough(), pipe = new Pipe(to, from), heard = []
  let sent = ''
  to.on('data', (bytes) => { sent += bytes })
  pipe.hear = (m) => heard.push(m.method)
  const answers = [pipe.send('A'), pipe.send('B', { x: 1 }, 's'), pipe.send('C')]
  await new Promise((done) => setImmediate(done))
  assert.deepEqual(sent.split('\0'), ['{"id":1,"method":"A","params":{}}', '{"id":2,"method":"B","params":{"x":1},"sessionId":"s"}', '{"id":3,"method":"C","params":{}}', ''])
  const bytes = Buffer.from('{"id":2,"result":"größer"}\0{"method":"said"}\0{"id":1,"result":1}\0{"id":3,"error":{"message":"not so"}}\0')
  // In the middle of a letter of two bytes, too.
  const cut = bytes.indexOf(Buffer.from('ö')) + 1
  from.write(bytes.subarray(0, 5)); from.write(bytes.subarray(5, cut)); from.write(bytes.subarray(cut))
  await assert.rejects(answers[2], /the browser refuses C: not so/)
  assert.deepEqual([await answers[0], await answers[1], heard], [1, 'größer', ['said']])
})

test('a pipe that closes or talks nonsense ends every question', async () => {
  for (const [end, says] of [[(from) => from.end(), /closed its pipe/], [(from) => from.write('nonsense\0'), /sent what is no message: "nonsense"/]]) {
    const from = new PassThrough(), pipe = new Pipe(new PassThrough(), from), open = pipe.send('A')
    from.resume()
    end(from)
    await assert.rejects(open, says)
    await assert.rejects(pipe.send('B'), says)
  }
})

test('the pictures replace the old ones, with nothing of the user\'s and nothing left behind', on({}, async (computer) => {
  old(computer, 'viewer', 'spec')
  const { out, err, code } = await computer.run(['--to', computer.images, 'report', 'viewer'])
  assert.deepEqual([err, code], ['', 0])
  assert.match(out, /took viewer\ntook report\n2 written to /)
  const got = files(computer)
  assert.deepEqual([Object.keys(got), pngSize(got['viewer.png']), pngSize(got['report.png']), got['spec.png'].toString()], [['report.png', 'spec.png', 'viewer.png'], [2400, 1500], [2400, 1350], 'old spec'])
  assert.deepEqual([roles(computer), computer.left], [['browser', 'cargo', 'helper', 'wave-viewer'], []])
  const [viewer, browser] = ['wave-viewer', 'browser'].map((role) => computer.started.find((s) => s.role === role))
  assert.deepEqual(viewer.args, ['--demo', '--port', '0'])
  for (const { home, desktop } of [viewer, browser]) assert.deepEqual([home.startsWith(computer.tmp + path.sep), desktop], [true, ''])
  const profile = browser.args.find((a) => a.startsWith('--user-data-dir='))
  assert.ok(profile.slice('--user-data-dir='.length).startsWith(browser.home + path.sep), profile)
}))

// Each of these fails at a place of its own, and each time the old pictures stay and all that was started is gone.
for (const [what, play, names, says] of [
  ['cargo fails', { cargo: 'fails' }, ['viewer'], /it does not compile[^]*cargo ended with 101/],
  ['cargo names no program', { cargo: 'silent' }, ['viewer'], /did not say where the program wave-viewer is/],
  ['the viewer says something else', { viewer: ['cannot listen\n'] }, ['viewer'], /did not say its address, but: "cannot listen"/],
  ['the viewer ends before it speaks', { viewer: ['wave'], ends: true }, ['viewer'], /wave-viewer ended with 3|ended before its first line was complete/],
  ['the browser dies', { browser: 'dies' }, ['viewer', 'report'], /the browser ended with 5|the browser closed its pipe|the pipe to the browser broke/],
  ['the browser refuses', { browser: 'refuses' }, ['viewer', 'report'], /the picture report: the browser refuses Page.navigate: no such page/],
  ['the page has a mistake', { browser: 'broken' }, ['viewer', 'report'], /the picture report: the page reports an error: Error: a mistake in the page/],
  ['the picture has another size', { small: true }, ['viewer'], /the picture viewer: it has 2400x7 pixels, expected 2400x1500/],
  ['the page has no such view', {}, ['viewer', 'messages'], /the picture messages: the page has no view "messages"/],
  ['the browser does not listen to a request to end', { small: true, deaf: true }, ['viewer'], /it has 2400x7 pixels/],
]) {
  test(`nothing is replaced and nothing is left when ${what}`, on({ play }, async (computer) => {
    old(computer, ...names)
    const { err, code } = await computer.run(['--to', computer.images, ...names])
    assert.match(err, says)
    assert.equal(code, 1)
    assert.deepEqual(texts(computer), Object.fromEntries(names.map((n) => [n + '.png', 'old ' + n])))
    assert.deepEqual(computer.left, [])
  }))
}

for (const [signal, ends] of [['SIGINT', 130], ['SIGTERM', 143], ['SIGHUP', 129]]) {
  test(`${signal} while the browser hangs ends all of it, also when it comes twice`, on({ play: { browser: 'hangs' } }, async (computer) => {
    old(computer, 'viewer', 'report')
    let sent = 0
    const { err, code } = await computer.run(['--to', computer.images, 'viewer', 'report'], (child, out) => {
      if (out.includes('took viewer')) while (sent < 2) { child.kill(signal); sent++ }
    })
    assert.deepEqual([sent, err.trim(), code], [2, `pictures: stopped by ${signal}`, ends])
    assert.deepEqual(texts(computer), { 'report.png': 'old report', 'viewer.png': 'old viewer' })
    assert.deepEqual(computer.left, [])
  }))
}
