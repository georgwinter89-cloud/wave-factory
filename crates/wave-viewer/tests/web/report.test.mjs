// An agent's report, in the side panel and large.
import assert from 'node:assert/strict'
import test from 'node:test'
import { FOUND, reports } from './answers.mjs'
import { reply, settle } from './browser.mjs'
import { wave } from './common.mjs'
import { serve } from './served.mjs'

// The report's elements for an answer, and what they say.
const drawn = async (answer, c = {}) => {
  const p = await serve()
  const root = p.get('WV.el')('div', {}, ...p.get('WV.report')(answer, { id: 'a0', key: 'r', whole: true, ...c }))
  return { p, root, text: root.textContent }
}
const has = (text, ...words) => { for (const w of words) assert.ok(text.includes(w), `${w} in: ${text}`) }

test('a builder’s report has every part, and what is empty but matters says so', async () => {
  const { text, root, p } = await drawn(reports.build)
  has(text, 'The parser reads lists in lists.', 'cargo test -p core', '48 green', '40 before, 48 after', '0 warnings', 'watch::waits',
    'timed out', 'load', 'How deep may lists go?', 'HT', 'render.rs', 'use ListItem.level', 'Numbered lists with a start.', 'nested.rs', '5d20be7c5d20')
  has(p.find(root, { text: 'Cargo.toml (shared)' }).textContent, 'Cargo.toml')
  assert.ok(!text.includes('not finished'))
  const bare = await drawn({ ...reports.build, data: { ...reports.build.data, reds: [], for_owner: [], for_lanes: [], later: [], done: false } })
  has(bare.text, 'not finished', 'Red testsNone.', 'Questions for youNone.')
  assert.ok(!bare.text.includes('Requests to other lanes') && !bare.text.includes('Left for later'))
})

test('a fixer’s report shows each finding with its verdict beside it', async () => {
  const { root, p, text } = await drawn(reports.fix)
  const cards = [...p.all(root, { cls: 'card' })].slice(0, 3).map((c) => c.textContent)
  has(cards[0], 'serious', 'A tab counts as one character.', 'Jump to the next stop.', 'fixed', 'It jumps now.')
  has(cards[1], 'medium', 'An empty child has no test.', 'no answer')
  has(cards[2], 'small', 'rejected', 'The name stands in the contracts.')
  has(text, 'Two fixed, one rejected.')
  // A fixer whose findings nobody can show any more still has its verdicts.
  has((await drawn({ ...reports.fix, findings_for: null })).text, 'Finding 1', 'It jumps now.', 'Finding 3')
})

test('checkers, scouts, the table of files and the branch each have their form', async () => {
  has((await drawn(reports.find)).text, 'Findings', 'serious', 'A tab counts as one character.')
  has((await drawn({ ...reports.find, data: { findings: [] } })).text, 'nothing found')
  const map = await drawn(reports.map)
  assert.equal(map.p.find(map.root, { text: 'The parser' }).tagName, 'H2', 'a map is written in Markdown')
  has((await drawn(reports.map, { whole: false })).text, '# The parser')
  has((await drawn(reports.scope)).text, 'PA', 'src/b.rs', 'no such branch')
  has((await drawn(reports.branch)).text, 'Commit c09aa41c09aa', 'src/a.rs', 'earlier run')
})

test('an answer of another shape is shown as it came', async () => {
  has((await drawn({ kind: 'other', earlier: false, data: { weather: ['rain'] }, findings_for: null })).text, 'Answer', 'weather', 'rain')
  has((await drawn({ kind: 'other', earlier: false, data: 'just words', findings_for: null })).text, 'just words')
  // A kind that only a later server knows, and names that every object has.
  for (const kind of ['novel', 'toString', '__proto__']) has((await drawn({ kind, earlier: false, data: { weather: 'rain' }, findings_for: null })).text, 'Answer', 'rain')
  const odd = {
    summary: 's', files: [null, 3, { a: 1 }], shared_files: 'x', tests: [null, 'ran'], reds: [null, { test: 5 }], for_lanes: [null, 'x'],
    for_owner: [{ q: 1 }], later: {}, warnings: null, verdicts: [null, 'x', { n: 'one', verdict: 'maybe', reason: 4 }], head: 5,
  }
  for (const kind of ['build', 'fix']) has((await drawn({ kind, earlier: false, data: odd, findings_for: [null, 'text', {}] })).text, 'Summarys')
})

