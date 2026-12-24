// The project's knowledge: each document in the form it is written in, and beside it who changed and who read it in this
// wave. What has another form than its file asks for is shown as plain Markdown, and the rest beside it as it should be.
'use strict';

// The documents in their order: a bank of the board, or a file that has none.
const DOCS = ['agents', 'spec', 'decisions', 'contracts', 'wave', 'open', 'try', 'reds', 'rules', 'upkeep'];

// The bank `waves` is a folder; what it opens is this wave's plan.
WB.docOf = (bank) => (bank === 'waves' ? 'wave' : bank);
const bankOf = (doc) => ({ wave: 'waves', try: 'open' }[doc] || doc);
const docTitle = (doc) => WB.t(doc === 'try' ? 'docs.try' : 'bank.' + bankOf(doc));
function docFile(doc, run) {
  if (switchesOf(doc)) return NOTES[doc].file();
  // The server shows factory/SPEC.md as soon as there is one, with or without a point; else the project's own.
  if (doc === 'spec') return N.data && N.data.spec ? N.data.spec.file : 'SPEC.md';
  const [, file] = WB.BANKS.find(([k]) => k === bankOf(doc));
  return doc === 'wave' ? file + ((run && run.wave) || '…') + '.json' : file;
}

// The page with switches of a document, or nothing: many have none, and the notes may hold nothing for it.
const switchesOf = (doc) => (N.data && NOTES[doc] && NOTES[doc].has() ? NOTES[doc] : null);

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

// Groups of points, each with their number. Other text in a group stands between them.
const groupsOfPoints = (list, key) => someChapters(list, key, (c, body) => [
  WB.el('h3', {}, WB.inline(c.title), WB.el('small', {}, String(c.blocks.filter((b) => b.type === 'item').length))),
  ...(c.blocks.length ? body : [WB.dim(WB.t('docs.no_points'))])]);

function points(blocks, key) {
  const [intro, list] = chapters(blocks);
  return list.length ? [...groupsOfPoints(list, key), introOf(intro, key)] : null;
}

// The cells of a lane in a wave's plan. A lane that the owner took out stays in the file, and begins never.
function laneCells(l) {
  if (!l) return ['', '', ''];
  const spec = items(l.spec).map(asText).join(', ');
  return [asText(l.id), [asText(l.title), spec ? small(WB.t('notes.lane.spec', { ids: spec })) : null],
    l.off === true ? WB.t('notes.lane.out') : l.after ? WB.t('rack.after', { id: asText(l.after) }) : WB.t('docs.at_once')];
}

// A wave's plan: its goal and its lanes, and the tasks of those that are in it.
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
      WB.el('tbody', {}, lanes.map((l) => row('td', laneCells(l)))))),
    rest,
    ...lanes.filter((l) => l && l.text && l.off !== true).map((l) => WB.el('details', {}, WB.el('summary', {}, WB.t('rack.lane', { id: asText(l.id) })), WB.el('div', { class: 'long' }, asText(l.text)))),
  ];
}

// The document as elements. `added`: the lines this wave added to it.
WB.document = function (doc, text, added) {
  const key = 'doc.' + doc;
  if (doc === 'wave') return plan(text, key);
  const open = (b) => points(b, key), own = { decisions: (b) => decisions(b, key, (name) => added.has('## ' + name)), open, try: open }[doc];
  return (own && own(WB.blocks(text))) || WB.markdown(text, key);
};

const addedLines = (changes) => new Set(changes.flatMap((c) => (c.patch ? WB.readDiff(c.patch) : [])).filter((r) => r.look === 'add').map((r) => r.text.trim()));

function docRow(doc, o, run, changed) {
  const n = switchesOf(doc) ? NOTES[doc].waits() : 0, says = WB.t('notes.waits', { n });
  return WB.el('div', { class: 'f' + (doc === o.key ? ' on' : '') },
    WB.el('button', { class: 'n', 'data-k': doc, 'aria-current': doc === o.key ? 'page' : null, onclick: () => openLarge({ view: 'doc', key: doc }) },
      WB.el('b', {}, docTitle(doc)), changed ? WB.tag('t-ok', WB.t('docs.changed')) : null,
      n ? WB.el('span', { class: 'waiting', role: 'img', title: says, 'aria-label': says }, String(n)) : null),
    WB.el('div', { class: 'at' }, docFile(doc, run)));
}

