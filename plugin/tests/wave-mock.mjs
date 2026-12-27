// The guards of workflows/wave.js (SPEC.md 4.1 to 4.5) against fake agents: node plugin/tests/wave-mock.mjs
// Exits 1 when one does not hold. Here: who runs, when, and what comes out. The arguments are in wave-args.mjs, the texts
// agents get in wave-texts.mjs, the last fixer of a lane in wave-last.mjs, a wave that goes on after a stop in wave-resume.mjs.
import './wave-args.mjs'
import './wave-texts.mjs'
import './wave-last.mjs'
import './wave-resume.mjs'
import { isDeepStrictEqual as same } from 'node:util'
import { HEAD, argsOf, branchAt, check, checks, commit, deskFiles, equal, failures, found, limit, report, run, sample, verdicts } from './harness.mjs'

const sorted = xs => [...xs].sort()
const SIZES = ['small', 'lean', 'full']
const FIXED = label => more => report(label, { verdicts: verdicts([1, 'fixed']), ...more })

// ---- Who runs, by size: nobody finds anything.
{
  const small = await run(argsOf('small'))
  equal('small: a builder and one checker', sorted(small.labels()), sorted(['build PA', 'check PA all']))
  equal('small: the lane is the result', [small.out.done, small.out.head, small.out.branch, small.out.integration, small.out.post], [true, HEAD['build PA'], 'lane/PA-001-parser', null, null])
  check('small: says that the project\'s own lens does not run', small.logs.some(l => l.includes('commonmark')), small.logs)

  const lean = await run(argsOf('lean'))
  equal('lean: one checker per lane, one after the integration', sorted(lean.labels()), sorted([
    ...['PA', 'FE', 'RE'].flatMap(id => ['build ' + id, `check ${id} all`]), 'scope IN', 'build IN', 'branch int/001-parser', 'check IN post post']))
  equal('lean: the integration branch is the result', [lean.out.done, lean.out.head, lean.out.branch], [true, HEAD['build IN'], 'int/001-parser'])
  equal('lean: an integrator nobody checked alone is called built', lean.out.integration.status, 'built')

  const full = await run(argsOf('full'))
  equal('full: scouts, every lens, the project\'s own one too but not for the joining, and two post checkers', sorted(full.labels()), sorted([
    ...['PA', 'FE', 'RE', 'IN'].flatMap(id => ['scout ' + id, 'build ' + id]), ...checks('full'), 'scope IN', 'branch int/001-parser']))
  equal('the result has the fields of SPEC 4.3', Object.keys(full.out), ['wave', 'size', 'done', 'head', 'branch', 'lanes', 'integration', 'post', 'open', 'for_owner', 'unchecked'])
  equal('a clean wave leaves nothing open', [full.out.open, full.out.for_owner, full.out.unchecked], [[], [], []])

  const phaseOf = l => / post |^branch|IN post$/.test(l) ? 'Post' : / IN\b/.test(l) ? 'Integrate' : { scout: 'Scout', build: 'Build', check: 'Check', fix: 'Fix', second: 'Fix' }[l.split(' ')[0]]
  check('every agent stands in its phase', [small, lean, full].every(r => r.calls.every(c => c.phase === phaseOf(c.label))), full.calls.map(c => [c.label, c.phase]))
}