test('a report that breaks its server’s promise stops neither the panel nor the board', async () => {
  const p = await serve({ say: { '/api/report': () => ({ kind: 'find', earlier: false, data: null, findings_for: null }) } })
  const errors = []
  p.onError = (e) => errors.push(e)
  p.get("setFocus({ type: 'agent', id: 'a1' })")
  await settle()
  await settle()
  assert.match(p.text('panel'), /This cannot be shown/)
  p.frames(30)
  assert.equal(errors.length, 1, 'the console hears of it once')
  p.get("setFocus({ type: 'part', id: 'owner' })")
  assert.match(p.text('panel'), /^The owner|^Owner/)
  p.frames(3)
})

test('a report with HTML in it stays text', async () => {
  const bad = '<script>alert(1)</script>'
  const { root, p, text } = await drawn({ ...reports.fix, findings_for: [{ ...FOUND[0], problem: bad }], data: { ...reports.fix.data, summary: bad } })
  assert.equal(text.split(bad).length, 3)
  assert.ok([...p.all(root, {})].every((e) => e.tagName !== 'SCRIPT'))
})

test('a long text is folded in the panel and whole in the large view', async () => {
  const summary = Array.from({ length: 30 }, (_, i) => 'line ' + i).join('\n')
  const p = await serve({ say: { '/api/report': () => ({ ...reports.build, data: { ...reports.build.data, summary } }) } })
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  await settle()
  await settle()
  assert.ok(p.text('panel').includes('line 3') && !p.text('panel').includes('line 4'))
  await p.click(p.find(p.$('panel'), { text: 'more' }))
  assert.ok(p.text('panel').includes('line 29'))
  await p.click(p.find(p.$('panel'), { text: 'less' }))
  assert.ok(!p.text('panel').includes('line 29'))
  await p.click(p.find(p.$('panel'), { text: 'Open the report large' }))
  assert.ok(p.text().includes('line 29'))
  assert.equal(p.$('large-title').textContent, 'Builder PA')
  assert.equal(p.address(), '#replay=wf_1&open=report&agent=a0')
})

test('a finished agent’s panel begins with its report, a working one’s with its steps', async () => {
  const p = await serve()
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  await settle()
  await settle()
  assert.ok(p.text('panel').includes('The parser reads lists in lists.'))
  await p.click(p.find(p.$('panel'), { text: 'Steps' }))
  assert.ok(p.text('panel').includes('Model') && !p.text('panel').includes('The parser reads'))
  p.get('seek(1500)')
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  assert.ok(p.text('panel').includes('Model'), 'at this moment it is not done')
  await p.click(p.find(p.$('panel'), { text: 'Report' }))
  assert.ok(p.text('panel').includes('still working'))
})

test('a checker’s findings show what the fixer made of them', async () => {
  const p = await serve({ say: { '/api/report': (q) => (q.get('id') === 'a2' ? { ...reports.fix, findings_for: [{ n: 1, lens: 'all', ...FOUND[0] }] } : reports.find) } })
  await p.show({ view: 'report', agent: 'a1' })
  has(p.text(), 'A tab counts as one character.', 'fixed', 'It jumps now.')
})

