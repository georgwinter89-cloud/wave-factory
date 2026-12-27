// What stands in for the pages of a browser: `played.mjs` puts it behind the pipe, and pictures.test.mjs asks it directly.
import vm from 'node:vm'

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
    document: { getAnimations: () => [], querySelectorAll: () => [], querySelector: () => null }, WV: { t: (key) => key, view: {} },
    A: {
      board: { t: 2, run: { end: 1 }, agents: new Map([[agent.id, agent]]) }, replay: { data: {} }, machine: {},
      // Only a replay that runs has balls.
      balls: { get list() { return playing ? [1] : [] } },
    },
    setFocus: ({ id }) => { ids.panel.textContent = id === agent.id ? 'Findings and what became of them' : '' }, zoomTo() {}, layAnew() {},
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

// Gives the answer to each command, null for none. `say` gets what the browser says of itself. `play`: see played.mjs.
export function playedBrowser(play, say) {
  let metrics = {}, source = '', page = null, pages = 0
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
        // As in the browser, the value of a script is that of its last expression.
        return { result: { value: await vm.runInContext(expression, page.world) } }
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
  return async (method, params) => (does[method] ? does[method](params) : {})
}
