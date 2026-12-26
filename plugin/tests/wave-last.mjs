// The last fixer of a lane (SPEC.md 4.3): in a full wave it answers what the second looks found, and nobody in the lane looks
// at its commits, so the check of the whole does. Part of wave-mock.mjs.
import { HEAD, argsOf, check, checks, commit, equal, found, limit, report, run, verdicts } from './harness.mjs'

const LAST = 'fix PA last'
// Two lenses find something, and so do their second looks: two points and one, which a last fixer gets as 1, 2 and 3.
const TWO_LOOKS = { 'check PA safety': found('one'), 'check PA tests': found('two'), 'second PA safety': found('still open', 'broke another'), 'second PA tests': found('a case was cut') }
const answers = (...vs) => report(LAST, { verdicts: verdicts(...vs) })
const ALL_FIXED = answers([1, 'fixed'], [2, 'fixed'], [3, 'fixed'])
const second = h => h.second_look.map(f => [f.n, f.lens, f.problem, f.verdict, f.reason])
const about = (r, text) => r.out.open.filter(o => o.includes(text))
const RANGE = (id = 'PA') => `git -C /home/alice/linkcheck-wt/001-parser-IN log -p ${HEAD['fix ' + id]}..${HEAD[`fix ${id} last`]}`
// How a scout is sent to a lane whose worktree stands at its head.
const IN_FOLDER = 'The code to read is the finished branch of PA in /home/alice/linkcheck-wt/001-parser-PA, at '
const REPAIRS = '(4) Check the last repairs in the lanes.'
const OLD_SENTENCE = 'Join what two lanes built twice. Look at every second_look point and at every red. Bring factory/CONTRACTS.md'
const lastOnes = r => r.labels().filter(l => l.endsWith(' last'))

// ---- Who starts one.
{
  const quiet = await run(argsOf('full'), { 'check PA safety': found('one') })
  equal('second looks that find nothing: no last fixer', [lastOnes(quiet), quiet.lane('PA').head, quiet.lane('PA').status, 'last_fix' in quiet.lane('PA')], [[], HEAD['fix PA'], 'fixed', false])
  check('and nobody hears of one', quiet.get('build IN').prompt.includes(OLD_SENTENCE) && quiet.calls.every(c => !/last fixer|last_fix|last repairs/.test(c.prompt)), null)

  // Everybody finds something, the second looks too, at the joined work as well.
  for (const size of ['small', 'lean', 'full']) {
    const all = checks(size)
    const r = await run(argsOf(size), Object.fromEntries([...all, ...all.map(l => l.replace('check', 'second'))].map(l => [l, found('p')])))
    equal(`${size}: ${size === 'full' ? 'each lane has one, the integrator and the last check have none' : 'nobody has a last fixer'}`, lastOnes(r).sort(), size === 'full' ? ['fix FE last', 'fix PA last', 'fix RE last'] : [])
  }

  const r = await run(argsOf('full'), { ...TWO_LOOKS, 'second PA tests': null })
  equal('it waits for every second look, a repeated one too', [lastOnes(r), r.get(LAST).start >= r.get('second PA tests retry').ended], [[LAST], true])
  equal('its phase is that of a fixer', r.get(LAST).phase, 'Fix')
}

// ---- What it is told.
{
  const r = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: ALL_FIXED })
  const { prompt, schema } = r.get(LAST)
  const missing = ['You are the fixer in wave', 'Your label is "fix PA last"', 'export WAVE_FACTORY_AGENT=\'fix PA last\'', 'ends with the line "Wave-Agent: fix PA last"', 'MESSAGES. While you work, other lanes', 'summary of build PA',
    'You are the last fixer of this lane.', `with its commits ${HEAD['build PA']}..${HEAD['fix PA']}`, 'Nobody in the lane looks at your commits after you, so a repair that is not small and sure gets the verdict later',
    'Every finding needs a verdict by its number n', 'Never delete, weaken or ignore a test', '"summary":"summary of fix PA"', 'Never run wave-factory gate',
    '{"n":1,"lens":"safety","severity":"low","file":"src/lib.rs","problem":"still open"', '{"n":2,"lens":"safety",', '{"n":3,"lens":"tests","severity":"low","file":"src/lib.rs","problem":"a case was cut"'].filter(t => !prompt.includes(t))
  equal('it is a fixer with the second looks\' findings, numbered across the lenses, and the first one\'s report', missing, [])
  equal('and it answers as one', schema, r.get('fix PA').schema)
}

