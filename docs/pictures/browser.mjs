// A browser of the Chromium family without a window, and the pipe to its debugging interface: Node 20 has no WebSocket of its own.
import fs from 'node:fs'
import path from 'node:path'
import { within } from './started.mjs'

export const BROWSERS = ['chromium', 'chromium-browser', 'google-chrome', 'google-chrome-stable', 'brave']

// In ms: how long the browser may take to start, and for each answer.
const TO_START = 30 * 1000, TO_ANSWER = 30 * 1000
// The longest message, in bytes. A picture has some megabytes.
const LONGEST = 100 * 1024 * 1024

const isProgram = (file) => {
  try {
    fs.accessSync(file, fs.constants.X_OK)
    return fs.statSync(file).isFile()
  } catch (e) {
    // Whatever keeps us from looking also keeps us from starting it.
    return false
  }
}

// The browser at `wanted`, else the first of the usual names that is in PATH.
export function findBrowser(wanted, folders = (process.env.PATH || '').split(path.delimiter).filter(Boolean)) {
  if (wanted) {
    if (!isProgram(wanted)) throw new Error(`${wanted} is no program that can be started`)
    return wanted
  }
  const found = BROWSERS.flatMap((name) => folders.map((f) => path.join(f, name))).find(isProgram)
  if (!found) throw new Error(`no browser of the Chromium family found: none of ${BROWSERS.join(', ')} is in PATH. Name one with --browser <path>`)
  return found
}

// The browser puts a socket into its temporary folder, and the path of a socket may have 107 bytes. It dies of a longer one.
const SOCKET = '/org.chromium.Chromium.XXXXXX/SingletonSocket', LONGEST_SOCKET = 107

export function checkFolder(folder) {
  const long = Buffer.byteLength(folder + SOCKET) - LONGEST_SOCKET
  if (long > 0) throw new Error(`the path of the temporary folder ${folder} is too long for the browser (${long} more than fits). Name a shorter one: TMPDIR=/tmp node docs/pictures.mjs`)
}

// An empty profile, nothing from the net, and drawing by the processor alone. Two of them make a picture the same in each run:
// the factor from the start, or the lines of text stand a pixel higher in some runs; and no drawing of parts, or the edge of
// what changed last keeps a shade of what was there before.
const flags = (folder, factor) => [
  '--headless=new', '--remote-debugging-pipe', `--user-data-dir=${path.join(folder, 'profile')}`,
  '--no-first-run', '--no-default-browser-check', '--disable-background-networking', '--disable-component-update', '--disable-sync',
  '--disable-extensions', '--disable-breakpad', '--password-store=basic', '--no-proxy-server',
  '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1',
  '--disable-gpu', '--hide-scrollbars', '--force-color-profile=srgb', '--lang=en-US',
  `--force-device-scale-factor=${factor}`, '--disable-partial-raster',
]

// Starts the browser, with `factor` pixels of a picture for each of the page; the pipe is ready when it has answered once.
export async function openBrowser(started, program, factor) {
  const child = started.start('the browser', program, flags(started.folder, factor), { stays: true, env: started.home(), stdio: ['pipe', 'pipe'] })
  // Nobody reads what it says, but it must be able to say it.
  child.stdout.resume()
  const pipe = new Pipe(child.stdio[3], child.stdio[4], child.why)
  await within(TO_START, 'the start of the browser', pipe.send('Browser.getVersion'))
  return pipe
}

// JSON messages, each ended by a zero byte. `to` and `from` are streams; `hear` gets what the browser says of itself.
// `why` turns the news that a stream ended into its reason: the pipe breaks before one hears that the browser is gone.
export class Pipe {
  constructor(to, from, why = (silent) => silent) {
    Object.assign(this, { to, last: 0, asked: new Map(), hear: () => {}, pieces: [], bytes: 0, closed: null })
    from.on('data', (piece) => this.take(piece))
    for (const stream of [to, from]) {
      stream.on('error', async (e) => this.close(await why(`the pipe to the browser broke: ${e.message}`)))
      stream.on('close', async () => this.close(await why('the browser closed its pipe')))
    }
  }

  // The answer to a command, or its error. `session` names the page that it is for.
  send(method, params = {}, session = undefined) {
    if (this.closed) return Promise.reject(new Error(this.closed))
    const id = ++this.last
    const answer = new Promise((done, fail) => { this.asked.set(id, { done, fail, method }) })
    this.to.write(JSON.stringify({ id, method, params, sessionId: session }) + '\0')
    return within(TO_ANSWER, `the browser's answer to ${method}`, answer).finally(() => this.asked.delete(id))
  }

  take(piece) {
    let from = 0
    for (let end = piece.indexOf(0); end >= 0; end = piece.indexOf(0, from)) {
      const text = Buffer.concat([...this.pieces, piece.subarray(from, end)]).toString('utf8')
      Object.assign(this, { pieces: [], bytes: 0 })
      from = end + 1
      this.read(text)
    }
    const rest = piece.subarray(from)
    this.pieces.push(rest)
    this.bytes += rest.length
    if (this.bytes > LONGEST) this.close('the browser sent a message without an end')
  }

  read(text) {
    let message
    try {
      message = JSON.parse(text)
    } catch (e) {
      return this.close(`the browser sent what is no message: ${JSON.stringify(text.slice(0, 80))}`)
    }
    const asked = this.asked.get(message.id)
    if (message.id === undefined) this.hear(message)
    else if (asked && message.error) asked.fail(new Error(`the browser refuses ${asked.method}: ${message.error.message}`))
    else if (asked) asked.done(message.result)
  }

  close(why) {
    this.closed ||= why
    Object.assign(this, { pieces: [], bytes: 0 })
    for (const { fail } of this.asked.values()) fail(new Error(this.closed))
  }
}
