// Runs the args on standard input through workflows/wave.js, with fake agents that all do well. The program's tests pipe
// what "wave-factory plan" prints into it: node plugin/tests/accepts.mjs < args.json
// With a file's name it runs that script without args, as the Workflow tool does with the one "wave-factory resume" wrote.
import fs from 'node:fs'
import { compile, run } from './harness.mjs'

const file = process.argv[2]
const { out, calls } = file ? await run(undefined, {}, { script: compile(fs.readFileSync(file, 'utf8'), file) }) : await run(JSON.parse(fs.readFileSync(0, 'utf8')))
if (!out.done) throw new Error('the wave is not done: ' + JSON.stringify(out.open))
console.log(`accepted: ${calls.length} agents: ${calls.map(c => c.label).join(', ')}`)