// ---- What comes out when it is done.
{
  const more = { ...ALL_FIXED, verdicts: verdicts([1, 'fixed'], [2, 'rejected', 'bounded above'], [3, 'later', 'bigger']), for_owner: ['Which colour?'], later: ['split the file'], reds: [{ test: 't', message: 'm', cause: 'c' }] }
  const r = await run(argsOf('full'), { ...TWO_LOOKS, 'fix PA': report('fix PA', { verdicts: verdicts([1, 'fixed'], [2, 'fixed']), for_owner: ['Which exit code?'] }), [LAST]: more })
  const pa = r.lane('PA')
  equal('the lane stands at its head', [pa.done, pa.head, pa.status], [true, HEAD[LAST], 'fixed'])
  equal('the state of the branch is its report\'s, the lists are everybody\'s', [pa.summary, pa.files, pa.reds.length, pa.for_owner, pa.later], ['summary of ' + LAST, ['file of build PA', 'file of fix PA', 'file of ' + LAST], 1, ['Which exit code?', 'Which colour?'], ['split the file']])
  equal('each point of a second look has its verdict', second(pa), [[1, 'safety', 'still open', 'fixed', 'because'], [2, 'safety', 'broke another', 'rejected', 'bounded above'], [3, 'tests', 'a case was cut', 'later', 'bigger']])
  equal('what is not fixed is open, with the reason', about(r, 'second look'), ['PA second look (safety) src/lib.rs: broke another [rejected: bounded above]', 'PA second look (tests) src/lib.rs: a case was cut [later: bigger]'])
  equal('the hand-off names the range', pa.last_fix, { from: HEAD['fix PA'], head: HEAD[LAST], why: null })

  const joins = r.get('build IN').prompt
  check('the integrator merges its head and hears what is left', ['what has the verdict fixed you need not repair again', 'Not fixed are these, by their n: PA 2, PA 3. Look at each of them and at every red. Bring', `'Wave-Agent: build IN' ${HEAD[LAST]}\``].every(t => joins.includes(t)) && !joins.includes(OLD_SENTENCE), null)
  check('and the scouts read it in its worktree', r.get('scout RE').prompt.includes(IN_FOLDER + HEAD[LAST]) && !['scout RE', 'scout IN'].some(l => r.get(l).prompt.includes('do not count')), r.get('scout RE').prompt)
  equal('the lane that comes after starts from its head, once it is done', [r.lane('RE').from, r.get('scout RE').start >= r.get(LAST).ended], [HEAD[LAST], true])

  const fixed = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: ALL_FIXED })
  equal('all fixed: nothing is open', fixed.out.open, [])
  check('and the integrator hears that', fixed.get('build IN').prompt.includes('All of them are fixed. Look at every red. Bring'), null)
}

// ---- Verdicts that do not count, as with the first fixer.
{
  const verdictsOf = async report => second((await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: report })).lane('PA')).map(s => s.slice(3))
  equal('no verdict, or a rejection without a reason, is left for later', await verdictsOf(answers([1, 'fixed'], [2, 'rejected', ' '])), [['fixed', 'because'], ['later', 'rejected without a reason'], ['later', 'the fixer gave no verdict']])
  for (const head of [HEAD['fix PA'], HEAD['fix PA'].slice(0, 8)]) {
    const r = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: { ...answers([1, 'fixed'], [2, 'rejected'], [3, 'later']), head } })
    equal(`called fixed without a new commit (${head.length} digits) is left for later`, second(r.lane('PA')).map(s => s[3]), ['later', 'rejected', 'later'])
    check('and where nothing was committed, nobody has to look at it', r.lane('PA').done && !r.get('check IN post integration').prompt.includes(REPAIRS) && !about(r, 'last repairs').length && !about(r, 'commits of the last fixer').length, r.out.open)
  }
}

