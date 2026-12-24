// The project's knowledge: each document in the form it is written in, and beside it who changed and who read it in this
// wave. What has another form than its file asks for is shown as plain Markdown, and the rest beside it as it should be.
'use strict';

// The documents in their order: a bank of the board, or a file that has none.
const DOCS = ['agents', 'spec', 'decisions', 'contracts', 'wave', 'open', 'reds', 'rules', 'upkeep'];

// The bank `waves` is a folder; what it opens is this wave's plan.
WB.docOf = (bank) => (bank === 'waves' ? 'wave' : bank);
const bankOf = (doc) => (doc === 'wave' ? 'waves' : doc);
const docTitle = (doc) => WB.t(doc === 'spec' ? 'docs.spec' : 'bank.' + bankOf(doc));
function docFile(doc, run) {
  if (doc === 'spec') return 'SPEC.md';
  const [, file] = WB.BANKS.find(([k]) => k === bankOf(doc));
  return doc === 'wave' ? file + (run.wave || '…') + '.json' : file;
}

// What stands above the first `## ` and the parts below them: { title, blocks }.
function chapters(blocks) {
  const out = [{ title: '', blocks: [] }];
  for (const b of blocks) {
    if (b.type === 'heading' && b.level === 2) out.push({ title: b.text, blocks: [] });
    else if (b.type !== 'heading' || b.level !== 1) out[out.length - 1].blocks.push(b);
  }
  return [out[0], out.slice(1)];
}

// How many chapters are drawn at first; their blocks are as many together as those of a text without chapters.
const CHAPTERS_AT_ONCE = 300;

// The first chapters as elements: `make(chapter, elements of its blocks)` gives a list of them.
function someChapters(list, key, make) {
  const [first, rest] = WB.first(list, key, CHAPTERS_AT_ONCE), room = { blocks: WB.BLOCKS_AT_ONCE, rows: WB.ROWS_OF_ALL };
  const out = first.flatMap((c, i) => {
    const n = Math.min(room.blocks, c.blocks.length);
    room.blocks -= n;
    return make(c, WB.someBlocks(c.blocks, `${key}.${i}`, n, room));
  });
  return [...out, rest];
}

const introOf = (intro, key) => WB.el('div', { class: 'intro' }, WB.someBlocks(intro.blocks, key + '.intro'));

const DATED = /^(.*\S) *\((\d{4}-\d{2}-\d{2})\)$/;

// Decisions as cards, the newest first, and below them as plain text what has no date. `fresh(title)`: whether this wave
// wrote it.
function decisions(blocks, key, fresh) {
  const [intro, list] = chapters(blocks);
  const all = list.map((c, i) => ({ ...c, i, m: c.title.length < 500 ? DATED.exec(c.title) : null }));
  const cards = all.filter((c) => c.m), others = all.filter((c) => !c.m);
  if (!cards.length) return null;
  // Of one day, the later entry stands further down in the file.
  cards.sort((a, b) => (a.m[2] === b.m[2] ? b.i - a.i : a.m[2] < b.m[2] ? 1 : -1));
  const day = (d) => new Date(d + 'T12:00:00').toLocaleDateString(WB.LOCALES[WB.lang], { day: '2-digit', month: '2-digit', year: 'numeric' });
  return [
    ...someChapters([...cards, ...others], key, (c, body) => (c.m
      ? WB.el('section', { class: 'decision' + (fresh(c.title) ? ' new' : '') },
        WB.el('h4', {}, WB.inline(c.m[1]), WB.el('small', {}, day(c.m[2])), fresh(c.title) ? WB.tag('t-ok', WB.t('docs.new')) : null),
        body)
      : [WB.el('h3', {}, WB.inline(c.title)), ...body])),
    introOf(intro, key),
  ];
}

// Open points by group, each with the number of its points. Other text in a group stands between them.
function points(blocks, key) {
  const [intro, list] = chapters(blocks);
  if (!list.length) return null;
  const count = (c) => c.blocks.filter((b) => b.type === 'item').length;
  return [
    ...someChapters(list, key, (c, body) => [
      WB.el('h3', {}, WB.inline(c.title), WB.el('small', {}, String(count(c)))),
      ...(c.blocks.length ? body : [WB.dim(WB.t('docs.no_points'))])]),
    introOf(intro, key),
  ];
}

