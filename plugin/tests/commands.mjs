// Prints every command that agents of a wave are told to type, one JSON line { label, command } each: what stands in
// backticks in their texts. The program's tests pipe args into it and hold each command against the permissions that
// "wave-factory permissions" shows: node plugin/tests/commands.mjs < args.json
import fs from 'node:fs'
import { BUSY, run } from './harness.mjs'

const { calls } = await run(JSON.parse(fs.readFileSync(0, 'utf8')), BUSY)
for (const { label, prompt } of calls) for (const [, command] of prompt.matchAll(/`([^`]+)`/g)) console.log(JSON.stringify({ label, command }))
