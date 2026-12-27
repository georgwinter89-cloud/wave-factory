// The script itself and its arguments (SPEC.md 4.1). Part of wave-mock.mjs.
import vm from 'node:vm'
import { argsOf, check, equal, misfits, newContext, run, sample, source } from './harness.mjs'

// ---- The script.
{
  const literal = source.match(/^export const meta = (\{[\s\S]*?\n\})/)[1]
  const bare = literal.replace(/'(?:[^'\\\n]|\\.)*'/g, '').replace(/[a-zA-Z]+(?=:)/g, '')
  equal('meta is a pure literal: keys and quoted texts, nothing to calculate', bare.replace(/[{}[\]:,\s]/g, ''), '')
  const meta = new Function('return ' + literal)()
  equal('meta names the wave', meta.name, 'wave')
  equal('meta lists the six phases', meta.phases.map(p => p.title), ['Scout', 'Build', 'Check', 'Fix', 'Integrate', 'Post'])
  const banned = source.match(/Date\.now|Math\.random|new Date\b|\brequire\(|^\s*import[\s(]|\bfetch\(/m)
  check('no clock, randomness or imports', !banned, banned)
}

// ---- The harness: what it does not hold, no test below holds.
{
  const inside = code => { try { return vm.runInContext(code, newContext()) } catch (e) { return e.message } }
  equal('the script sees nothing of Node', ['process', 'performance', 'setTimeout', 'require', 'fetch', 'console', 'Buffer'].filter(n => inside('typeof ' + n) !== 'undefined'), [])
  equal('and no clock or randomness', ['Date.now()', 'new Date', 'Date()', 'Math.random()'].filter(c => !/does not exist in a workflow/.test(inside(c))), [])
  equal('a date that is given is fine', inside('new Date(0).getTime()'), 0)

  const schema = { type: 'object', required: ['n', 'kind', 'list'], properties: { n: { type: 'integer' }, kind: { type: 'string', enum: ['a', 'b'] }, list: { type: 'array', items: { type: 'string' } } } }
  equal('an answer that fits its schema', misfits({ n: 1, kind: 'a', list: ['x'] }, schema), [])
  equal('an answer that does not', misfits({ n: '1', kind: 'c', more: 1 }, schema), ['answer.list is missing', 'answer.n is string, not integer', 'answer.kind is "c", not one of a,b', 'answer.more is not in the schema'])
  equal('a list with a wrong entry', misfits({ n: 1, kind: 'a', list: [null] }, schema), ['answer.list[0] is null, not string'])
}

// ---- Bad arguments throw with the field's name before any agent starts.
{
  const set = (path, value) => a => {
    const keys = path.split('.')
    const last = keys.pop()
    keys.reduce((o, k) => o[k], a)[last] = value
    return a
  }
  const cases = [
    ['args', 'full', () => undefined], ['args', 'full', a => JSON.stringify(a)], ['args', 'full', a => [a]],
    ...['wave', 'size', 'goal', 'base', 'lanes', 'project', 'integrator', 'scout_model', 'jobs', 'lenses', 'devices', 'has_gate_b'].map(k => ['args.' + k, 'full', a => { delete a[k]; return a }]),
    ...['name', 'main', 'root', 'factory', 'language'].map(k => ['args.project.' + k, 'small', a => { delete a.project[k]; return a }]),
    ...['id', 'title', 'areas', 'owned', 'text', 'after', 'shared', 'branch', 'worktree', 'ports'].map(k => [`args.lanes[1].${k}`, 'lean', a => { delete a.lanes[1][k]; return a }]),
    ['args.wave', 'full', set('wave', 'a wave')], ['args.wave', 'full', set('wave', '001-Parser')],
    ['args.size', 'full', set('size', 'huge')], ['args.base', 'full', set('base', 'main')], ['args.base', 'full', set('base', 'abc1234')],
    ['args.project.root', 'full', set('project.root', 'linkcheck')], ['args.project.root', 'full', set('project.root', '/home/alice/linkcheck/')], ['args.project.factory', 'full', set('project.factory', 'factory')],
    ['args.lanes', 'full', set('lanes', [])], ['args.lanes[0]', 'full', set('lanes', ['PA'])],
    ['args.lanes', 'small', set('lanes', sample().lanes)], ['args.integrator', 'small', set('integrator', sample().integrator)],
    ['args.integrator', 'lean', set('integrator', null)], ['args.integrator.id', 'lean', set('integrator.id', 'XX')],
    ['args.integrator.branch', 'lean', set('integrator.branch', 'int/002-cache')], ['args.integrator.worktree', 'lean', set('integrator.worktree', '/home/alice/linkcheck-wt/001-parser-PA')],
    ['args.lanes[1].id', 'lean', set('lanes.1.id', 'fetch')], ['args.lanes[1].id', 'lean', set('lanes.1.id', 'IN')], ['args.lanes[0].id', 'lean', set('lanes.1.id', 'PA')],
    ['args.lanes[1].owned', 'lean', set('lanes.1.owned', [])], ['args.lanes[1].ports', 'lean', set('lanes.1.ports', [20100, 20199])],
    // A lane without points is no mistake (wave-texts.mjs): args of an earlier version have none.
    ...[null, 'S2', { id: 'S2', text: 'x' }].map(v => ['args.lanes[1].points', 'lean', set('lanes.1.points', v)]),
    ['args.lanes[0].points[1]', 'lean', set('lanes.0.points.1', 'S11')],
    ...[undefined, 7, '7', 's1', 'S0', 'S01', 'S1 ', 'S'].map(v => ['args.lanes[0].points[1].id', 'lean', set('lanes.0.points.1.id', v)]), ['args.lanes[0].points[1].id', 'lean', set('lanes.0.points.1.id', 'S2')],
    ...[undefined, ' '].map(v => ['args.lanes[0].points[1].text', 'lean', set('lanes.0.points.1.text', v)]),
    ['args.lanes[2].after', 'lean', set('lanes.2.after', 'ZZ')], ['args.lanes[0].after', 'lean', set('lanes.0.after', 'RE')], ['args.lanes[1].after', 'lean', set('lanes.1.after', 'FE')],
    // Where agents write: never the main branch, never the owner's checkout.
    ['args.lanes[0].branch', 'small', set('lanes.0.branch', 'main')], ['args.lanes[1].branch', 'lean', set('lanes.1.branch', 'lane/PA-001-parser')],
    ...['/home/alice/linkcheck', 'linkcheck-wt/001-parser-PA', '/home/alice/linkcheck-wt/001-parser-FE', '/home/alice/linkcheck/wt/001-parser-PA',
      '/home/alice/x/../linkcheck/001-parser-PA', '/home/alice/./linkcheck/001-parser-PA', '/home/alice//linkcheck/001-parser-PA'].map(w => ['args.lanes[0].worktree', 'small', set('lanes.0.worktree', w)]),
    ['args.jobs', 'full', set('jobs', 0)],
    ['args.lenses[0].key', 'full', set('lenses.0.key', 'safety')], ['args.lenses[0].key', 'full', set('lenses.0.key', 'My Lens')], ['args.lenses[1].key', 'full', a => { a.lenses.push(a.lenses[0]); return a }], ['args.lenses[0].text', 'full', set('lenses.0.text', '')],
    ['args.have', 'full', set('have', [])], ['args.notes', 'full', set('notes', 'read it')], ['args.notes["build PA"]', 'full', set('notes', { 'build PA': ' ' })],
    ['args.lost', 'full', set('lost', 'scout PA')], ['args.lost', 'full', set('lost', [1])],
    ['args.devices[0].name', 'full', a => { delete a.devices[0].name; return a }], ['args.devices[0].note', 'full', a => { delete a.devices[0].note; return a }],
    // None of the three is there at all in args of an earlier version (wave-texts.mjs).
    ...[null, 'pandoc', { name: 'pandoc', note: '' }].map(v => ['args.programs', 'full', set('programs', v)]), ['args.programs[0]', 'full', set('programs', ['pandoc'])],
    ['args.programs[0].name', 'full', set('programs.0.name', ' ')], ['args.programs[0].note', 'full', a => { delete a.programs[0].note; return a }],
    ...['has_build_rules', 'has_upkeep'].flatMap(k => [null, 'yes'].map(v => ['args.' + k, 'full', set(k, v)])),
    ...[null, 'linux', 'macOS'].map(v => ['args.system', 'full', set('system', v)]),
  ]
  const wrong = []
  for (const [i, [field, size, change]] of cases.entries()) {
    const args = change(argsOf(size))
    let message = 'no error'
    let started = 0
    try { await run(args, new Proxy({}, { has: () => { started++; return false } })) } catch (e) { message = e.message }
    if (!message.startsWith(`wave: ${field} `) || started) wrong.push([i, field, message, started])
  }
  equal(`${cases.length} bad arguments, each named at once`, wrong, [])
}
