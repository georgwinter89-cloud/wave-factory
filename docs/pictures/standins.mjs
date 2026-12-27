// The computer that pictures.test.mjs runs the script on: a home, a PATH and a temporary folder of its own, and in the PATH
// stand-ins for cargo, the viewer and the browser. Each notes its process number and what it was given. No network, no real
// browser, and nothing of the user.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { spawn } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const SCRIPT = fileURLToPath(new URL('../pictures.mjs', import.meta.url))
const PLAYED = fileURLToPath(new URL('./played.mjs', import.meta.url))
const sh = (word) => `'${word.replaceAll("'", `'\\''`)}'`

export class Computer {
  // `browsers`: under which names there is one; `play`: what the stand-ins do otherwise than usual, see played.mjs.
  constructor({ browsers = ['chromium'], play = {} } = {}) {
    this.top = fs.mkdtempSync(path.join(os.tmpdir(), 'pictures test '))
    for (const name of ['bin', 'home', 'tmp', 'notes', 'images']) {
      this[name] = path.join(this.top, name)
      fs.mkdirSync(this[name])
    }
    this.env = { PATH: this.bin, HOME: this.home, TMPDIR: this.tmp, DBUS_SESSION_BUS_ADDRESS: 'unix:path=/nowhere', PLAY: JSON.stringify({ ...play, notes: this.notes, bin: this.bin }) }
    for (const name of ['cargo', 'wave-viewer']) this.put(name, name)
    for (const name of browsers) this.put(name, 'browser')
  }

  put(name, role) {
    fs.writeFileSync(path.join(this.bin, name), `#!/bin/sh\nexec ${sh(process.execPath)} ${sh(PLAYED)} ${role} "$@"\n`, { mode: 0o755 })
  }

  // Runs the script to its end; `during` gets the process and each piece of its output.
  run(args, during = () => {}) {
    const child = spawn(process.execPath, [SCRIPT, ...args], { env: this.env, cwd: this.top, timeout: 60000, killSignal: 'SIGKILL' })
    const got = { out: '', err: '' }
    child.stdout.setEncoding('utf8').on('data', (text) => { got.out += text; during(child, got.out) })
    child.stderr.setEncoding('utf8').on('data', (text) => { got.err += text })
    return new Promise((done, fail) => {
      child.on('error', fail)
      child.on('close', (code, signal) => done({ ...got, code: signal || code }))
    })
  }

  // What the stand-ins noted, each { role, pid, args, home, desktop }.
  get started() {
    return fs.readdirSync(this.notes).map((f) => JSON.parse(fs.readFileSync(path.join(this.notes, f), 'utf8')))
  }

  // What the run left behind: processes that still live, and files in the temporary folder.
  get left() {
    const lives = (pid) => { try { return process.kill(pid, 0) } catch (e) { if (e.code === 'ESRCH') return false; throw e } }
    return [...this.started.filter((s) => lives(s.pid)).map((s) => s.role), ...fs.readdirSync(this.tmp)]
  }

  remove() {
    for (const { pid } of this.started) try { process.kill(pid, 'SIGKILL') } catch (e) { if (e.code !== 'ESRCH') throw e }
    fs.rmSync(this.top, { recursive: true, force: true })
  }
}