test('the answer to a finding names its fixer, and a click leads to them', async () => {
  const answered = (over) => ({ ...reports.fix, findings_for: [{ n: 1, lens: 'all', ...FOUND[0] }], ...over })
  let fixer = () => answered()
  const p = await serve({ say: { '/api/report': (q) => (q.get('id') === 'a2' ? fixer() : reports.find) } })
  const answer = (at) => p.find(p.$(at), { cls: 'ans' })
  await p.show({ view: 'report', agent: 'a1' })
  const name = p.find(answer('large-body'), { text: 'Fixer PA' })
  assert.equal(name.style.cssText, 'color:' + p.get("WV.roleColor('fix')"))
  await p.click(name)
  assert.deepEqual([p.isOpen(), p.get('A.focus.id')], [false, 'a2'])
  await settle()
  // Its own report shows by its place who speaks.
  has(p.text('panel'), 'Two fixed, one rejected.')
  assert.equal(answer('panel').textContent, 'fixedIt jumps now.')
  // The same in the side panel.
  p.get("setFocus({ type: 'agent', id: 'a1' })")
  await settle()
  await settle()
  assert.equal(answer('panel').textContent, 'fixedFixer PAIt jumps now.')
  // It is done and left this finding without an answer, or knows nothing of it: nobody is named.
  for (const [over, says] of [[{ data: { ...reports.fix.data, verdicts: [] } }, 'no answer'], [{ findings_for: [] }, null]]) {
    fixer = () => answered(over)
    await p.show({ view: 'tests' })
    await p.show({ view: 'report', agent: 'a1' })
    const said = answer('large-body')
    assert.equal(said ? said.textContent : null, says)
  }
})

test('while no fixer has answered, a finding stands alone', async () => {
  const { run, agents } = wave({ size: 'small', lanes: 1 })
  agents.find((a) => a.role === 'fix').state = 'running'
  const p = await serve({ live: true, say: { '/api/report': () => reports.find } })
  p.streams[0].say('snapshot', { run, agents, events: [], locks: [], skipped: 0, notes: [], machine: null })
  await p.show({ view: 'report', agent: 'a1' })
  has(p.text(), 'A tab counts as one character.')
  assert.ok(!p.find(p.$('large-body'), { cls: 'ans' }) && !p.text().includes('Fixer'))
})

test('no report, an error and a lost server are said, and can be asked again', async () => {
  let says = () => reply(404)
  const p = await serve({ say: { '/api/report': (q) => says(q) } })
  await p.show({ view: 'report', agent: 'a0' })
  has(p.text(), 'This agent gave no report.')
  await p.show({ view: 'tests' })
  says = () => reply(500, { error: 'x' })
  await p.show({ view: 'report', agent: 'a0' })
  has(p.text(), 'error 500')
  says = () => { throw new Error('gone') }
  await p.click(p.find(p.$('large-body'), { text: 'Try again' }))
  has(p.text(), 'does not answer')
  says = () => reports.build
  await p.click(p.find(p.$('large-body'), { text: 'Try again' }))
  has(p.text(), 'The parser reads lists in lists.')
  await p.show({ view: 'report', agent: 'nobody' })
  has(p.text(), 'no such agent')
})

test('live, a report is asked for once, and again when the agent’s state changes', async () => {
  const p = await serve({ live: true, over: { agent: { state: 'running' } } })
  p.get("setFocus({ type: 'agent', id: 'a0' })")
  await p.click(p.find(p.$('panel'), { text: 'Report' }))
  assert.equal(p.count('/api/report'), 0, 'nothing is asked while there is nothing')
  const say = (over) => p.streams[0].say('agents', p.agents.map((a) => (a.id === 'a0' ? { ...a, ...over } : a)))
  say({ state: 'done', end: 3000 })
  for (let i = 0; i < 5; i++) { p.frames(10); await settle() }
  assert.equal(p.count('/api/report'), 1)
  assert.ok(p.text('panel').includes('The parser reads'))
  say({ state: 'done', end: 4000 })
  p.frames(10)
  await settle()
  assert.equal(p.count('/api/report'), 2)
})

