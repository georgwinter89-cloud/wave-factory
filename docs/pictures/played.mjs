// What stands in for cargo, the viewer and the browser in pictures.test.mjs: node played.mjs <role> <its arguments>.
// PLAY in the environment says what goes wrong: `cargo` 'fails' or 'silent'; `viewer` the pieces of what it says, `ends` right
// after them; `browser` 'does not start', or 'dies', 'refuses', 'hangs' or 'broken' at the second page; `deaf` to SIGTERM, which
// it only notes; `small`: the picture has another height than asked for.
import fs from 'node:fs'
import path from 'node:path'
import { spawn } from 'node:child_process'
import { playedBrowser } from './playedpage.mjs'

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

function browser() {
  if (play.deaf) process.on('SIGTERM', () => note('asked to end', process.pid))
  if (play.browser === 'does not start') { console.error('error while loading shared libraries: libnss3.so'); process.exit(127) }
  stay()
  const to = fs.createWriteStream(null, { fd: 4 })
  const say = (message) => to.write(JSON.stringify(message) + '\0')
  const answer = playedBrowser(play, say)
  let text = ''
  fs.createReadStream(null, { fd: 3 }).setEncoding('utf8').on('data', async (more) => {
    const messages = (text + more).split('\0')
    text = messages.pop()
    for (const { id, method, params } of messages.map((m) => JSON.parse(m))) {
      try {
        const result = await answer(method, params)
        if (result) say({ id, result })
      } catch (e) {
        say({ id, error: { message: e.message } })
      }
    }
  })
}
