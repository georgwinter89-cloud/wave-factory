// The file a test stands in: beside the list, with the test's own lines marked and those a failure names.
'use strict';

// The height of a line in pixels, here and in the style sheet, which gets it as `--line`.
const LINE = 19;
// How long the keyboard must rest on a test before its file is asked for, in ms.
const KEYS_REST = 250;
// How many lines are drawn at first, and how many of them lie before the test. The rest comes on request.
const LINES_AT_ONCE = 600, LINES_BEFORE = 200;
// How many lines above the test stay in view.
const LINES_ABOVE = 3;

function askTestFile(key) {
  T.asks = key;
  drawLarge();
}

// In a narrow window the file lies over the list: then the keyboard goes to the way back.
function toTestFile([, list, side]) {
  if (list.offsetParent !== null) return;
  const back = [...side.querySelectorAll('[data-k]')].find((e) => e.dataset.k === 'back');
  if (back) back.focus();
}

// Back to the list alone, with the keyboard on the test it was on.
function closeTestFile() {
  T.file = false;
  drawLarge();
  if (large.view === 'tests') toChosen(large.columns[1]);
}

// The lines of this file that a failure names, `src/lib.rs:41:5`. A path can begin at the computer's root, at the project or
// at the crate.
function failedLines(message, path) {
  const out = new Set();
  for (const [, said, line] of String(message || '').matchAll(/([^\s:'"`()]+\.rs):(\d{1,7})/g)) {
    if (meantFile([{ path }], said) || path.endsWith('/' + said)) out.add(+line);
  }
  return out;
}

// The parts of the side column that hold the file: its head, and the text, which scrolls by itself.
const testFileParts = () => [WB.el('div', { class: 'file-head' }), WB.el('div', { class: 'code hidden', style: `--line:${LINE}px`, tabindex: 0, role: 'region' })];

function noTestFile([head_, code], key, say) {
  WB.fill(head_, key, say);
  WB.fill(code, 'none', () => []);
  code.classList.add('hidden');
  code.wbShows = undefined;
}

// The head: where the file lies and of what state it is.
function testFileHead(a, f, t, changed) {
  const { files, commit, exact } = a.data, set = (values) => () => { Object.assign(T, values); drawLarge(); };
  return [
    ...(files.length > 1 ? [WB.dim(WB.t('tests.file.several')), ...files.map((x, i) => WB.el('button', {
      class: 'path' + (x === f ? ' on' : ''), 'aria-pressed': String(x === f), 'data-k': 'place:' + i, onclick: set({ place: i }) }, x.path))]
      : [WB.el('div', { class: 'path' }, f.path)]),
    commit ? WB.dim(WB.t('tests.file.state', { commit })) : null,
    exact ? null : WB.el('div', { class: 'card warn' }, WB.t('tests.file.not_exact')),
    WB.el('div', { class: 'choice' },
      f.line ? WB.pick(WB.t('tests.file.how_much'), T.whole, [{ value: false, text: WB.t('tests.file.test') }, { value: true, text: WB.t('tests.file.whole') }],
        (value) => set({ whole: value })(), { key: 'much:' }) : null,
      changed ? WB.link(WB.t('tests.file.changes'), () => openLarge({ view: 'changes', file: f.path, by: '' }), { 'data-k': 'file.changes' }) : null),
  ];
}

// The lines as elements, from the first to the last one that is shown, with a button for more at each end.
function testFileLines(f, t, shown) {
  const lines = f.text.split('\n'), bad = failedLines(t.message, f.path);
  if (lines[lines.length - 1] === '') lines.pop();
  const { key, from, to, start, end } = shown(lines.length);
  const rest = (n, at) => { const more = A.more.get(key + at) || 0; return WB.rest(more + n, more, key + at); };
  const row = (text, i) => {
    const n = from + i, look = [n >= start && n <= end ? 'mine' : '', bad.has(n) ? 'bad' : ''].filter(Boolean).join(' ');
    return WB.el('div', { class: look }, WB.el('s', {}, n), text);
  };
  return [
    T.whole ? rest(from - 1, '.above') : null,
    ...lines.slice(from - 1, to).map(row),
    T.whole ? rest(lines.length - to, '.below') : null,
    f.cut && T.whole ? WB.el('div', { class: 'card warn' }, WB.t('tests.file.cut')) : null,
  ];
}

// Which lines of a file with `count` of them are drawn: `from` to `to`, and the test's own, `start` to `end`. `about`: the
// one to show first, the test's, else the first one that the failure names, else the file's.
function linesShown(f, t, count) {
  const key = `testfile.${t.key}.${f.path}`, start = f.line || 0, end = f.end || start;
  if (!T.whole && start && start <= count) return { key, from: start, to: Math.min(count, end), start, end };
  const more = (at) => A.more.get(key + at) || 0;
  const about = [start, ...[...failedLines(t.message, f.path)].sort((a, b) => a - b)].find((n) => n >= 1 && n <= count) || 1;
  const first = Math.max(1, about - LINES_BEFORE);
  return { key, from: Math.max(1, first - more('.above')), to: Math.min(count, first + LINES_AT_ONCE - 1 + more('.below')), start, end, about };
}

// Fills the parts with the file of the test `t`; empties them without one.
function drawTestFile(t, parts) {
  const [head_, code] = parts;
  if (!t) return noTestFile(parts, 'none', () => []);
  // Going through the list with the arrow keys, only the test on which they stop is asked for.
  const a = T.asks !== t.key ? { status: null, data: null, rev: 0 }
    : want('view:testfile', ofRun('/api/testfile', A.board.run.id, { crate: t.crate, target: t.target, name: t.name }), String(t.time));
  const f = a.status === 200 ? a.data.files[Math.min(T.place, a.data.files.length - 1)] : null;
  if (!f) {
    return noTestFile(parts, [a.rev, t.key], () => [a.status === 200 ? WB.el('div', { class: 'card' }, WB.t('tests.file.none')) : noAnswer('view:testfile', a, 'tests.file.none')]);
  }
  const files = want('view:files', ofRun('/api/changes', A.board.run.id), stampOfAll());
  const changed = files.status === 200 && files.data.files.some((x) => x.path === f.path);
  WB.fill(head_, [a.rev, T.place, T.whole, changed], () => testFileHead(a, f, t, changed));
  code.classList.remove('hidden');
  code.setAttribute('aria-label', f.path);
  let place = null;
  WB.fill(code, [a.rev, T.place, T.whole], () => testFileLines(f, t, (count) => (place = linesShown(f, t, count))));
  const shows = JSON.stringify([t.key, f.path, T.whole]);
  if (code.wbShows !== shows && place) code.scrollTop = Math.max(0, ((place.about || place.from) - place.from - LINES_ABOVE) * LINE);
  code.wbShows = shows;
}
