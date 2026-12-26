import assert from 'node:assert/strict'
import test from 'node:test'
import { fixture, load, read, scripts } from './common.mjs'

const WV = load()
const { en, de } = WV.words
const plain = (keys) => [...keys].sort()

// Keys the scripts put together from a family and a name.
const FAMILIES = {
  'size.': ['small', 'lean', 'full'],
  'status.': ['running', 'completed', 'stopped', 'killed', 'failed'],
  'phase.': ['scout', 'build', 'check', 'fix', 'integrate', 'post'],
  'role.': ['scout', 'build', 'check', 'fix', 'second', 'scope', 'branch', 'integrate'],
  'lens.': ['correctness', 'safety', 'tests', 'upkeep', 'all', 'wiring', 'integration', 'post'],
  'state.': Object.keys(WV.STATES),
  'lock.': ['held', 'free', 'unknown'],
  'machine.': ['apps', 'apps.sub', 'devices', 'devices.sub'],
  'kind.': Object.keys(WV.KINDS).filter((k) => k !== 'other'),
  'severity.': ['high', 'medium', 'low'],
  'verdict.': ['fixed', 'rejected', 'later', 'none'],
  'outcome.': ['ok', 'failed', 'ignored'],
  'panel.': ['report', 'context', 'history'],
  'tests.': ['all', 'red', 'was'],
  'tests.head.': ['outcome', 'test', 'crate', 'latest', 'runs', 'reds'],
  'changes.sort.': ['folder', 'name', 'lines', 'time', 'who'],
  'notes.about.': ['spec', 'open', 'try', 'rules', 'wave'],
  'notes.filter.': ['all', 'fixed', 'open', 'unbuilt'],
  'notes.group.': ['next', 'later'],
  'notes.state.': ['new', 'works', 'fails'],
  'set.why.': ['agent', 'file', 'broken', 'other'],
  'set.': ['machine', 'project', 'memory_gb', 'slots', 'reserve_gb', 'size', 'scout_model', 'jobs', 'min_free_gb', 'precheck', 'gate_a', 'gate_b', 'devices', 'programs'],
  'region.': ['knowledge', 'desk', 'lanes', 'machines', 'join', 'gate', 'main', 'back', 'loop'],
}

function used() {
  const keys = new Set(fixture('keys.json'))
  const text = [read('index.html'), ...scripts.map(read)].join('\n')
  // A quoted `family.name` whose family the dictionaries know.
  const families = new Set(Object.keys(en).map((k) => k.split('.')[0]))
  for (const [, key] of text.matchAll(/['"]([a-z_]+(?:\.[A-Za-z0-9_]+)+)['"]/g)) {
    if (families.has(key.split('.')[0]) && !key.endsWith('.js')) keys.add(key)
  }
  for (const [family, names] of Object.entries(FAMILIES)) for (const n of names) keys.add(family + n)
  // The parts of the board: a word and the line below it, or what the panel tells about a bank.
  for (const [k] of WV.BANKS) keys.add('bank.' + k).add(`bank.${k}.about`)
  for (const p of WV.layout([], null, { devices: [], gate_b: true, release: true }, true).parts.values()) {
    if (p.word) keys.add(p.word)
    if (p.word && p.note == null) keys.add(p.word + '.sub')
  }
  return keys
}

test('both languages have the same keys', () => {
  assert.deepEqual(plain(Object.keys(de)), plain(Object.keys(en)))
})

test('both languages fill in the same values', () => {
  const values = (s) => plain(new Set([...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))).join()
  for (const key of Object.keys(en)) assert.equal(values(de[key]), values(en[key]), key)
})

test('every phrase says something', () => {
  for (const [lang, words] of Object.entries(WV.words)) {
    for (const [key, text] of Object.entries(words)) assert.ok(text.trim(), `${lang} ${key} is empty`)
  }
})

test('every key that is used exists', () => {
  const missing = [...used()].filter((k) => !(k in en))
  assert.deepEqual(missing, [])
})

test('no phrase is left over', () => {
  const keys = used()
  const left = Object.keys(en).filter((k) => !keys.has(k) && !keys.has(k.replace(/\.one$/, '')))
  assert.deepEqual(left, [])
})

test('the page and the scripts hold no words of their own', () => {
  const html = read('index.html').replace(/<title>.*?<\/title>/, '').replace(/<[^>]*>/g, '\n')
  const words = html.split('\n').map((s) => s.trim()).filter((s) => /[A-Za-z]{2}/.test(s))
  assert.deepEqual(words, ['Wave Factory Viewer', 'EN', 'DE'])
})

test('a count of one has its own phrase, and values are put in', () => {
  WV.lang = 'en'
  assert.equal(WV.t('out.findings', { n: 1 }), '1 finding')
  assert.equal(WV.t('out.findings', { n: 2 }), '2 findings')
  assert.equal(WV.say({ key: 'act.waits_for', args: { job: { key: 'act.test', args: { what: 'store' } } } }), 'waits: tests store')
  assert.equal(WV.big(1234567), '1.2 M')
  assert.equal(WV.span(3725000), '1 h 2 min')
  WV.lang = 'de'
  assert.equal(WV.t('out.findings', { n: 1 }), '1 Befund')
  assert.equal(WV.big(1234567), '1,2 Mio.')
  assert.equal(WV.t('no.such.key'), 'no.such.key')
})
