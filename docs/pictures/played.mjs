// What stands in for cargo, the viewer and the browser in pictures.test.mjs: node played.mjs <role> <its arguments>.
// PLAY in the environment says what goes wrong: `cargo` 'fails' or 'silent'; `viewer` the pieces of what it says, `ends` right
// after them; `browser` 'dies', 'refuses', 'hangs' or 'broken' at the second page, `deaf` to SIGTERM.
import fs from 'node:fs'
import path from 'node:path'
import vm from 'node:vm'
import { spawn } from 'node:child_process'

const [role, ...args] = process.argv.slice(2)
const play = JSON.parse(process.env.PLAY)
const note = (name, pid) => fs.writeFileSync(path.join(play.notes, `${name}-${pid}`), JSON.stringify({ role: name, pid, args, home: process.env.HOME, desktop: process.env.DBUS_SESSION_BUS_ADDRESS || '' }))
note(role, process.pid)

// Stays for a while, as the real one, but never for ever; with a helper, as a browser has many.
function stay() {
  setTimeout(() => process.exit(9), 60000)
  const helper = spawn('/bin/sh', ['-c', 'sleep 60 & wait'], { stdio: 'ignore', env: { PATH: '/usr/bin:/bin' } })
  note('helper', helper.pid)
}

if (role === 'cargo') {
  if (play.cargo === 'fails') { console.error('error: it does not compile'); process.exit(101) }
  const made = (name, executable) => console.log(JSON.stringify({ reason: 'compiler-artifact', target: { name }, executable }))
  made('wave-factory', null)
  if (play.cargo !== 'silent') made('wave-viewer', path.join(play.bin, 'wave-viewer'))
  console.log(JSON.stringify({ reason: 'build-finished', success: true }))
} else if (role === 'wave-viewer') {
  for (const piece of play.viewer || ['wave-viewer: http://127.0.0.1:4', '321/\n', 'more\n']) await new Promise((done) => { process.stdout.write(piece, () => setTimeout(done, 20)) })
  if (play.ends) process.exit(3)
  stay()
} else browser()

// A page with the little that the pictures "viewer" and "report" look at, and with every view but the messages.
function openPage(url, { width, height, deviceScaleFactor }, source) {
  const wanted = new URLSearchParams(new URL(url).hash.slice(1))
  const view = ['changes', 'tests', 'doc', 'settings'].includes(wanted.get('open')) ? wanted.get('open') : ''
  const element = (more = {}) => ({ textContent: '', className: '', classList: { contains: () => false }, ...more })
  const ids = {
    notes: element(), panel: element(), 'large-info': element(), 'legend-box': element({ open: true }), 'st-agents': element({ textContent: '4 working · 26 of 33 done' }),
    large: element({ classList: { contains: () => !view } }), 'large-body': element({ className: `cols ${view}` }),
    'rp-time': element(), 'rp-play': element({ click: () => { playing = true } }),
  }
  let playing = false, last = 0, seconds = +wanted.get('at')
  const agent = { id: 'a7', label: 'fix PA' }
  const world = {
    $: (id) => ids[id], performance: {}, location: { protocol: 'http:' }, localStorage: { setItem() {} }, innerWidth: width, innerHeight: height,
    document: { getAnimations: () => [], querySelectorAll: () => [], querySelector: () => null }, WV: { t: (key) => key },
    A: { board: { t: 2, run: { end: 1 }, agents: new Map([[agent.id, agent]]), L: { parts: new Map([['rack:PA', {}]]) } }, replay: { data: {} }, machine: {}, balls: { list: [1] } },
    setFocus: ({ id }) => { ids.panel.textContent = id === agent.id ? 'Findings and what became of them' : '' }, fitRect: () => ({}), zoomTo() {}, layAnew() {},
    requestAnimationFrame: (act) => setImmediate(act, 0),
  }
  world.window = world
  vm.runInNewContext(source, world)
  // As the page does it: a second of its own is a minute of the wave, and the clock at the foot is drawn with each frame.
  const frame = (now) => {
    if (playing) seconds += ((now - last) / 1000) * 60
    last = now
    ids['rp-time'].textContent = '05/01 ' + new Date(Date.UTC(2026, 0, 5, 9, 9) + seconds * 1000).toISOString().slice(11, 19)
    world.requestAnimationFrame(frame)
  }
  world.requestAnimationFrame(frame)
  return { world, factor: deviceScaleFactor }
}

function browser() {
  if (play.deaf) process.on('SIGTERM', () => {})
  stay()
  const to = fs.createWriteStream(null, { fd: 4 })
  let text = '', metrics = {}, source = '', page = null, pages = 0
  const does = {
    'Target.createTarget': () => { pages++; return { targetId: `t${pages}` } },
    'Target.attachToTarget': () => ({ sessionId: `s${pages}` }),
    'Emulation.setDeviceMetricsOverride': (p) => { metrics = p; return {} },
    'Page.addScriptToEvaluateOnNewDocument': (p) => { source = p.source; return {} },
    'Page.navigate': ({ url }) => {
      if (pages > 1 && play.browser === 'dies') process.exit(5)
      if (pages > 1 && play.browser === 'hangs') return null
      if (pages > 1 && play.browser === 'refuses') throw new Error('no such page')
      page = openPage(url, metrics, source)
      if (pages > 1 && play.browser === 'broken') say({ method: 'Runtime.exceptionThrown', sessionId: `s${pages}`, params: { exceptionDetails: { text: 'Uncaught', exception: { description: 'Error: a mistake in the page' } } } })
      return {}
    },
    'Runtime.evaluate': async ({ expression }) => {
      try {
        return { result: { value: await vm.runInNewContext(`(async () => (${expression.includes(';') && !expression.startsWith('(') ? `(() => { ${expression} })()` : expression}))()`, page.world) } }
      } catch (e) {
        return { result: {}, exceptionDetails: { text: 'Uncaught', exception: { description: String(e) } } }
      }
    },
    // A PNG's head is all that is looked at.
    'Page.captureScreenshot': ({ clip }) => {
      const png = Buffer.alloc(24)
      png.write('89504e470d0a1a0a', 'hex')
      png.writeUInt32BE(clip.width * page.factor, 16)
      png.writeUInt32BE(play.small ? 7 : clip.height * page.factor, 20)
      return { data: png.toString('base64') }
    },
  }
  const say = (message) => to.write(JSON.stringify(message) + '\0')
  fs.createReadStream(null, { fd: 3 }).setEncoding('utf8').on('data', async (more) => {
    const messages = (text + more).split('\0')
    text = messages.pop()
    for (const { id, method, params } of messages.map((m) => JSON.parse(m))) {
      try {
        const result = await (does[method] || (() => ({})))(params)
        if (result) say({ id, result })
      } catch (e) {
        say({ id, error: { message: e.message } })
      }
    }
  })
}