// ---- Who runs when every checker finds something, and how many agents that is (SPEC 4.2).
{
  // Every checker and every second look finds something, and every agent that only reads is lost once.
  const everyone = (checkers, readers) => Object.fromEntries([...checkers.map(l => [l + ' retry', found('something')]), ...[...checkers, ...readers].map(l => [l, null])])
  // n lanes, p project lenses: the table in SPEC 4.2, the numbers "wave-factory plan" prints.
  const least = { small: () => 2, lean: n => 2 * n + 4, full: (n, p) => (6 + p) * n + 10 }
  const most = { small: () => 4, lean: n => 4 * n + 8, full: (n, p) => (21 + 4 * p) * n + 33 }
  for (const size of SIZES) {
    const a = argsOf(size)
    const p = size === 'full' ? a.lenses.length : 0
    const quiet = await run(a)
    const seconds = size === 'full' ? checks('full').map(l => l.replace('check', 'second')) : []
    const readers = [...(size === 'full' ? ['PA', 'FE', 'RE', 'IN'].map(id => 'scout ' + id) : []), ...(size === 'small' ? [] : ['scope IN', 'branch int/001-parser'])]
    const busy = await run(a, everyone([...checks(size), ...seconds], readers))
    equal(`${size}: the smallest number of agents`, quiet.calls.length, least[size](a.lanes.length, p))
    equal(`${size}: the largest number of agents`, busy.calls.length, most[size](a.lanes.length, p))
    check(`${size}: second looks ${size === 'full' ? 'by every lens that found something' : 'do not exist'}`, same(sorted(busy.labels('second')), sorted(seconds.flatMap(l => [l, l + ' retry']))), busy.labels('second'))
  }
}

// ---- after: a lane starts as soon as its source is done, from its head.
{
  let release
  const slow = new Promise(r => { release = r })
  const r = await run(argsOf('lean'), {
    'check PA all': found('p'),
    'fix PA': () => FIXED('fix PA')(),
    'build RE': () => { release(); return report('build RE') },
    'build FE': async () => { await slow; return report('build FE') }, // hangs for ever if RE waited for FE
  })
  equal('after: starts from the head of the source\'s fixer', r.lane('RE').from, HEAD['fix PA'])
  check('after: its builder is told that head', r.get('build RE').prompt.includes(`wave-factory worktree add RE 001-parser ${HEAD['fix PA']}\``), null)
  check('after: starts only when the source is done', r.get('build RE').start >= r.get('fix PA').ended, [r.get('build RE').start, r.get('fix PA').ended])
  const backwards = argsOf('lean')
  backwards.lanes.reverse() // RE, which comes after PA, stands first in the file
  const order = (await run(backwards)).get('build IN').prompt.match(/Merge lane\/\w+/g)
  equal('after: the integrator merges the source first', order.filter(m => !m.includes('FE')), ['Merge lane/PA', 'Merge lane/RE'])

  for (const [name, answers] of [
    ['the builder is lost', { 'build PA': null }],
    ['the builder is not done', { 'build PA': report('build PA', { done: false }) }],
    ['the fixer is lost', { 'check PA all': found('p'), 'fix PA': null }],
    ['the fixer is not done', { 'check PA all': found('p'), 'fix PA': FIXED('fix PA')({ done: false }) }],
  ]) {
    const x = await run(argsOf('lean'), answers)
    const re = x.lane('RE')
    check(`after: ${name}, so the next lane does not start and says why`, !re.done && re.status.startsWith('not started: PA is not done (') && !x.labels().some(l => / RE\b/.test(l)), [re.status, x.labels()])
    check(`after: ${name}, the other lane is still joined`, x.lane('FE').done && x.out.done && x.out.open.some(o => o.startsWith('RE is not done')) && x.out.open.some(o => o.startsWith('PA is not done')), x.out.open)
  }

  const chain = argsOf('lean')
  chain.lanes[1].after = 'RE'
  const c = await run(chain, { 'build PA': null })
  equal('after: a chain of three stops as a whole', c.labels(), ['build PA'])
  check('after: the last one names its own source', c.lane('FE').status.startsWith('not started: RE is not done'), c.lane('FE').status)
  const good = await run(chain)
  equal('after: a chain of three runs head to head', [good.lane('RE').from, good.lane('FE').from], [HEAD['build PA'], HEAD['build RE']])
}

