// An agent's report in words: what it answered, by kind. An answer of a shape nobody knows is shown as it came.
'use strict';

// What must be there for a kind to be shown as that kind.
const NEEDS = {
  map: ['map', 'string'], build: ['summary', 'string'], fix: ['summary', 'string'], find: ['findings', 'list'],
  scope: ['lanes', 'list'], branch: ['files', 'list'],
};
const isA = { string: (v) => typeof v === 'string', list: Array.isArray };
const items = (v) => (Array.isArray(v) ? v : []);
// A report is outside input: whatever stands where a text belongs becomes one.
const asText = (v) => (typeof v === 'string' ? v : v == null ? '' : JSON.stringify(v, null, 1));

const SEVERE = { high: 't-bad', medium: 't-mid', low: 't-low' };
const VERDICT = { fixed: 't-ok', rejected: 't-no', later: 't-mid', none: 't-no' };

// A place in the code, `src/lib.rs:41`; a click shows what the wave changed there.
const placeLink = (file, by) => WB.link(asText(file), () => openLarge({ view: 'changes', file: asText(file), by: by || '' }));

// `c`: { id: the agent's, whole: in the large view nothing is folded, key: for what is unfolded }.
const longText = (v, c, key) => WB.long(asText(v), c.key + key, c.whole);

function findingCard(f, v, c, key) {
  const known = f && typeof f.problem === 'string';
  return WB.el('div', { class: 'card' },
    WB.el('div', { class: 'q' },
      f && f.severity ? WB.tag(SEVERE[f.severity] || 't-no', WB.word('severity', asText(f.severity))) : null,
      f && f.file ? placeLink(f.file) : null),
    longText(known ? f.problem : f, c, key),
    known && f.fix ? WB.el('div', { class: 'fix' }, WB.el('b', {}, WB.t('report.fix')), longText(f.fix, c, key + '.fix')) : null,
    v ? WB.el('div', { class: 'ans' }, WB.tag(VERDICT[v.verdict] || 't-no', WB.word('verdict', asText(v.verdict))), longText(v.reason, c, key + '.why')) : null);
}

const section = (key, list) => (list.length ? [title(key), ...list] : []);
const none = (key) => [title(key), WB.dim(WB.t('report.none'))];

const NO_VERDICT = { verdict: 'none', reason: '' };
const numberOf = (f, i) => (f && Number.isInteger(f.n) ? f.n : i + 1);

// The findings a fixer was given, each with its verdict; a verdict on a finding nobody can show stands alone.
function verdicts(d, given, c) {
  const list = items(given), all = items(d.verdicts).filter((v) => v && typeof v === 'object');
  const numbers = new Set(list.map(numberOf));
  const cards = [
    ...list.map((f, i) => findingCard(f, all.find((v) => v.n === numberOf(f, i)) || NO_VERDICT, c, '.f' + i)),
    ...all.filter((v) => !numbers.has(v.n)).map((v, i) => findingCard({ problem: WB.t('report.finding', { n: asText(v.n) }) }, v, c, '.v' + i)),
  ];
  return section('report.verdicts', cards);
}

function work(d, c) {
  const texts = (list, key) => items(list).map((x, i) => WB.el('div', { class: 'item' }, longText(x, c, key + i)));
  const tests = items(d.tests).map((t) => WB.el('div', { class: 'item' }, WB.el('code', {}, asText(t && t.run)), WB.el('span', {}, asText(t && t.result))));
  const reds = items(d.reds).map((r, i) => WB.el('div', { class: 'card bad' },
    WB.el('code', {}, asText(r && r.test)), longText(r && r.message, c, '.red' + i),
    r && r.cause ? WB.el('div', { class: 'fix' }, WB.el('b', {}, WB.t('report.cause')), asText(r.cause)) : null));
  const asks = items(d.for_lanes).map((l, i) => WB.el('div', { class: 'item' },
    WB.el('b', {}, asText(l && l.lane) + ' '), WB.el('code', {}, asText(l && l.file)), longText(l && l.need, c, '.lane' + i)));
  const files = items(d.files), shared = new Set(items(d.shared_files));
  return [
    d.done === false ? WB.el('div', { class: 'card warn' }, WB.t('report.not_done')) : null,
    title('report.summary'), longText(d.summary, c, '.summary'),
    title('report.tests'), ...tests,
    WB.dim([asText(d.test_count), d.warnings == null ? '' : WB.t('report.warnings', { n: d.warnings })].filter(Boolean).join(' · ')),
    WB.link(WB.t('tests.open'), () => openLarge({ view: 'tests' })),
    ...(reds.length ? section('report.reds', reds) : none('report.reds')),
    ...(items(d.for_owner).length ? section('report.for_owner', [WB.el('div', { class: 'card warn' }, ...texts(d.for_owner, '.ask'))]) : none('report.for_owner')),
    ...section('report.for_lanes', asks),
    ...section('report.later', texts(d.later, '.later')),
    ...section('report.files', WB.some(files, c.key + '.files', c.whole ? 400 : 12, (f) => WB.el('div', { class: 'item' },
      placeLink(f, c.id), shared.has(f) ? WB.el('span', { class: 'sub' }, ' ' + WB.t('report.shared')) : null))),
    d.head ? WB.dim(WB.t('report.head', { commit: asText(d.head).slice(0, 12) })) : null,
  ];
}