test('a finding gets the verdict of its own lane, of the last fixer done, and of its lens', async () => {
  const { run, agents } = wave({ size: 'full', lanes: 2 })
  const of = (lane, role, lens = '') => agents.find((a) => a.lane === lane && a.role === role && a.lens === lens && !a.post)
  const first = of('PA', 'fix')
  // Started again and done, and once more and cut off; the other lane's fixer began last of all.
  const again = { ...first, id: 'again', start: first.start + 500 }, lost = { ...first, id: 'lost', start: first.start + 600, state: 'lost' }
  of('HT', 'fix').start = first.start + 700
  // The list need not have them in the order in which they began.
  agents.unshift(again)
  agents.push(lost)
  const after = agents.find((a) => a.lane === 'IN' && a.role === 'fix' && a.post)
  const says = (reason) => ({ kind: 'fix', earlier: false, findings_for: [{ n: 1, lens: 'safety', ...FOUND[0] }, { n: 2, lens: 'tests', ...FOUND[0] }],
    data: { ...reports.fix.data, verdicts: [{ n: 1, verdict: 'fixed', reason: reason + ' safety' }, { n: 2, verdict: 'rejected', reason: reason + ' tests' }] } })
  const fixers = { [first.id]: 'too early', again: 'the right one', lost: 'cut off', [of('HT', 'fix').id]: 'the other lane', [of('IN', 'fix').id]: 'the first round', [after.id]: 'the last round' }
  const p = await serve({ say: {
    '/api/replay': () => ({ run, agents, events: [], from: 1000, to: 5000, skipped: 0, notes: [] }),
    '/api/report': (q) => (fixers[q.get('id')] ? says(fixers[q.get('id')]) : reports.find),
  } })
  const verdict = async (lane, lens) => { await p.show({ view: 'report', agent: of(lane, 'check', lens).id }); return p.find(p.$('large-body'), { cls: 'ans' }).textContent }
  assert.equal(await verdict('PA', 'tests'), 'rejectedFixer PAthe right one tests')
  assert.equal(await verdict('PA', 'safety'), 'fixedFixer PAthe right one safety')
  assert.equal(await verdict('HT', 'tests'), 'rejectedFixer HTthe other lane tests')
  // The integrator's lane is checked in two rounds.
  assert.equal(await verdict('IN', 'tests'), 'rejectedFixer · joined workthe first round tests')
})

test('a second look’s finding is answered by the last fixer, a checker’s still by the first', async () => {
  // What a last fixer says of itself beside its verdicts; and none.
  const ends = { done: {}, unfinished: { done: false }, 'no commit': { head: 'my branch' }, 'no head': { head: '' } }
  for (const has of [...Object.keys(ends), '']) {
    const { run, agents } = wave({ size: 'full', lanes: 1 })
    const of = (lane, role, post = false) => agents.find((a) => a.lane === lane && a.role === role && a.post === post && (!a.lens || a.lens === 'tests' || a.lens === 'wiring'))
    const first = of('PA', 'fix')
    // It began after everybody else in the lane.
    if (has) agents.push({ ...first, id: 'last', label: 'fix PA last', last_fixer: true, start: first.start + 900, end: first.end + 900 })
    const says = (reason, end) => ({ kind: 'fix', earlier: false, findings_for: [{ n: 1, lens: 'tests', ...FOUND[0] }, { n: 2, lens: 'wiring', ...FOUND[0] }],
      data: { ...reports.fix.data, done: true, ...end, verdicts: [{ n: 1, verdict: 'fixed', reason }, { n: 2, verdict: 'fixed', reason }] } })
    const p = await serve({ say: {
      '/api/replay': () => ({ run, agents, events: [], from: 1000, to: 5000, skipped: 0, notes: [] }),
      '/api/report': (q) => (q.get('id') === 'last' ? says('by the last one', ends[has]) : agents.find((a) => a.id === q.get('id')).role === 'fix' ? says('by the first one', { done: false }) : reports.find),
    } })
    const answer = async (agent) => { await p.show({ view: 'report', agent: agent.id }); const said = p.find(p.$('large-body'), { cls: 'ans' }); return said ? said.textContent : null }
    // A lane whose first fixer is not done is not done itself, and its verdicts are shown as it gave them.
    assert.match(await answer(of('PA', 'check')), /^fixed.*by the first one$/)
    if (has === 'done') assert.match(await answer(of('PA', 'second')), /^fixed.*by the last one$/)
    // The workflow leaves its commits behind, so nothing is repaired, whatever it says.
    else if (has) assert.match(await answer(of('PA', 'second')), /^later.*its answer does not count\.$/)
    else assert.equal(await answer(of('PA', 'second')), null)
    // Nobody answers a second look at the joined work.
    assert.match(await answer(of('IN', 'check', true)), /by the first one$/)
    for (const post of [false, true]) assert.equal(await answer(of('IN', 'second', post)), null)
  }
})
