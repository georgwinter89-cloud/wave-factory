// The viewer with its invented wave, built from this repository and started on a free port.
import { within } from './started.mjs'

// In ms. The first build of all takes minutes, and another cargo may hold the folder.
const TO_BUILD = 15 * 60 * 1000, TO_READ = 5 * 1000, TO_SPEAK = 20 * 1000
// The first line is an address of some thirty characters.
const LONGEST_LINE = 1000

// Builds the viewer and gives the path of the program. cargo says where that is: the folder may be set by the environment.
export async function build(started, root) {
  const child = started.start('cargo', 'cargo', ['build', '--locked', '-p', 'wave-viewer', '--message-format=json-render-diagnostics'], { cwd: root, stderr: 'inherit' })
  let out = ''
  const read = new Promise((done) => { child.stdout.setEncoding('utf8').on('data', (text) => { out += text }).on('end', done) })
  const why = await within(TO_BUILD, 'cargo build', child.over)
  if (why) throw new Error(why)
  // cargo can be gone before its last words are read.
  await within(TO_READ, 'the end of what cargo build says', read)
  const program = builtProgram(out)
  if (!program) throw new Error('cargo build did not say where the program wave-viewer is')
  return program
}

export function builtProgram(out) {
  const made = out.split('\n').filter((line) => line.startsWith('{')).map((line) => JSON.parse(line))
    .filter((m) => m.reason === 'compiler-artifact' && m.target.name === 'wave-viewer' && m.executable)
  return made.length ? made.pop().executable : null
}

// Starts it and gives its address, without a slash at the end.
export async function serve(started, program) {
  const child = started.start('wave-viewer', program, ['--demo', '--port', '0'], { stays: true, env: started.home() })
  // One that ends has said why in another place.
  const line = firstLine(child.stdout).catch(async (e) => { throw new Error(await child.why(e.message)) })
  return addressOf(await within(TO_SPEAK, 'the address of wave-viewer', line))
}

export function addressOf(line) {
  const said = line.match(/^wave-viewer: (http:\/\/127\.0\.0\.1:\d{1,5})\/$/)
  if (!said) throw new Error(`wave-viewer did not say its address, but: ${JSON.stringify(line)}`)
  return said[1]
}

// The first line of a stream, however many pieces it comes in. The stream is read on, or its writer would stop one day.
export const firstLine = (stream) => new Promise((done, fail) => {
  let text = ''
  let found = false
  stream.setEncoding('utf8').on('data', (more) => {
    if (found) return
    text += more
    const end = text.indexOf('\n')
    found = end >= 0 || text.length > LONGEST_LINE
    if (found) done(text.slice(0, end >= 0 ? end : LONGEST_LINE))
  })
  stream.on('end', () => { if (!found) fail(new Error(`it ended before its first line was complete: ${JSON.stringify(text)}`)) })
})
