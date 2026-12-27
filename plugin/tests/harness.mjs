// Runs workflows/wave.js against fake agents, without Claude Code: the script is the body of an async function, and the
// names it is called with are what the Workflow tool hands it.
import fs from 'node:fs'
import vm from 'node:vm'
import { isDeepStrictEqual as same } from 'node:util'

let failed = 0
export const check = (name, ok, got) => {
  console.log((ok ? 'ok   ' : 'FAIL ') + name + (ok ? '' : '\n     got ' + JSON.stringify(got)))
  if (!ok) failed++
}
export const equal = (name, got, want) => check(name, same(got, want), { got, want })
export const failures = () => failed

const file = name => fs.readFileSync(new URL(name, import.meta.url), 'utf8')
export const source = file('../workflows/wave.js')
export const sample = () => JSON.parse(file('./args-sample.json'))
export const deskFiles = JSON.parse(file('./desk-files.json'))

// The Workflow tool gives a script the language's own built-ins and nothing of Node, no clock and no randomness.
export const newContext = () => {
  const context = vm.createContext({})
  vm.runInContext(`{
    const no = name => () => { throw new Error(name + ' does not exist in a workflow') }
    Date.now = no('Date.now')
    Math.random = no('Math.random')
    globalThis.Date = new Proxy(Date, { construct: (D, a) => a.length ? new D(...a) : no('new Date()')(), apply: no('Date()') })
    delete globalThis.console
  }`, context)
  return context
}
const NAMES = 'args, agent, parallel, pipeline, log, phase, workflow, budget'
export const compile = (text, filename) => new vm.Script(`(async (${NAMES}) => {${text.replace(/^export const meta/, 'const meta')}\n})`, { filename })
const theScript = compile(source, 'wave.js')

// What is wrong with an answer, held against the schema its agent was given. The real tool lets no other answer through.
export const misfits = (value, schema, at = 'answer') => {
  const type = Array.isArray(value) ? 'array' : value === null ? 'null' : Number.isInteger(value) ? 'integer' : typeof value
  if (type !== schema.type) return [`${at} is ${type}, not ${schema.type}`]
  if (schema.enum && !schema.enum.includes(value)) return [`${at} is ${JSON.stringify(value)}, not one of ${schema.enum}`]
  if (type === 'array') return value.flatMap((v, i) => misfits(v, schema.items, `${at}[${i}]`))
  if (type !== 'object') return []
  return [
    ...schema.required.filter(k => !(k in value)).map(k => `${at}.${k} is missing`),
    ...Object.keys(value).flatMap(k => k in schema.properties ? misfits(value[k], schema.properties[k], `${at}.${k}`) : [`${at}.${k} is not in the schema`]),
  ]
}

// A property a schema does not require, the real tool would let an agent leave out.
const optional = (schema, at = 'answer') => [
  ...Object.keys(schema.properties || {}).filter(k => !schema.required.includes(k)).map(k => `${at}.${k}`),
  ...Object.entries(schema.properties || {}).flatMap(([k, s]) => optional(s, `${at}.${k}`)),
  ...(schema.items ? optional(schema.items, at + '[]') : []),
]

// The three sizes, made from the one full example.
export const argsOf = size => {
  const a = { ...sample(), size }
  return size === 'small' ? { ...a, lanes: [a.lanes[0]], integrator: null } : a
}

// Heads must look like commits: one letter and one number tell who made it.
export const commit = n => n.toString(16).padStart(40, '0')
export const HEAD = { 'build PA': commit(0xa1), 'fix PA': commit(0xa2), 'fix PA last': commit(0xa3), 'build FE': commit(0xb1), 'fix FE': commit(0xb2), 'fix FE last': commit(0xb3),
  'build RE': commit(0xc1), 'fix RE': commit(0xc2), 'fix RE last': commit(0xc3),
  'build IN': commit(0xd1), 'fix IN': commit(0xd2), 'fix IN post': commit(0xd3) }

export const report = (label, more = {}) => ({ summary: 'summary of ' + label, files: ['file of ' + label], tests: [{ run: 'cargo test', result: 'ok' }], test_count: 'unchanged',
  warnings: 0, reds: [], for_owner: [], for_lanes: [], shared_files: [], later: [], head: HEAD[label], done: true, ...more })
export const verdicts = (...vs) => vs.map(([n, verdict, reason = 'because']) => ({ n, verdict, reason }))
export const finding = (problem = 'a problem') => ({ severity: 'low', file: 'src/lib.rs', problem, fix: 'a fix' })
export const found = (...problems) => ({ findings: problems.map(finding) })
export const branchAt = (at, more = {}) => ({ commit: at, files: [], error: '', ...more })
// Findings, fixers and second looks everywhere, a last fixer, and readers that are lost once: a run with every kind of label.
export const BUSY = {
  'scout FE': null, 'check PA safety': found('one', 'two'), 'check PA tests': null, 'check PA tests retry': found('three'), 'check FE upkeep': found('four'),
  'fix PA': report('fix PA', { verdicts: verdicts([1, 'fixed'], [2, 'later', 'bigger'], [3, 'fixed']) }), 'second PA tests': found('a case was cut'),
  'check IN correctness': found('five'), 'check IN post wiring': found('never called'), 'branch int/001-parser': branchAt(HEAD['fix IN']),
}

