// Takes the pictures of the documents anew from the invented wave: node docs/pictures.mjs [<name>...]
//   --to <folder>     writes there instead of docs/images
//   --browser <path>  a browser of the Chromium family; without it, one of the usual names in PATH
//   --list            prints the names, and starts nothing
// It needs Node 20, cargo and such a browser, and nothing else. All pictures are taken before the first old one is replaced.
import fs from 'node:fs'
import path from 'node:path'
import { constants } from 'node:os'
import { fileURLToPath } from 'node:url'
import { Started } from './pictures/started.mjs'
import { build, serve } from './pictures/viewer.mjs'
import { checkFolder, findBrowser, openBrowser } from './pictures/browser.mjs'
import { take } from './pictures/page.mjs'

// `window`: its size in the page's pixels; the file has `FACTOR` times as many. `part`: what is cut out of it, else the whole.
// `at`: the replay's moment, in seconds after the wave's start; `open`: the rest of the address. `there`: what the page must
// have before it goes on. `steps`: what is then done in it, each with its own sign. `play`: the replay runs until the clock at
// the foot shows `to`. The functions run in the page, where its names (`A`, `setFocus`) are known, and in no other place.
// When the invented wave gets another course, the moments move: then a sign is missing, and the error names it.
export const FACTOR = 1.5
const SHEET = '#large-sheet'
// With an odd height the sheet ends in the middle of a pixel of the picture, which gives the sizes that the files have.
const WIDE = [1600, 899]
// A moment shortly after the wave's end: before it, the pages say that they show what is still to come.
const ENDED = 3782

export const PICTURES = [
  {
    // In the middle of the joining: four checkers have just read the same file. Played from a little before, because only a
    // replay that runs has balls.
    name: 'viewer', window: [1600, 1000], size: [2400, 1500], lang: 'en', at: 3276, there: () => $('legend-box').open,
    play: { to: '10:04:03', there: () => A.balls.list.length > 0 && $('st-agents').textContent.startsWith('4 working') },
  },
  {
    name: 'report', window: [1600, 900], size: [2400, 1350], lang: 'en', at: ENDED, there: () => A.board.t >= A.board.run.end,
    steps: [{
      // The report of the fixer, seen from as far as a click on its lane goes, not as near as one on the agent.
      act: () => {
        $('legend-box').open = false
        setFocus({ type: 'rack', id: 'rack:PA' })
        const lane = WV.view.to
        setFocus({ type: 'agent', id: [...A.board.agents.values()].find((a) => a.label === 'fix PA').id })
        zoomTo(lane, true)
      },
      there: () => $('panel').textContent.includes('Findings and what became of them') && !$('legend-box').open,
    }],
  },
  {
    name: 'changes', window: WIDE, part: SHEET, size: [2010, 1149], lang: 'en', at: ENDED, open: { open: 'changes', file: 'crates/inkwell-core/src/lists.rs' },
    there: () => document.querySelectorAll('#large-body .change').length > 1,
  },
  {
    name: 'tests', window: [1600, 859], part: SHEET, size: [2010, 1089], lang: 'en', at: ENDED, open: { open: 'tests' },
    there: () => !!document.querySelector('#large-body .rows .test'),
    steps: [
      // The one test that was red once, chosen as a person does it, and then all of them again beside it.
      { act: () => document.querySelector('#large-body [data-k="was"]').click(), there: () => !!document.querySelector('[data-k="inkwell-core|lists|a_table_holds_a_code_block"]') },
      { act: () => document.querySelector('[data-k="inkwell-core|lists|a_table_holds_a_code_block"]').click(), there: () => !!document.querySelector('#large-body .code:not(.hidden) .mine') && !!document.querySelector('[data-k="file.changes"]') },
      { act: () => document.querySelector('#large-body [data-k="all"]').click(), there: () => document.querySelector('#large-body [data-k="all"]').classList.contains('on') },
    ],
  },
  {
    name: 'spec', window: WIDE, part: SHEET, size: [2010, 1149], lang: 'en', at: ENDED, open: { open: 'doc', key: 'spec' },
    there: () => !!document.querySelector('#large-body [data-k="filter:all"].on'),
  },
  {
    name: 'plan', window: WIDE, part: SHEET, size: [2010, 1149], lang: 'en', at: ENDED, open: { open: 'doc', key: 'wave' },
    there: () => !!document.querySelector('#large-body [data-k="wave:open"]'),
    // The wave that waits, below the line that ends the one that runs.
    steps: [{ act: () => document.querySelector('#large-body .main hr').scrollIntoView(), there: () => document.querySelector('#large-body .main').scrollTop > 0 }],
  },
  {
    name: 'settings', window: [1600, 999], part: SHEET, size: [2010, 1299], lang: 'en', at: ENDED, open: { open: 'settings' },
    there: () => document.querySelector('#large-body .lights')?.textContent.includes('1 waiting') && !!document.querySelector('#large-body [data-k="folder"]'),
  },
  {
    // While one of the questions waits for its answer.
    name: 'messages', window: WIDE, part: SHEET, size: [2010, 1149], lang: 'en', at: 1860, open: { open: 'messages' },
    there: () => !!document.querySelector('#large-body .msg.open'),
  },
]

