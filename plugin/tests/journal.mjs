// Prints what a full wave of three lanes leaves in its journal, a line for each agent that starts and each that answers.
// The program's tests cut it at every point: node plugin/tests/journal.mjs
import { BUSY, argsOf, run } from './harness.mjs'

const { journal } = await run(argsOf('full'), BUSY)
// As the tool writes it: the label stands at the start alone, and an id ties the answer to it.
const ids = new Map(journal.map(({ label }, i) => [label, 'a' + i]))
for (const { type, label, answer } of journal) {
  const agentId = ids.get(label)
  console.log(JSON.stringify(type === 'started' ? { type, agentId, label } : type === 'result' ? { type, agentId, result: answer } : { type, agentId }))
}