VIEWS.doc = {
  params: ['key'],
  opened: openNotes,
  build: () => [WB.el('div', { class: 'lst' }), WB.el('div', { class: 'main md' }), WB.el('div', { class: 'side' })],
  draw(o, columns, info) {
    // Without a wave on the board, the documents are read through the newest one there was: they are the project's own. The
    // switches need none.
    const run = (A.board && A.board.run) || A.runs[0] || null, name = WB.t('docs.title'), [, main] = columns;
    const doc = DOCS.includes(o.key) ? o.key : DOCS[0];
    if (!run && !DOCS.some(switchesOf)) {
      onlyCard([...columns, info], main, 'no wave', WB.el('div', { class: 'card' }, WB.t('large.no_wave')));
      return name;
    }
    this.fill(doc, run, columns, info);
    return name;
  },
  fill(doc, run, [list, main, side], info) {
    const switches = switchesOf(doc), waits = !!NOTES[doc] && N.status === null;
    // Without a run nothing but the notes can be asked for. A click changes the files, so all of it is asked for again then.
    const get = (place, url, args) => (run ? want(place, ofRun(url, run.id, args), stampOfAll() + '|' + N.version) : NOT_ASKED);
    // The plan of a wave that has not started is not the one of the wave on the board, which the document would be.
    const planned = doc === 'wave' && (waits || !!switches);
    const text = planned ? NOT_ASKED : get('view:doc', '/api/document', { key: doc === 'try' ? 'open' : doc });
    const files = get('view:files', '/api/changes');
    const paths = files.status === 200 ? files.data.files.map((f) => f.path) : [];
    const known = text.status === 200, notes = NOTES[doc] ? N.rev : 0;
    WB.fill(info, [text.rev, doc], () => (known && text.data.changed ? [WB.el('span', {}, WB.t('docs.last_changed', { t: WB.day(text.data.changed) }))] : []));
    WB.fill(list, [files.rev, doc, run && run.wave, N.rev], () => DOCS.map((d) => docRow(d, { key: doc }, run, paths.includes(docFile(d, run)))));
    const file = known ? text.data.file : switches ? switches.file() : null;
    const some = file && paths.includes(file) ? get('view:patches', '/api/changes', { file }) : null;
    const changes = some && some.status === 200 ? some.data.changes : [];
    WB.fill(main, [text.rev, doc, some && some.rev, notes, !!run], () => {
      const heading = WB.el('h2', {}, docTitle(doc));
      if (waits) return [heading, WB.dim(WB.t('panel.loading'))];
      const cards = NOTES[doc] ? noteCards(doc, !!switches) : [];
      if (switches) return [heading, ...cards, ...switches.draw(known && !text.data.missing ? text.data.text : null)];
      if (!run) return [heading, ...cards, WB.el('div', { class: 'card' }, WB.t('large.no_wave'))];
      const body = !known ? [noAnswer('view:doc', text)]
        : text.data.missing ? [WB.el('div', { class: 'card' }, WB.t('docs.missing', { file: text.data.file }))]
          : WB.document(doc, text.data.text, addedLines(changes));
      // Most documents begin with a heading of their own.
      const [first, ...rest] = body[0] && body[0].tagName === 'H2' ? body : [heading, ...body];
      return [first, ...cards, ...rest, known && text.data.cut ? WB.el('div', { class: 'card warn' }, WB.t('docs.cut')) : null];
    });
    toTop(main, switches ? [doc, N.filter] : [doc]);
    const readers = [...((A.board && A.board.banks[bankOf(doc)]) || { readers: [] }).readers];
    // The board counts who reads what lies in its banks. A project from before has its specification at another place.
    const counted = doc !== 'spec' || file === 'factory/SPEC.md';
    WB.fill(side, [files.rev, some && some.rev, doc, counted, readers, notes, !!run], () => [
      ...(switches ? ownChanges() : []),
      ...(run ? [title('docs.who_changed'),
        ...(files.status !== 200 ? [noAnswer('view:files', files)]
          : !some ? [WB.dim(WB.t('docs.nobody'))]
            : some.status !== 200 ? [noAnswer('view:patches', some)] : changeCards(some.data, false)),
        ...(!counted ? [] : [title('docs.who_read'), readers.length
          ? WB.el('div', { class: 'people' }, ...readers.map((id) => WB.person(WB.who(A.board, id)))) : WB.dim(WB.t('docs.nobody'))])] : []),
    ]);
    toTop(side, doc);
  },
};