export const IMAGES = fileURLToPath(new URL('./images/', import.meta.url))
const ROOT = fileURLToPath(new URL('../', import.meta.url))
const USAGE = 'usage: node docs/pictures.mjs [--list] [--to <folder>] [--browser <path>] [<name>...]'

// A mistake in what was typed, which ends with 2 as cargo and the programs of this repository do.
class Misuse extends Error {}

export function readArgs(words) {
  const args = { list: false, to: IMAGES, browser: null, names: [] }
  const rest = [...words]
  const value = (flag) => {
    const v = rest.shift()
    if (!v || v.startsWith('--')) throw new Misuse(`${flag} needs a value\n${USAGE}`)
    return v
  }
  while (rest.length) {
    const word = rest.shift()
    if (word === '--list') args.list = true
    else if (word === '--to') args.to = path.resolve(value(word))
    else if (word === '--browser') args.browser = path.resolve(value(word))
    else if (word.startsWith('-')) throw new Misuse(`unknown argument ${word}\n${USAGE}`)
    else args.names.push(word)
  }
  const known = PICTURES.map((p) => p.name)
  const unknown = args.names.filter((n) => !known.includes(n))
  if (unknown.length) throw new Misuse(`there is no picture ${unknown.join(', ')}; there are ${known.join(', ')}`)
  return args
}

// Puts the pictures in their place, all or none: each is written beside its place first, because only a rename within one
// file system cannot stop half way. Nothing here waits, so no signal comes in between.
function putAll(to, taken) {
  fs.mkdirSync(to, { recursive: true })
  const beside = fs.mkdtempSync(path.join(to, '.new-'))
  try {
    for (const { name, png } of taken) fs.writeFileSync(path.join(beside, name + '.png'), png)
    for (const { name } of taken) fs.renameSync(path.join(beside, name + '.png'), path.join(to, name + '.png'))
  } finally {
    fs.rmSync(beside, { recursive: true, force: true })
  }
}

async function takeAll(args, started) {
  const chosen = PICTURES.filter((p) => !args.names.length || args.names.includes(p.name))
  // Before the build, which takes its time.
  const browser = findBrowser(args.browser)
  checkFolder(started.folder)
  const program = await build(started, ROOT)
  const address = await serve(started, program)
  const pipe = await openBrowser(started, browser, FACTOR)
  const taken = []
  for (const picture of chosen) {
    try {
      taken.push({ name: picture.name, png: await take(pipe, address, picture, FACTOR) })
    } catch (e) {
      throw new Error(`the picture ${picture.name}: ${e.message}`)
    }
    console.log(`took ${picture.name}`)
  }
  return taken
}

async function main() {
  const args = readArgs(process.argv.slice(2))
  if (args.list) return console.log(PICTURES.map((p) => p.name).join('\n'))
  let stop, why = null
  const stopped = new Promise((_, reject) => { stop = (e) => { why ||= e; reject(e) } })
  // They stay while everything is ended: a second Ctrl+C must not leave the browser behind.
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
    process.on(signal, () => stop(Object.assign(new Error(`stopped by ${signal}`), { code: 128 + constants.signals[signal] })))
  }
  // A mistake in this script itself leaves nothing behind either.
  process.on('uncaughtException', stop)
  const started = new Started()
  let taken
  try {
    taken = await Promise.race([takeAll(args, started), started.broken, stopped])
  } finally {
    await started.end()
  }
  // Whoever stops it while all is being ended still wants no picture replaced. A signal that came during the last step is
  // heard in the next turn.
  await new Promise((done) => setImmediate(done))
  if (why) throw why
  putAll(args.to, taken)
  console.log(`${taken.length} written to ${args.to}`)
}

// Whoever imports the list starts nothing.
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().then(() => process.exit(0), (e) => {
    console.error(`pictures: ${e.message}`)
    process.exit(e instanceof Misuse ? 2 : Number.isInteger(e.code) ? e.code : 1)
  })
}