// Every checker of a wave of that size made from the example.
const FOUR = ['correctness', 'safety', 'tests', 'upkeep']
export const checks = size => size === 'full'
  ? [...['PA', 'FE', 'RE', 'IN'].flatMap(id => (id === 'IN' ? FOUR : [...FOUR, 'commonmark']).map(k => `check ${id} ${k}`)), 'check IN post wiring', 'check IN post integration']
  : [...(size === 'small' ? ['PA'] : ['PA', 'FE', 'RE']).map(id => `check ${id} all`), ...(size === 'lean' ? ['check IN post post'] : [])]

export const limit = () => { throw new Error('no more tokens') }

const OWNED_FILE = { PA: 'crates/linkcheck-parser/src/lib.rs', FE: 'crates/linkcheck-fetch/src/lib.rs', RE: 'crates/linkcheck/src/main.rs' }

// The answer of an agent when all goes well and nobody finds anything.
const goodAnswer = (label, prompt, calls) => {
  const [kind, id] = label.split(' ')
  if (kind === 'scout') return { map: 'the map of ' + id }
  if (kind === 'build') return report(label)
  if (kind === 'check' || kind === 'second') return { findings: [] }
  if (kind === 'fix') return report(label, { verdicts: Array.from({ length: 40 }, (_, i) => ({ n: i + 1, verdict: 'fixed', reason: 'done' })) })
  if (kind === 'scope') return { lanes: Object.keys(OWNED_FILE).filter(l => prompt.includes(`- ${l}: \`git`)).map(l => ({ id: l, files: [OWNED_FILE[l]], error: '' })), allowed: [], allowed_error: '' }
  if (kind === 'branch') return branchAt(calls.some(c => c.label === 'fix IN') ? HEAD['fix IN'] : HEAD['build IN'])
}

// answers: label -> an answer, null (the agent is lost) or a function that is called for the answer; one that throws is
// a limit that was reached. A label with " retry" is its own label, so an agent can be lost once or twice.
// malformed: the answers may break their schemas, as if the tool had let them through. script: another one than wave.js.
export const run = async (args, answers = {}, { malformed = false, script = theScript } = {}) => {
  const calls = []
  const logs = []
  // What started and what answered, in the order it happened: the journal of a run.
  const journal = []
  // Collected and thrown at the end: the script itself takes a throwing agent for a lost one.
  const wrong = []
  const agent = async (prompt, opts) => {
    const call = { ...opts, prompt, start: calls.length, ended: null }
    calls.push(call)
    journal.push({ type: 'started', label: opts.label })
    await new Promise(r => setImmediate(r))
    const known = opts.label in answers ? answers[opts.label] : goodAnswer(opts.label.replace(/ retry$/, ''), prompt, calls)
    const answer = typeof known === 'function' ? await known(prompt) : known
    call.ended = calls.length
    journal.push(answer ? { type: 'result', label: opts.label, answer } : { type: 'failed', label: opts.label })
    if (answer === undefined) wrong.push(`${opts.label}: the harness has no fake answer`)
    else if (!opts.schema) wrong.push(`${opts.label}: no schema, so the real answer would be plain text`)
    else if (optional(opts.schema).length) wrong.push(`${opts.label}: the schema does not require ${optional(opts.schema)}`)
    else if (answer !== null && !malformed) wrong.push(...misfits(answer, opts.schema).map(m => `${opts.label}: ${m}`))
    return answer
  }
  // As the real one: a thunk that throws becomes null.
  const parallel = thunks => Promise.all(thunks.map(async t => { try { return await t() } catch { return null } }))
  const never = name => () => { throw new Error('wave.js must not use ' + name) }
  const context = newContext()
  const inside = args === undefined ? undefined : vm.runInContext('JSON.parse', context)(JSON.stringify(args))
  const answer = await script.runInContext(context)(inside, agent, parallel, never('pipeline'), m => logs.push(m), never('phase'), never('workflow'), null)
  if (wrong.length) throw new Error('answers that do not fit:\n' + wrong.join('\n'))
  const out = JSON.parse(JSON.stringify(answer))
  const labels = (start = '') => calls.map(c => c.label).filter(l => l.startsWith(start))
  const get = label => calls.find(c => c.label === label)
  return { out, calls, logs, journal, labels, get, lane: id => out.lanes.find(l => l.id === id) }
}
