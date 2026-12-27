// Takes one picture: opens the page at its address, waits for what must be there, makes everything stand still.
// The page's time is in this script's hands, or the lights and the balls would be elsewhere in each run.

// In ms: how long a sign may take to come.
const TO_COME = 20 * 1000
// The page's own time, in ms. Every picture is taken after `STILL`, which no wait reaches: however long the loading took, the
// lights then stand the same. The page takes no step of more than 100.
const STILL = 1e9, STEP = 100, PLAY_STEP = 50
// Enough steps for the camera to arrive, what has just lit up to go dark, and the sharp board to be painted. One more than a
// multiple of five, so that head and foot, which are drawn every 400 ms, are drawn with the last one.
const TO_REST = 61
// How many steps a replay may play, which is two hours of a wave at the page's 60 times.
const TO_PLAY = 2400
// The zone in which the pictures were taken from the start: UTC+1, without the name of a place. The names Etc/GMT count the
// other way round, so the minus is right.
const ZONE = 'Etc/GMT-1'

// Runs in the page before its own scripts.
const CLOCK = (lang) => {
  const real = window.requestAnimationFrame.bind(window)
  let now = 0, waiting = []
  performance.now = () => now
  window.requestAnimationFrame = (act) => waiting.push(act)
  window.pictureClock = {
    set(ms) { now = ms },
    step(ms) {
      now += ms
      const due = waiting
      waiting = []
      for (const act of due) act(now)
    },
    // Two drawings of the browser itself: by then it has told the page the size of the board, which empties the board.
    drawn: () => new Promise((done) => { real(() => real(done)) }),
  }
  if (location.protocol === 'http:') localStorage.setItem('wave-viewer.lang', lang)
}

// A call of a function of this repository in the page.
const call = (act, ...args) => `(${act})(${args.map((a) => JSON.stringify(a)).join(', ')})`

class Page {
  static async open(pipe, address, picture, factor) {
    const { targetId } = await pipe.send('Target.createTarget', { url: 'about:blank' })
    const { sessionId } = await pipe.send('Target.attachToTarget', { targetId, flatten: true })
    const page = Object.assign(new Page(), { pipe, targetId, sessionId, wrong: '' })
    pipe.hear = ({ method, params, sessionId: from }) => {
      if (from !== sessionId || page.wrong) return
      const e = method === 'Runtime.exceptionThrown' ? params.exceptionDetails.exception || params.exceptionDetails
        : method === 'Runtime.consoleAPICalled' && params.type === 'error' ? params.args[0] : null
      if (e) page.wrong = String(e.description || e.value || e.text).slice(0, 500)
    }
    const [width, height] = picture.window
    await page.send('Page.enable')
    await page.send('Runtime.enable')
    await page.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: factor, mobile: false })
    await page.send('Emulation.setTimezoneOverride', { timezoneId: ZONE })
    await page.send('Page.addScriptToEvaluateOnNewDocument', { source: call(CLOCK, picture.lang) })
    const { errorText } = await page.send('Page.navigate', { url: address })
    if (errorText) throw new Error(`the page does not open: ${errorText}`)
    return page
  }

  send(method, params) {
    return this.pipe.send(method, params, this.sessionId)
  }

  // What an expression gives in the page. Whatever the page itself reported as an error is one here, too.
  async get(expression) {
    const { result, exceptionDetails: e } = await this.send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })
    if (e) throw new Error(`in the page: ${(e.exception && e.exception.description) || e.text}`)
    if (this.wrong) throw new Error(`the page reports an error: ${this.wrong}`)
    return result.value
  }

  // Lets the page draw until `there` holds. The answers of the server come in real time, so the browser draws in between.
  // A sign that fails, because it looks into an element that is not there yet, has not come; what it said is told in the end.
  async until(what, there) {
    for (const end = Date.now() + TO_COME; ;) {
      const no = await this.get(`(() => { try { return ${call(there)} ? null : '' } catch (e) { return ' (' + e + ')' } })()`)
      if (no === null) return
      if (Date.now() > end) throw new Error(`${what} did not come within ${TO_COME / 1000} s: ${there}${no}`)
      await this.get(`window.pictureClock ? (pictureClock.step(${STEP}), pictureClock.drawn()) : null`)
    }
  }
}

// Without a wave the page would show another one, and an unknown view is passed over: both must not become a picture.
const shown = (view) => {
  const says = $('notes').textContent
  if (says) return `the page says: ${says}`
  const open = $('large').classList.contains('hidden') ? '' : $('large-body').className.split(' ')[1]
  if (open !== view) return view ? `the page has no view "${view}"` : `the page has the view "${open}" open`
  if (view && $('large-info').textContent.includes(WV.t('large.at_end'))) return 'its moment lies before the end of the invented wave'
  const broken = [...document.querySelectorAll('.card.warn')].find((c) => c.textContent.includes(WV.t('large.broken')))
  return broken ? `the page says: ${broken.textContent}` : ''
}

export async function take(pipe, address, picture, factor) {
  const { at, open = {}, there, steps = [], play, part, size } = picture
  const page = await Page.open(pipe, `${address}/#${new URLSearchParams({ replay: 'wf_de300000-001', at, ...open })}`, picture, factor)
  const check = async () => {
    const wrong = await page.get(call(shown, open.open || ''))
    if (wrong) throw new Error(wrong)
  }
  // The computer is told by the live stream, and its card lays the board out anew.
  await page.until('the invented wave', () => A.board && A.replay.data && A.machine)
  await check()
  await page.until('what the picture shows', there)
  for (const step of steps) {
    await page.get(`void ${call(step.act)}`)
    await page.until('what a step in the page leads to', step.there)
  }
  // The board is laid out anew at its moment: the machines have turned while the page waited, once more or less in each run.
  await page.get(`pictureClock.set(${STILL}); layAnew(); for (let i = 0; i < ${TO_REST}; i++) pictureClock.step(${STEP})`)
  if (play) {
    await page.get(call(playTo, play.to, PLAY_STEP, TO_PLAY))
    if (!await page.get(call(play.there))) throw new Error(`at ${play.to} the replay does not show what the picture is about: ${play.there}`)
  }
  await page.get('pictureClock.drawn()')
  await check()
  const clip = await page.get(call(standStill, part || ''))
  const { data } = await page.send('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 1 } })
  const png = Buffer.from(data, 'base64')
  const got = pngSize(png)
  if (got.join() !== size.join()) throw new Error(`it has ${got.join('x')} pixels, expected ${size.join('x')}`)
  await pipe.send('Target.closeTarget', { targetId: page.targetId })
  return png
}

// Plays until the page's own clock at the foot shows this time.
const playTo = (time, step, most) => {
  $('rp-play').click()
  for (let i = 0; i < most; i++) {
    pictureClock.step(step)
    if ($('rp-time').textContent.endsWith(time)) return
  }
  throw new Error(`the replay never shows ${time}, but ends at ${$('rp-time').textContent}`)
}

// Ends the animations of the style sheet, and gives the place of what is cut out.
const standStill = (part) => {
  for (const a of document.getAnimations()) a.cancel()
  if (!part) return { x: 0, y: 0, width: innerWidth, height: innerHeight }
  const { x, y, width, height } = document.querySelector(part).getBoundingClientRect()
  return { x, y, width, height }
}

// The size stands in the head of a PNG.
export const pngSize = (png) => (png.length < 24 ? [0, 0] : [png.readUInt32BE(16), png.readUInt32BE(20)])