// ---- Lost agents.
{
  const once = await run(argsOf('full'), { 'scout PA': null, 'check PA safety': null, 'scope IN': null, 'branch int/001-parser': null })
  check('a read-only agent lost once is started again', ['scout PA', 'check PA safety', 'scope IN', 'branch int/001-parser'].every(l => once.labels().includes(l + ' retry')), once.labels())
  equal('and then counts as answered', [once.out.unchecked, once.lane('PA').status, once.out.done], [[], 'no findings', true])

  const lost = l => ({ [l]: null, [l + ' retry']: null })
  const twice = await run(argsOf('full'), { ...lost('scout FE'), ...lost('check FE tests'), ...lost('check PA upkeep'), ...lost('check IN post wiring') })
  equal('a second loss is named in the status', twice.lane('FE').status, 'no findings (unchecked: scout, unchecked: tests)')
  equal('and in the result', twice.out.unchecked, ['PA unchecked: upkeep', 'FE unchecked: scout', 'FE unchecked: tests', 'IN post unchecked: wiring'])
  check('and the integrator is told', twice.get('build IN').prompt.includes('FE (unchecked: scout, unchecked: tests)') && twice.get('build IN').prompt.includes('PA (unchecked: upkeep)'), null)
  check('no third start', twice.labels('check FE tests').length === 2, twice.labels('check FE tests'))

  const second = await run(argsOf('full'), { 'check PA safety': found('p'), ...lost('second PA safety') })
  equal('a lost second look is named', second.lane('PA').status, 'fixed (unchecked: second look safety)')

  const scope = await run(argsOf('lean'), lost('scope IN'))
  check('a lost file table is named, and the integrator knows', scope.out.unchecked.includes('IN unchecked: file scope') && scope.get('build IN').prompt.includes('there is no table'), scope.out.unchecked)

  const all = await run(argsOf('small'), lost('check PA all'))
  equal('a small wave whose only checker is lost says so', [all.out.done, all.lane('PA').status, all.out.unchecked], [true, 'no findings (unchecked: all)', ['PA unchecked: all']])

  const writers = await run(argsOf('full'), { 'build PA': null, 'check FE safety': found('p'), 'fix FE': null })
  equal('a lost builder or fixer is not repeated', writers.labels().filter(l => l.endsWith(' retry')), [])
  check('no checker runs without a finished builder', writers.labels('check PA').length === 0 && writers.lane('PA').status === 'the builder gave no answer', writers.labels('check PA'))
  equal('a lost fixer leaves the lane not done, its findings kept', [writers.lane('FE').done, writers.lane('FE').status, writers.lane('FE').findings.map(f => f.verdict)], [false, 'unfixed: the fixer gave no answer', ['later']])
  equal('no lane done: no integrator', [writers.labels().some(l => / IN\b/.test(l)), writers.out.integration.status, writers.out.done, writers.out.head], [false, 'no lane is done', false, null])

  const undone = await run(argsOf('full'), { 'build FE': report('build FE', { done: false }) })
  check('no checker runs on a builder that is not done', undone.labels('check FE').length === 0, undone.labels('check FE'))
  check('the integrator leaves the unfinished lane out by name', undone.get('build IN').prompt.includes('NOT finished, so leave out and name in your report: FE (the builder is not done)') && !undone.get('scope IN').prompt.includes('- FE:'), null)

  check('and still gets its hand-off', undone.get('build IN').prompt.includes('summary of build FE'), null)

  // What counts as a commit, and where a report of one is cut or has a line break too many.
  for (const [what, head, want] of [['no hex', 'my branch; rm -rf x', false], ['6 digits', 'abcdef', false], ['41 digits', commit(0xa1) + '0', false], ['nothing', '', false], ['7 digits', 'abcdef0', true]]) {
    const x = await run(argsOf('small'), { 'build PA': report('build PA', { head }) })
    equal(`a head of ${what} is ${want ? 'a commit' : 'none, so the lane is not done'}`, [x.out.done, x.out.head, x.lane('PA').status], want ? [true, head, 'no findings'] : [false, null, 'the builder named no valid head commit'])
  }
  const line = await run(argsOf('lean'), { 'build PA': report('build PA', { head: HEAD['build PA'] + '\n' }), 'branch int/001-parser': branchAt(HEAD['build IN'] + '\n') })
  equal('a line break after a head does no harm', [line.lane('PA').head, line.out.head, line.out.done, line.out.open], [HEAD['build PA'], HEAD['build IN'], true, []])
}