// A wave's plan: its goal and its lanes.
function plan(text, key) {
  let w;
  try {
    w = JSON.parse(text);
  } catch (e) {
    return [WB.el('div', { class: 'card warn' }, WB.t('docs.broken_plan')), WB.el('pre', {}, text)];
  }
  if (!w || typeof w.goal !== 'string' || !Array.isArray(w.lanes)) return [WB.el('pre', {}, text)];
  const row = (tag, r) => WB.el('tr', {}, ...r.map((x) => WB.el(tag, {}, x)));
  const [lanes, rest] = WB.first(w.lanes, key, CHAPTERS_AT_ONCE);
  return [
    title('docs.goal'), WB.el('p', {}, w.goal),
    title('panel.lanes'),
    WB.el('div', { class: 'wide' }, WB.el('table', {},
      WB.el('thead', {}, row('th', ['docs.lane', 'docs.task', 'docs.begins'].map((k) => WB.t(k)))),
      WB.el('tbody', {}, lanes.map((l) => row('td', [asText(l && l.id), asText(l && l.title), l && l.after ? WB.t('rack.after', { id: asText(l.after) }) : WB.t('docs.at_once')]))))),
    rest,
    ...lanes.filter((l) => l && l.text).map((l) => WB.el('details', {}, WB.el('summary', {}, WB.t('rack.lane', { id: asText(l.id) })), WB.el('div', { class: 'long' }, asText(l.text)))),
  ];
}

// The document as elements. `added`: the lines this wave added to it.
WB.document = function (doc, text, added) {
  const key = 'doc.' + doc;
  if (doc === 'wave') return plan(text, key);
  const own = { decisions: (b) => decisions(b, key, (name) => added.has('## ' + name)), open: (b) => points(b, key) }[doc];
  return (own && own(WB.blocks(text))) || WB.markdown(text, key);
};

const addedLines = (changes) => new Set(changes.flatMap((c) => (c.patch ? WB.readDiff(c.patch) : [])).filter((r) => r.look === 'add').map((r) => r.text.trim()));

function docRow(doc, o, run, changed) {
  const file = docFile(doc, run);
  return WB.el('div', { class: 'f' + (doc === o.key ? ' on' : '') },
    WB.el('button', { class: 'n', 'data-k': doc, onclick: () => openLarge({ view: 'doc', key: doc }) },
      WB.el('b', {}, docTitle(doc)), changed ? WB.tag('t-ok', WB.t('docs.changed')) : null),
    WB.el('div', { class: 'at' }, file));
}

VIEWS.doc = {
  params: ['key'],
  build: () => [WB.el('div', { class: 'lst' }), WB.el('div', { class: 'main md' }), WB.el('div', { class: 'side' })],
  draw(o, [list, main, side], info) {
    // Without a wave on the board, the documents are read through the newest one there was: they are the project's own.
    const run = (A.board && A.board.run) || A.runs[0], name = WB.t('docs.title');
    const doc = DOCS.includes(o.key) ? o.key : DOCS[0];
    if (!run) {
      onlyCard([list, main, side, info], main, 'no wave', WB.el('div', { class: 'card' }, WB.t('large.no_wave')));
      return name;
    }
    const get = (place, url, args) => want(place, ofRun(url, run.id, args), stampOfAll());
    const text = get('view:doc', '/api/document', { key: doc });
    const files = get('view:files', '/api/changes');
    const paths = files.status === 200 ? files.data.files.map((f) => f.path) : [];
    WB.fill(info, [text.rev, doc], () => (text.status === 200 && text.data.changed ? [WB.el('span', {}, WB.t('docs.last_changed', { t: WB.day(text.data.changed) }))] : []));
    WB.fill(list, [files.rev, doc, run.wave], () => DOCS.map((d) => docRow(d, { key: doc }, run, paths.includes(docFile(d, run)))));
    const file = text.status === 200 ? text.data.file : null;
    const some = file && paths.includes(file) ? get('view:patches', '/api/changes', { file }) : null;
    const changes = some && some.status === 200 ? some.data.changes : [];
    WB.fill(main, [text.rev, doc, some && some.rev], () => {
      const body = text.status !== 200 ? [noAnswer('view:doc', text)]
        : text.data.missing ? [WB.el('div', { class: 'card' }, WB.t('docs.missing', { file: text.data.file }))]
          : WB.document(doc, text.data.text, addedLines(changes));
      // Most documents begin with a heading of their own.
      const whole = body[0] && body[0].tagName === 'H2' ? body : [WB.el('h2', {}, docTitle(doc)), ...body];
      return [...whole, text.status === 200 && text.data.cut ? WB.el('div', { class: 'card warn' }, WB.t('docs.cut')) : null];
    });
    toTop(main, doc);
    const readers = [...((A.board && A.board.banks[bankOf(doc)]) || { readers: [] }).readers];
    WB.fill(side, [files.rev, some && some.rev, doc, readers], () => [
      title('docs.who_changed'),
      ...(files.status !== 200 ? [noAnswer('view:files', files)]
        : !some ? [WB.dim(WB.t('docs.nobody'))]
          : some.status !== 200 ? [noAnswer('view:patches', some)] : changeCards(some.data, false)),
      // The board counts who reads what lies in its banks; of other files nobody knows.
      ...(doc === 'spec' ? [] : [title('docs.who_read'), readers.length
        ? WB.el('div', { class: 'people' }, ...readers.map((id) => WB.person(WB.who(A.board, id)))) : WB.dim(WB.t('docs.nobody'))]),
    ]);
    toTop(side, doc);
    return name;
  },
};
