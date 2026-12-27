// What this run has started and made: programs and one folder. `end` leaves none of it behind.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { spawn } from 'node:child_process'

// In ms: how long a program may take to end by itself, and then to be gone.
const TO_END = 3000, TO_BE_GONE = 5000
// In ms: how long the last words of a program that ended may take, and its end when one has only heard that it is silent.
const TO_READ = 500, TO_HEAR = 2000
// How much of what a program says is kept for the error, in characters.
const SAID = 2000

const pause = (ms, value) => new Promise((done) => setTimeout(done, ms, value))

// `work` or, after `ms`, an error that names what was waited for.
export function within(ms, what, work) {
  let timer
  const late = new Promise((_, reject) => { timer = setTimeout(() => reject(new Error(`${what}: nothing after ${ms / 1000} s`)), ms) })
  return Promise.race([work, late]).finally(() => clearTimeout(timer))
}

export class Started {
  constructor() {
    this.children = []
    this.ending = false
    // Fails as soon as a program that must stay is gone.
    this.broken = new Promise((_, reject) => { this.break = reject })
    this.broken.catch(() => {})
    // A short name: see checkFolder in browser.mjs.
    this.folder = fs.mkdtempSync(path.join(os.tmpdir(), 'wf-pic-'))
  }

  // A home of its own for the viewer and the browser: they find nothing of the user's, neither a profile nor flags nor a way
  // to the desktop.
  home() {
    const env = { ...process.env, HOME: this.folder, TMPDIR: this.folder }
    for (const name of ['CONFIG', 'CACHE', 'DATA', 'STATE']) env[`XDG_${name}_HOME`] = path.join(this.folder, name.toLowerCase())
    for (const name of ['DBUS_SESSION_BUS_ADDRESS', 'XDG_RUNTIME_DIR', 'DISPLAY', 'WAYLAND_DISPLAY']) delete env[name]
    return env
  }

  // Starts a program in a process group of its own, so that its helpers end with it, and Ctrl+C reaches only this script,
  // which ends all in order. `stays`: it may not end before the pictures are taken. `child.over` is what came of
  // it. `child.why(silent)`: why it ended, with the end of what it wrote to its error output, for whoever only notices that it
  // is silent; if it does not end soon, `silent` itself.
  start(name, command, args, { stays = false, stderr = 'pipe', ...options } = {}) {
    // After a signal the work goes on for a moment beside `end`, which would not see what is started now.
    if (this.ending) throw new Error(`${name} is not started: all is being ended`)
    const child = spawn(command, args, { detached: true, ...options, stdio: ['ignore', 'pipe', stderr, ...(options.stdio || [])] })
    let said = ''
    if (child.stderr) child.stderr.setEncoding('utf8').on('data', (text) => { said = (said + text).slice(-SAID) })
    child.over = new Promise((done) => {
      child.on('error', (e) => done(`${name} does not start: ${e.message}`))
      // `close` comes when its output is read to the end, but not while a helper of it still holds the output open.
      const read = new Promise((closed) => { child.on('close', closed) })
      child.on('exit', async (code, signal) => {
        await Promise.race([read, pause(TO_READ)])
        done(code === 0 ? null : `${name} ended with ${signal || code}`)
      })
    })
    const reason = child.over.then((why) => (why || `${name} ended by itself`) + (said.trim() ? `\n${said.trim()}` : ''))
    child.why = (silent) => Promise.race([reason, pause(TO_HEAR, silent)])
    if (stays) reason.then((why) => { if (!this.ending) this.break(new Error(why)) })
    if (child.pid) this.children.push(child)
    return child
  }

  async end() {
    this.ending = true
    const left = (await Promise.all(this.children.map(endGroup))).filter((pid) => pid)
    // The browser writes into its profile until its end.
    fs.rmSync(this.folder, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 })
    if (left.length) throw new Error(`these processes did not end: ${left.join(', ')}`)
  }
}

// Sends a signal to a program and its helpers; whether one of them was still there.
function signal(child, name) {
  try {
    process.kill(-child.pid, name)
    return true
  } catch (e) {
    // macOS refuses the signal when all that is left of the group has ended and nobody has asked for its end yet.
    if (e.code === 'ESRCH' || (e.code === 'EPERM' && process.platform === 'darwin')) return false
    throw e
  }
}

async function gone(child, ms) {
  for (const until = Date.now() + ms; Date.now() < until; await pause(20)) if (!signal(child, 0)) return true
  return !signal(child, 0)
}

// Ends a program with its helpers. The number of one that did not go, else nothing.
async function endGroup(child) {
  if (!signal(child, 'SIGTERM') || await gone(child, TO_END)) return null
  signal(child, 'SIGKILL')
  return await gone(child, TO_BE_GONE) ? null : child.pid
}