// ---- A limit makes agent() throw. That agent counts as lost, and nothing the others did is.
{
  const builder = await run(argsOf('lean'), { 'build FE': limit })
  equal('a builder that breaks off: its lane says why, the others go on', [builder.lane('PA').done, builder.lane('FE').status, builder.out.done], [true, 'the builder broke off: no more tokens', true])

  const fixer = await run(argsOf('small'), { 'check PA all': found('p'), 'fix PA': limit })
  const pa = fixer.lane('PA')
  equal('a fixer that breaks off leaves the builder\'s report and the findings', [pa.done, pa.status, pa.summary, pa.tests.length, pa.findings.map(f => [f.problem, f.verdict])],
    [false, 'unfixed: the fixer broke off: no more tokens', 'summary of build PA', 1, [['p', 'later']]])

  const integrator = await run(argsOf('lean'), { 'build IN': limit })
  equal('an integrator that breaks off leaves the lanes', [integrator.lane('PA').done, integrator.out.done, integrator.out.integration.status], [true, false, 'the integrator broke off: no more tokens'])

  const post = await run(argsOf('lean'), { 'check IN post post': found('never called'), 'fix IN post': limit })
  equal('a post fixer that breaks off leaves the integration and the finding', [post.out.done, post.out.head, post.out.integration.done, post.out.integration.summary, post.out.post.findings.map(f => f.problem)],
    [false, HEAD['build IN'], true, 'summary of build IN', ['never called']])
  check('and the finding is open', post.out.open.some(o => o.startsWith('IN post later (post)') && o.includes('never called')), post.out.open)

  const helper = await run(argsOf('lean'), { 'branch int/001-parser': limit, 'branch int/001-parser retry': limit })
  equal('a helper that breaks off leaves the integration', [helper.out.done, helper.out.head, helper.out.integration.summary, helper.out.unchecked], [false, HEAD['build IN'], 'summary of build IN', ['IN unchecked: branch']])

  // An answer the script itself trips over: the last resort.
  const noVerdicts = label => { const { verdicts: _, ...rest } = FIXED(label)(); return rest }
  const lane = await run(argsOf('lean'), { 'check FE all': found('p'), 'fix FE': noVerdicts('fix FE') }, { malformed: true })
  check('an error in the script costs one lane, not the wave', lane.lane('FE').status.startsWith('the lane broke off: ') && lane.lane('PA').done && lane.out.done, lane.out)
  const joining = await run(argsOf('lean'), { 'scope IN': {} }, { malformed: true })
  check('or the integration, not the lanes', joining.out.integration.status.startsWith('the integration broke off: ') && joining.lane('PA').done && !joining.out.done, joining.out)
  const whole = await run(argsOf('lean'), { 'check IN post post': found('p'), 'fix IN post': noVerdicts('fix IN post') }, { malformed: true })
  check('or the last check, not the integration', whole.out.integration.head === HEAD['build IN'] && !whole.out.done && whole.out.open.some(o => o.startsWith('IN: the check of the whole broke off: ')), whole.out)
}

