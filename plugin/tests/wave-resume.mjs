// A wave that goes on after a stop (SPEC.md 4.6): the args have, lost and notes. Part of wave-mock.mjs.
import { BUSY, argsOf, check, equal, finding, found, report, run } from './harness.mjs'

const labelsOf = (journal, type) => journal.filter(e => e.type === type).map(e => e.label)
const answersOf = journal => Object.fromEntries(journal.filter(e => e.type === 'result').map(e => [e.label, e.answer]))
const sorted = xs => [...xs].sort()

// ---- Cut at every point: what had finished does not start again, and the end is the same.
for (const size of ['small', 'lean', 'full']) {
  const whole = await run(argsOf(size), BUSY)
  const again = []
  const other = []
  const retold = []
  for (let cut = 0; cut <= whole.journal.length; cut++) {
    const have = answersOf(whole.journal.slice(0, cut))
    const rest = await run({ ...argsOf(size), have }, BUSY)
    again.push(...rest.labels().filter(l => l in have).map(l => [cut, l]))
    retold.push(...rest.calls.filter(c => c.prompt !== whole.get(c.label)?.prompt).map(c => [cut, c.label]))
    if (JSON.stringify(rest.out) !== JSON.stringify(whole.out)) other.push(cut)
    if (cut === whole.journal.length) equal(`${size}: a wave that was cut at its very end starts nobody`, rest.labels(), [])
  }
  equal(`${size}: cut at each of ${whole.journal.length + 1} points, no finished agent starts again`, again, [])
  equal(`${size}: and the result is the same`, other, [])
  equal(`${size}: and whoever starts is told what it was told in the whole run`, retold, [])
}

// ---- What agents that start again are told, and what the others were.
{
  const first = await run(argsOf('full'), BUSY)
  const have = answersOf(first.journal.filter(e => !/^(fix PA|second PA)|RE|IN/.test(e.label)))
  const plain = await run({ ...argsOf('full'), have }, BUSY)
  const noted = await run({ ...argsOf('full'), have, notes: { 'fix PA': 'Read commit abc1234 first.', 'build PA': 'Not needed.' } }, BUSY)
  equal('a note stands at the end of its agent\'s text', noted.get('fix PA').prompt, plain.get('fix PA').prompt + '\n\nA NOTE ABOUT THE EARLIER RUN\nRead commit abc1234 first.')
  equal('and in nobody else\'s', noted.calls.filter(c => c.prompt.includes('EARLIER RUN')).map(c => c.label), ['fix PA'])
  equal('whoever starts again is told what it was told the first time', plain.get('fix PA').prompt, first.get('fix PA').prompt)
  check('the log says that the wave goes on', plain.logs.some(l => l.includes(`with ${Object.keys(have).length} answer(s)`)) && !first.logs.some(l => l.includes('goes on')), plain.logs)
}

// ---- Only an answer that fits is taken.
{
  const good = report('build PA')
  const { head: _, ...headless } = good
  const wrong = [null, 'done', [], {}, headless, { ...good, warnings: '0' }, { ...good, warnings: 0.5 }, { ...good, files: 'a.rs' }, { ...good, files: [1] }, { ...good, reds: [{ test: 't' }] }]
  const kept = []
  for (const answer of wrong) {
    const r = await run({ ...argsOf('small'), have: { 'build PA': answer } })
    if (!r.labels().includes('build PA') || !r.logs.some(l => l.startsWith('build PA: ') && l.includes('does not fit')) || !r.out.done) kept.push(answer)
  }
  equal(`${wrong.length} answers that do not fit are named, and their agent starts`, kept, [])
  const severity = await run({ ...argsOf('small'), have: { 'check PA all': { findings: [{ ...finding(), severity: 'huge' }] } } })
  check('nor does a word that is not in the list', severity.labels().includes('check PA all') && severity.logs.some(l => l.includes('findings[0].severity')), severity.logs)
  const more = await run({ ...argsOf('small'), have: { 'build PA': { ...good, mood: 'fine' }, 'check ZZ all': found('p') } })
  equal('a field more does no harm, nor does a label nobody asks for', [more.labels(), more.out.done], [['check PA all'], true])
}

// ---- Lost for good: the work went on without them, so they stay lost.
{
  const gone = ['scout FE', 'check PA tests']
  const lost = gone.flatMap(l => [l, l + ' retry'])
  const answers = { ...BUSY, ...Object.fromEntries(lost.map(l => [l, null])) }
  const whole = await run(argsOf('full'), answers)
  const rest = await run({ ...argsOf('full'), have: answersOf(whole.journal), lost: labelsOf(whole.journal, 'failed') }, answers)
  equal('they are not started, and stand in the result as before', [rest.labels(), rest.out], [[], whole.out])
  equal('by name', sorted(rest.out.unchecked), ['FE unchecked: scout', 'PA unchecked: tests'])
  const open = await run({ ...argsOf('full'), have: answersOf(whole.journal) }, answers)
  equal('without being named they start again', sorted(open.labels()), sorted(lost))
}