const REPORTS = {
  map: (d, c) => [title('report.map'), c.whole ? WB.el('div', { class: 'md' }, ...WB.markdown(d.map, c.key + '.map')) : longText(d.map, c, '.map')],
  build: work,
  fix: (d, c, given) => [...verdicts(d, given, c), ...work(d, c)],
  find: (d, c, given, verdictOn) => (d.findings.length
    ? section('report.findings', d.findings.map((f, i) => findingCard(f, verdictOn(f), c, '.f' + i)))
    : [WB.el('div', { class: 'card' }, WB.t('out.no_findings'))]),
  scope: (d, c) => section('report.lanes', d.lanes.map((l, i) => WB.el('div', { class: 'card' },
    WB.el('b', {}, asText(l && l.id)), longText(items(l && l.files).map(asText).join('\n'), c, '.l' + i),
    l && l.error ? WB.el('div', { class: 'card bad' }, asText(l.error)) : null))),
  branch: (d, c) => [
    d.error ? WB.el('div', { class: 'card bad' }, asText(d.error)) : null,
    d.commit ? WB.dim(WB.t('report.head', { commit: asText(d.commit).slice(0, 12) })) : null,
    ...section('report.files', WB.some(d.files, c.key + '.files', c.whole ? 400 : 12, (f) => WB.el('div', { class: 'item' }, placeLink(f)))),
  ],
};

// The report's elements. `answer` is the server's; `verdictOn(finding)` what a fixer said to it, if there is one.
WB.report = function (answer, c, verdictOn = () => null) {
  const d = answer.data, need = NEEDS[answer.kind];
  const known = need && d && isA[need[1]](d[need[0]]);
  const body = known ? REPORTS[answer.kind](d, c, answer.findings_for, verdictOn) : [title('report.other'), WB.el('pre', {}, longText(d, c, '.other'))];
  return [answer.earlier ? WB.dim(WB.t('report.earlier')) : null, ...body].filter(Boolean);
};

// The fixer that answered this checker's findings: the last one of the same lane and round that is done.
function fixerOf(board, a, live) {
  if (a.role !== 'check') return null;
  const all = [...board.agents.values()].filter((x) => x.role === 'fix' && x.lane === a.lane && x.post === a.post);
  return all.filter((x) => board.agentState(x, live) === 'done').sort((x, y) => x.start - y.start).pop() || null;
}

// What that fixer said to a finding. Its list goes over all lenses, so the finding is found again by what it says.
const verdictsOf = (answer, lens) => (f) => {
  const given = items(answer.findings_for);
  const at = given.findIndex((g) => g && (g.lens === undefined || g.lens === lens) && f && g.file === f.file && g.problem === f.problem);
  if (at < 0) return null;
  return items(answer.data && answer.data.verdicts).find((v) => v && v.n === numberOf(given[at], at)) || NO_VERDICT;
};

// Asks for an agent's report for one place of the page, once it is there, and for the fixer's that answered it.
WB.askReport = function (place, board, a, live) {
  const r = { place, state: board.agentState(a, live), answer: null, fixed: null };
  if (r.state !== 'done') return r;
  const get = (part, agent) => want(place + part, ofRun('/api/report', board.run.id, { id: agent.id }), stampOf([agent]));
  r.answer = get(':report', a);
  const fixer = r.answer.status === 200 && r.answer.data.kind === 'find' ? fixerOf(board, a, live) : null;
  if (fixer) r.fixed = get(':verdicts', fixer);
  return r;
};

// The report's elements, or why there is none.
WB.reportPage = function (r, a, whole) {
  if (r.state === 'lost') return [WB.el('div', { class: 'card' }, WB.t('report.nothing'))];
  if (r.state !== 'done') return [WB.el('div', { class: 'card' }, WB.t(r.state === 'none' ? 'state.none' : 'report.not_yet'))];
  const no = noAnswer(r.place + ':report', r.answer, 'report.nothing');
  if (no) return [no];
  const { fixed } = r;
  const verdictOn = fixed && fixed.status === 200 ? verdictsOf(fixed.data, a.lens) : undefined;
  return [
    ...WB.report(r.answer.data, { id: a.id, whole, key: 'report.' + a.id }, verdictOn),
    // That the verdicts cannot be read is said; that a fixer has none is not worth a line.
    fixed && fixed.status !== null && fixed.status !== 404 ? noAnswer(r.place + ':verdicts', fixed) : null,
  ];
};

// A report with all the room it needs.
VIEWS.report = {
  params: ['agent'],
  build: () => [WB.el('div', { class: 'page' })],
  draw(o, [page]) {
    const b = A.board, a = b && b.agents.get(o.agent);
    if (!a) {
      WB.fill(page, 'gone', () => [WB.el('div', { class: 'card' }, WB.t('report.no_agent'))]);
      return WB.t('panel.report');
    }
    const r = WB.askReport('view', b, a, A.mode === 'live');
    WB.fill(page, [a.id, r.state, r.answer && r.answer.rev, r.fixed && r.fixed.rev], () => WB.reportPage(r, a, true));
    return WB.agentName(a);
  },
};