// ---- Findings, verdicts, second look.
{
  const r = await run(argsOf('full'), {
    'check PA safety': found('one', 'two', 'three'), 'check PA tests': found('four', 'five'),
    'fix PA': report('fix PA', { verdicts: verdicts([1, 'fixed'], [2, 'rejected', 'it is bounded above'], [3, 'later', 'bigger'], [4, 'rejected', ' ']) }),
    'second PA tests': found('a case was cut'),
  })
  const pa = r.lane('PA')
  equal('findings are numbered across the lenses', pa.findings.map(f => [f.n, f.lens, f.problem]), [[1, 'safety', 'one'], [2, 'safety', 'two'], [3, 'safety', 'three'], [4, 'tests', 'four'], [5, 'tests', 'five']])
  equal('every finding has a verdict; one without a verdict or a reason is left for later', pa.findings.map(f => f.verdict), ['fixed', 'rejected', 'later', 'later', 'later'])
  check('what is left for later is open', ['three', 'four', 'five'].every(p => r.out.open.some(o => o.startsWith('PA later') && o.includes(p))) && !r.out.open.some(o => o.includes(': two')), r.out.open)
  equal('second look only by the lenses that found something', sorted(r.labels('second')), ['second PA safety', 'second PA tests'])
  check('second look only over the fixer\'s commits', r.get('second PA tests').prompt.includes(`${HEAD['build PA']}..${HEAD['fix PA']}`), null)
  check('a second look sees its own findings with their verdicts, not the other lens\'s', !r.get('second PA tests').prompt.includes('"problem":"one"') && r.get('second PA tests').prompt.includes('rejected without a reason'), null)
  check('its points go to the integrator', r.get('build IN').prompt.includes('a case was cut'), null)

  for (const head of [HEAD['build PA'], HEAD['build PA'].slice(0, 8)]) {
    const same = await run(argsOf('small'), { 'build PA': report('build PA', { head: HEAD['build PA'] }), 'check PA all': found('one', 'two'), 'fix PA': report('fix PA', { head, verdicts: verdicts([1, 'fixed'], [2, 'rejected', 'bounded above']) }) })
    equal(`called fixed without a new commit (${head.length} digits) is left for later`, [same.lane('PA').findings.map(f => f.verdict), same.out.open.map(o => o.includes('no new commit'))], [['later', 'rejected'], [true]])
  }
}

// ---- Reports: joined lists, reds, change requests, questions.
{
  const red = { test: 'fetch::slow', message: 'timed out', cause: 'load' }
  const other = { test: 'parser::deep', message: 'overflowed', cause: 'bug' }
  const ask = { lane: 'FE', file: 'crates/linkcheck-fetch/src/lib.rs', need: 'a public timeout' }
  const small = await run(argsOf('small'), {
    'build PA': report('build PA', { reds: [red, other], for_owner: ['Which exit code?'], for_lanes: [ask], later: ['split the file'], shared_files: ['Cargo.toml'], warnings: 2, test_count: '40 before, 44 after',
      tests: [{ run: 'cargo test -p parser', result: '1 failed' }, { run: 'cargo test -p cli', result: 'ok' }] }),
    'check PA all': found('p'),
    'fix PA': report('fix PA', { reds: [red], for_owner: ['Which exit code?', 'Colour?'], shared_files: ['README.md'], test_count: '40 before, 45 after', verdicts: verdicts([1, 'fixed']),
      tests: [{ run: 'cargo test -p parser', result: 'ok' }, { run: 'cargo clippy', result: 'clean' }] }),
  })
  const lane = argsOf('small').lanes[0]
  equal('one hand-off: the state is the fixer\'s, the lists are both\'s, nothing is there twice, a repeated test has its later result', small.lane('PA'), {
    id: 'PA', title: lane.title, branch: lane.branch, worktree: lane.worktree, from: sample().base, done: true, head: HEAD['fix PA'], summary: 'summary of fix PA',
    files: ['file of build PA', 'file of fix PA'],
    tests: [{ run: 'cargo test -p parser', result: 'ok' }, { run: 'cargo test -p cli', result: 'ok' }, { run: 'cargo clippy', result: 'clean' }],
    test_count: '40 before, 45 after', warnings: 0, reds: [red], for_owner: ['Which exit code?', 'Colour?'], for_lanes: [ask], shared_files: ['Cargo.toml', 'README.md'], later: ['split the file'],
    findings: [{ n: 1, lens: 'all', severity: 'low', file: 'src/lib.rs', problem: 'p', fix: 'a fix', verdict: 'fixed', reason: 'because' }], second_look: [], unchecked: [], status: 'fixed',
  })
  equal('questions name their lane', small.out.for_owner, ['PA: Which exit code?', 'PA: Colour?'])
  check('a red it did not cause leaves the lane done, as an open row', small.out.done && small.out.open.some(o => o === 'PA red fetch::slow: timed out [load]'), small.out.open)
  check('change requests and later work stay open', small.out.open.some(o => o.startsWith('PA asks FE')) && small.out.open.includes('PA later: split the file'), small.out.open)

  const lean = await run(argsOf('lean'), { 'build PA': report('build PA', { reds: [red], for_lanes: [ask] }) })
  check('a finished integrator takes over reds and change requests', !lean.out.open.length && lean.get('build IN').prompt.includes('a public timeout'), lean.out.open)
  const leftOut = await run(argsOf('lean'), { 'build FE': report('build FE', { done: false, reds: [red], for_lanes: [{ ...ask, lane: 'PA' }] }) })
  check('but not those of a lane that was left out', leftOut.out.done && leftOut.out.open.some(o => o.startsWith('FE red')) && leftOut.out.open.some(o => o.startsWith('FE asks PA')), leftOut.out.open)
  const kept = await run(argsOf('lean'), { 'build IN': report('build IN', { reds: [red] }) })
  equal('the integrator\'s reds are open, and stand in the last hand-off', [kept.out.open, kept.out.post.reds], [['IN post red fetch::slow: timed out [load]'], [red]])
  const cleared = await run(argsOf('lean'), { 'build IN': report('build IN', { reds: [red] }), 'check IN post post': found('p') })
  equal('a red the post fixer cleared is not', cleared.out.open, [])
  const unjoined = await run(argsOf('lean'), { 'build IN': report('build IN', { reds: [red], done: false }) })
  check('an integrator that is not done keeps its reds open too', unjoined.out.open.includes('IN red fetch::slow: timed out [load]'), unjoined.out.open)

  const whole = await run(argsOf('full'), {
    'build IN': report('build IN', { for_owner: ['Which licence?'] }), 'check IN post wiring': found('never called', 'called twice'),
    'fix IN post': report('fix IN post', { for_owner: ['Which port?'], verdicts: verdicts([1, 'fixed'], [2, 'later', 'bigger']) }), 'second IN post wiring': found('still never called'),
  })
  equal('what the last check leaves behind reaches the desk', whole.out.open, ['IN post later (wiring) src/lib.rs: called twice [bigger]', 'IN post second look (wiring) src/lib.rs: still never called'])
  equal('and the questions of the integrator and the post fixer', whole.out.for_owner, ['IN: Which licence?', 'IN post: Which port?'])
}