// ---- Lost, not done, no commit: the lane stays done where the first fixer left it.
{
  const cases = [
    ['is lost', null, 'the last fixer gave no answer', null],
    ['breaks off', limit, 'the last fixer broke off: no more tokens', null],
    ['is not done', { ...ALL_FIXED, done: false }, 'the last fixer is not done', HEAD[LAST]],
    ['is not done and names no commit', { ...ALL_FIXED, done: false, head: '' }, 'the last fixer is not done', null],
    ['names no commit', { ...ALL_FIXED, head: 'my branch' }, 'the last fixer named no valid head commit', null],
  ]
  for (const [name, answer, why, left] of cases) {
    const r = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: answer })
    const pa = r.lane('PA')
    equal(`one that ${name}: the lane is done at the first one's head, and says why`, [pa.done, pa.head, pa.status, pa.summary, pa.files], [true, HEAD['fix PA'], 'fixed, but not what the second looks found: ' + why, 'summary of fix PA', ['file of build PA', 'file of fix PA']])
    equal(`one that ${name}: every point stays open, whatever it said`, [pa.second_look.map(f => f.verdict), about(r, 'PA second look').length], [['later', 'later', 'later'], 3])
    equal(`one that ${name}: it is not started again`, r.labels(LAST), [LAST])
    const said = left ? `PA: the last fixer left ${left} on lane/PA-001-parser;` : `PA: lane/PA-001-parser may hold commits of the last fixer after ${HEAD['fix PA']};`
    equal(`one that ${name}: what it left is named`, [r.out.open.filter(o => o.startsWith(said)).length, r.get('build IN').prompt.includes(said), r.get('build IN').prompt.includes('. Do not join that.')], [1, true, true])
    check(`one that ${name}: and not merged, nor what the next lane starts from`, r.get('build IN').prompt.includes(`'Wave-Agent: build IN' ${HEAD['fix PA']}\``) && r.lane('RE').from === HEAD['fix PA'] && !r.get('scope IN').prompt.includes(HEAD[LAST]), null)
    // Its worktree holds what does not count, so whoever maps the lane's code reads the commit.
    const show = `\`git -C /home/alice/linkcheck show ${HEAD['fix PA']}:<path>\``
    const scouts = ['scout RE', 'scout IN'].map(l => r.get(l).prompt)
    check(`one that ${name}: the scouts read the lane's commit and not its folder`, scouts.every(p => p.includes(show) && p.includes('may hold commits and edits of a last fixer that do not count')) && !scouts[0].includes(IN_FOLDER), scouts)
    check(`one that ${name}: the last check is sent to no commits of it`, !r.get('check IN post integration').prompt.includes(REPAIRS) && !about(r, 'nobody has checked').length, null)
  }
  const need = { lane: 'FE', file: 'src/cli.rs', need: 'a flag' }
  const asks = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: { ...ALL_FIXED, done: false, for_owner: ['Which colour?'], for_lanes: [need], later: ['split the file'],
    shared_files: ['SPEC.md'], tests: [{ run: 'cargo test last', result: 'ok' }], reds: [{ test: 't', message: 'm', cause: 'c' }], test_count: '9', warnings: 9 } })
  const pa = asks.lane('PA')
  equal('what one that is not done asks of others and leaves for later is heard', [asks.out.for_owner, pa.for_lanes, pa.later], [['PA: Which colour?'], [need], ['split the file']])
  equal('what it says of its commits is not, for nobody joins them', [pa.shared_files, pa.tests, pa.reds, pa.test_count, pa.warnings], [[], [{ run: 'cargo test', result: 'ok' }], [], 'unchanged', 0])

  const none = await run(argsOf('full'), { ...TWO_LOOKS, [LAST]: { ...ALL_FIXED, done: false, head: HEAD['fix PA'] } })
  equal('one that is not done and committed nothing left nothing', [none.lane('PA').done, about(none, 'the last fixer left'), about(none, 'commits of the last fixer')], [true, [], []])
}

// ---- The check of the whole looks at its commits, and when it does not, that is said.
{
  const FE = { 'check FE tests': found('three'), 'second FE tests': found('four') }
  const r = await run(argsOf('full'), { ...TWO_LOOKS, ...FE, 'check IN post integration': found('p'), 'check IN post wiring': found('p') })
  equal('both lanes with a last fixer are named, with the range, to the lens for integration and its second look', r.calls.filter(c => [REPAIRS, 'no checker has seen its commits', 'Hold each commit against the finding it answers', `\`${RANGE('PA')}\``, `\`${RANGE('FE')}\``, '"problem":"a case was cut"'].every(t => c.prompt.includes(t))).map(c => c.label), ['check IN post integration', 'second IN post integration'])
  equal('and to nobody else', r.calls.filter(c => c.prompt.includes(REPAIRS)).length, 2)
  equal('RE has none', r.get('check IN post integration').prompt.includes('\n- RE: '), false)

  const unchecked = id => `${id}: nobody has checked its last repairs, ${HEAD['fix ' + id]}..${HEAD[`fix ${id} last`]}`
  const lens = l => ({ [l]: null, [l + ' retry']: null })
  for (const [name, more, want] of [
    ['the lens for integration answers', {}, []],
    ['it is lost', lens('check IN post integration'), ['PA', 'FE']],
    ['only the other lens is lost', lens('check IN post wiring'), []],
    ['the post fixer is lost', { 'check IN post integration': found('p'), 'fix IN post': null }, []],
    ['nobody knows the branch', lens('branch int/001-parser'), ['PA', 'FE']],
    ['the integrator is not done', { 'build IN': report('build IN', { done: false }) }, ['PA', 'FE']],
    ['the check of the whole breaks off', { 'branch int/001-parser': { commit: commit(1), files: null, error: '' } }, ['PA', 'FE']],
  ]) {
    const x = await run(argsOf('full'), { ...TWO_LOOKS, ...FE, ...more }, { malformed: true })
    equal(`${name}: ${want.length ? 'it is said of each lane that nobody has checked its last repairs' : 'nothing of the kind is said'}`, about(x, 'nobody has checked'), want.map(unchecked))
  }
}