// ---- The integrator: file table, branch check, head.
{
  const files = { lanes: [{ id: 'PA', files: ['crates/linkcheck-parser/src/lib.rs', 'Cargo.toml', 'README.md'], error: '' }, { id: 'FE', files: ['Cargo.toml', 'AGENTS.md'], error: 'exit 128' }], allowed: [], allowed_error: '' }
  const r = await run(argsOf('full'), { 'scope IN': files })
  equal('the file table shows files of two lanes, files a lane did not declare, and the desk\'s files', r.out.integration.scope.rows, [
    { file: 'Cargo.toml', lanes: ['PA', 'FE'], outside: [], allowed: [], desk: false }, { file: 'README.md', lanes: ['PA'], outside: ['PA'], allowed: [], desk: false }, { file: 'AGENTS.md', lanes: ['FE'], outside: ['FE'], allowed: [], desk: true }])
  const alone = await run(argsOf('lean'), { 'scope IN': { lanes: ['PA', 'RE'].map(id => ({ id, files: id === 'PA' ? ['Cargo.toml', 'Cargo.lock'] : [], error: '' })), allowed: [], allowed_error: '' } })
  equal('a shared file that one lane changed is no row, and Cargo.lock is always shared', alone.out.integration.scope.rows, [])
  const owner = argsOf('lean')
  owner.lanes[0].owned.push('AGENTS.md')
  const owns = await run(owner, { 'scope IN': { lanes: [{ id: 'PA', files: ['AGENTS.md'], error: '' }], allowed: [], allowed_error: '' } })
  equal('one of the desk\'s files is a row even when a lane owns it', owns.out.integration.scope.rows, [{ file: 'AGENTS.md', lanes: ['PA'], outside: [], allowed: [], desk: true }])
  const plain = argsOf('lean')
  plain.lanes[0].owned = ['crates/linkcheck', 'README.md']
  const near = await run(plain, { 'scope IN': { lanes: [{ id: 'PA', files: ['crates/linkcheck/src/a.rs', 'README.md', 'crates/linkcheck-parser/src/lib.rs'], error: '' }], allowed: [], allowed_error: '' } })
  equal('an owned path is a folder or a file, not the start of a longer name', near.out.integration.scope.rows.map(x => x.file), ['crates/linkcheck-parser/src/lib.rs'])
  equal('it names what git did not answer', r.out.integration.scope.notes, ['RE: its files were not listed', 'FE: exit 128'])
  check('the integrator reads it', ['Cargo.toml | changed by PA, FE\n', 'README.md | changed by PA | outside the paths of PA\n', 'AGENTS.md | changed by FE | outside the paths of FE | the desk\'s: take the change back', 'FE: exit 128'].every(t => r.get('build IN').prompt.includes(t)), null)

  // README.md is allowed to PA alone, and nobody changed docs/a.md.
  const leaves = [{ lane: 'PA', file: 'README.md' }, { lane: 'PA', file: 'docs/a.md' }, { lane: 'RE', file: 'src/x.rs' }, { lane: 'PA', file: 'AGENTS.md' }]
  const changes = { lanes: [{ id: 'PA', files: ['README.md', 'src/x.rs'], error: '' }, { id: 'FE', files: ['README.md', 'AGENTS.md'], error: '' }, { id: 'RE', files: ['src/x.rs/y'], error: '' }] }
  const opened = await run(argsOf('full'), { 'scope IN': { ...changes, allowed: leaves, allowed_error: '' } })
  equal('a file that the desk allowed a lane is not outside its paths, but is outside those of every other lane', opened.out.integration.scope, { rows: [
    { file: 'README.md', lanes: ['PA', 'FE'], outside: ['FE'], allowed: ['PA'], desk: false }, { file: 'src/x.rs', lanes: ['PA'], outside: ['PA'], allowed: [], desk: false },
    { file: 'AGENTS.md', lanes: ['FE'], outside: ['FE'], allowed: [], desk: true }, { file: 'src/x.rs/y', lanes: ['RE'], outside: ['RE'], allowed: [], desk: false }], notes: [] })
  const single = await run(argsOf('lean'), { 'scope IN': { lanes: ['PA', 'FE', 'RE'].map(id => ({ id, files: id === 'PA' ? ['README.md'] : [], error: '' })), allowed: leaves, allowed_error: '' } })
  check('its row says that the desk allowed it, also when nothing else is to say', single.get('build IN').prompt.includes('README.md | changed by PA | allowed by the desk for PA\n'), single.out.integration.scope)
  const noList = await run(argsOf('lean'), { 'scope IN': { ...changes, allowed: leaves, allowed_error: 'unrecognized subcommand' } })
  equal('without the list of what is allowed there is a table all the same', noList.out.integration.scope, { rows: [
    { file: 'README.md', lanes: ['PA', 'FE'], outside: ['PA', 'FE'], allowed: [], desk: false }, { file: 'src/x.rs', lanes: ['PA'], outside: ['PA'], allowed: [], desk: false },
    { file: 'AGENTS.md', lanes: ['FE'], outside: ['FE'], allowed: [], desk: true }, { file: 'src/x.rs/y', lanes: ['RE'], outside: ['RE'], allowed: [], desk: false }],
    notes: ['what the desk has allowed the lanes is not in this table: unrecognized subcommand'] })
  check('and the integrator reads why', noList.get('build IN').prompt.includes('\nwhat the desk has allowed the lanes is not in this table: unrecognized subcommand'), null)

  const helpers = r.calls.filter(c => /^(scope|branch)/.test(c.label))
  const a = sample()
  check('the two helpers see neither the goal nor an item', helpers.length === 2 && helpers.every(c => ![a.goal, ...a.lanes.map(l => l.text), ...a.lanes.map(l => l.title), 'summary of'].some(t => c.prompt.includes(t))), null)

  // The gate runs with the branch's own settings, so a change to them must reach the desk by name.
  const { desk: steering, lanes: harmless } = deskFiles
  const changed = await run(argsOf('lean'), { 'scope IN': files, 'branch int/001-parser': branchAt(HEAD['build IN'], { files: [...steering, ...harmless] }) })
  equal('the desk\'s files that the branch changes are open, each by name and author', changed.out.open.map(o => (o.match(/^IN: int\/001-parser changes (\S+) \((.*?)\), which only the desk may change/) || [o]).slice(1)),
    steering.map(f => [f, f === 'AGENTS.md' ? 'FE' : 'the integrator']))
  const unlisted = await run(argsOf('lean'), { 'branch int/001-parser': branchAt(HEAD['build IN'], { error: 'exit 128' }) })
  equal('and a list git did not give is said', unlisted.out.open, ['IN: the files of int/001-parser were not listed: exit 128'])

  const late = await run(argsOf('lean'), { 'branch int/001-parser': branchAt(HEAD['build IN'], { files: ['AGENTS.md'] }), 'check IN post post': found('p'),
    'fix IN post': report('fix IN post', { files: ['AGENTS.md', '.cargo/config.toml', 'src/lib.rs'], verdicts: verdicts([1, 'fixed']) }) })
  equal('and those the post fixer reports after the list was made, once each', late.out.open.map(o => (o.match(/^(IN|IN post): .*?change[sd] (\S+?),? /) || [o]).slice(1)), [['IN', 'AGENTS.md'], ['IN post', '.cargo/config.toml']])

  const undone = await run(argsOf('full'), { 'build IN': report('build IN', { done: false }) })
  equal('integrator not done: no branch check, no post checkers', [undone.labels('branch'), undone.labels('check IN'), undone.out.post, undone.out.done, undone.out.head], [[], [], null, false, null])
  const missing = await run(argsOf('full'), { 'branch int/001-parser': branchAt('fatal: Needed a single revision') })
  check('missing branch: no post checkers, not done, said', missing.labels('check IN post').length === 0 && !missing.out.done && missing.out.open.some(o => o.includes('int/001-parser does not exist')), missing.out.open)
  const unknown = await run(argsOf('full'), { 'branch int/001-parser': null, 'branch int/001-parser retry': null })
  check('no answer about the branch: the same, said', unknown.labels('check IN post').length === 0 && !unknown.out.done && unknown.out.unchecked.includes('IN unchecked: branch') && unknown.out.open.length === 1, [unknown.out.open, unknown.out.unchecked])
  const moved = await run(argsOf('lean'), { 'branch int/001-parser': branchAt(commit(0xff)) })
  check('the head is what git says, a wrong report is said', moved.out.head === commit(0xff) && moved.out.integration.head === commit(0xff) && moved.out.open.some(o => o.includes('the integrator reported')), moved.out)

  const short = await run(argsOf('lean'), { 'build IN': report('build IN', { head: HEAD['build IN'].slice(0, 7) }) })
  equal('a short head of the integrator is the same commit; the result has the full one', [short.out.open, short.out.head], [[], HEAD['build IN']])

  const post = await run(argsOf('full'), { 'check IN tests': found('p'), 'check IN post wiring': found('never called') })
  equal('the head includes the post fixer\'s commits', [post.out.head, post.out.done, post.out.post.status], [HEAD['fix IN post'], true, 'fixed'])
  check('the post second look starts at the integrator\'s fixer, not its builder', post.get('second IN post wiring').prompt.includes(`${HEAD['fix IN']}..${HEAD['fix IN post']}`), null)
  const lost = await run(argsOf('full'), { 'check IN post wiring': found('never called'), 'fix IN post': null })
  check('a lost post fixer: not done, the last known head, said', !lost.out.done && lost.out.head === HEAD['build IN'] && lost.out.open.some(o => o.includes('may hold commits after')), lost.out.open)
}

const failed = failures()
console.log(failed ? `wave-mock: ${failed} failed` : 'wave-mock: green')
process.exit(failed ? 1 : 0)
