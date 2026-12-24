// What the wave changed: every file with who changed it, and the changes of one file or one agent in their order.
'use strict';

// The rows of patches drawn at first: per change, and for all of them together. The rest comes on request.
const ROWS_EACH = 200, ROWS_ALL = 1200;

// The file of the wave that somebody means, or null. A path from an agent's call or a report can end with a line number and
// begin with the worktree, `wt/<name>/`. Only of a path from the computer's root is the beginning not known: there the
// longest of the wave's paths that it ends with counts. Of any other one that would be a guess, and `docs/README.md` is not
// `README.md`.
function meantFile(files, wanted) {
  const path = wanted.replace(/:\d+(?:[:-]\d+)*$/, ''), inside = path.replace(/^wt\/[^/]+\//, '');
  const exact = files.find((f) => f.path === path) || files.find((f) => f.path === inside);
  if (exact || !/^~?\//.test(path)) return exact || null;
  return files.filter((f) => path.endsWith('/' + f.path)).sort((a, b) => b.path.length - a.path.length)[0] || null;
}

// Commits that nobody can be named for have an empty name in the server's answers. An empty choice means everybody, so the
// address and the list say this instead.
const NOBODY = 'nobody';
const chosenBy = (id) => id || NOBODY;
const askedBy = (by) => (by === NOBODY ? '' : by);

// Who changed something. A test without a name was run by hand; a commit without one is only not known.
const author = (id, label) => (id || label ? WB.who(A.board, id, label) : { ...WB.who(A.board, null, ''), name: WB.t('changes.nobody') });

const changeTime = (c) => (c.commit ? WB.clock(c.time) + ' · ' + c.commit : WB.t('changes.open'));

// One change: who, when, the subject, and the diff. `room`: how many rows may still be drawn at once.
function changeCard(c, key, room, showPath) {
  const who = author(c.agent, c.who);
  const rows = c.patch ? WB.readDiff(c.patch) : [];
  const n = Math.min(ROWS_EACH, room.rows);
  room.rows -= Math.min(n, rows.length);
  const pictures = WB.pictures(c.picture, c.path);
  return WB.el('div', { class: 'change' },
    WB.el('div', { class: 'h' },
      WB.el('i', { style: 'background:' + who.color }), WB.person(who), WB.el('span', { class: 'what' }, c.subject || ''),
      WB.el('span', { class: 'at' }, changeTime(c))),
    showPath ? WB.el('div', { class: 'path' }, WB.link(c.path, () => openLarge({ view: 'changes', file: c.path, by: '' }))) : null,
    pictures,
    rows.length ? WB.diff(rows, key, n) : pictures ? null : WB.el('div', { class: 'path sub' }, WB.t('changes.no_patch')),
    c.cut ? WB.el('div', { class: 'path sub' }, WB.t('changes.cut')) : null);
}

function changeCards(data, showPath) {
  const room = { rows: ROWS_ALL };
  return [
    ...data.changes.map((c, i) => changeCard(c, `change.${i}.${c.commit}.${c.path}`, room, showPath)),
    data.changes.length ? null : WB.el('div', { class: 'card' }, WB.t('changes.none')),
    data.cut ? WB.el('div', { class: 'card warn' }, WB.t('changes.all_cut')) : null,
  ];
}

// The ways to sort the files, each { value(file), down: whether it begins with the largest }. By folder means as the server
// sends them.
const fileName = (path) => path.slice(path.lastIndexOf('/') + 1);
const folderOf = (path) => path.slice(0, Math.max(0, path.lastIndexOf('/')));
const FILE_SORTS = {
  folder: { value: null },
  name: { value: (f) => fileName(f.path) },
  lines: { value: (f) => (f.added || 0) + (f.removed || 0), down: true },
  time: { value: (f) => f.time || null, down: true },
  who: { value: (f) => f.by.map((id) => author(id).name).join(', ') || null },
};
const C = { sort: WB.sortOf('changes', Object.keys(FILE_SORTS)), key: '', files: [] };

// The files of the wave, or of one agent, as the list shows them. Sorted once per answer and choice.
function sortedFiles(all, by) {
  const key = JSON.stringify([all.rev, by, C.sort, WB.lang]);
  if (C.key === key) return C.files;
  const files = all.data.files.filter((f) => !by || f.by.includes(askedBy(by)));
  const { value } = FILE_SORTS[C.sort.by], falls = WB.falls(FILE_SORTS, C.sort);
  C.files = value ? WB.sorted(files, value, falls) : falls ? files.reverse() : files;
  C.key = key;
  return C.files;
}

// Whose changes the list shows. Somebody who changed nothing can be chosen too, from the agent's panel.
function whoBar(o, files) {
  const ids = new Set([...files.flatMap((f) => f.by), ...(o.by ? [askedBy(o.by)] : [])]);
  if (ids.size < 2 && !o.by) return null;
  const select = WB.el('select', { 'data-k': 'by', 'aria-label': WB.t('changes.whose'), onchange: (e) => openLarge({ ...o, file: '', by: e.target.value }) },
    WB.el('option', { value: '' }, WB.t('changes.by_all')), ...[...ids].map((id) => WB.el('option', { value: chosenBy(id) }, author(id).name)));
  select.value = o.by;
  return WB.el('div', { class: 'sort' }, select);
}

// What the list says while it shows the changes of one alone.
const ONLY = { desk: 'changes.only_desk', [NOBODY]: 'changes.only_nobody' };
const onlyOf = (by) => (Object.hasOwn(ONLY, by) ? WB.t(ONLY[by]) : WB.t('changes.only', { who: author(by).name }));

// The choice above the list. The file that is shown stays, also where only its place at the top had chosen it.
function sortBar(o, shown) {
  const { by, turned } = C.sort, falls = WB.falls(FILE_SORTS, C.sort);
  const set = (values) => {
    C.sort = { ...C.sort, ...values };
    WB.keepSort('changes', C.sort);
    if (shown) openLarge({ ...o, file: shown.path }); else drawLarge();
  };
  const select = WB.el('select', { 'data-k': 'sort', 'aria-label': WB.t('changes.sort'), onchange: (e) => set({ by: e.target.value, turned: false }) },
    ...Object.keys(FILE_SORTS).map((k) => WB.el('option', { value: k }, WB.t('changes.sort.' + k))));
  select.value = by;
  const says = WB.t(falls ? 'sort.falls' : 'sort.rises');
  return WB.el('div', { class: 'sort' }, select, WB.el('button', { 'data-k': 'turn', title: says, 'aria-label': says, onclick: () => set({ turned: !turned }) }, falls ? '↓' : '↑'));
}

function fileRow(f, o, shown) {
  const byFolder = C.sort.by === 'folder', name = fileName(f.path);
  return WB.el('div', { class: 'f' + (f === shown ? ' on' : '') },
    WB.el('button', { class: 'n', title: f.path, 'data-k': f.path, onclick: () => openLarge({ ...o, file: f.path }) },
      name, byFolder ? null : WB.el('small', {}, folderOf(f.path) || './'), WB.el('span', {}, WB.el('span', { class: 'p' }, '+' + (f.added || 0)), ' ', WB.el('span', { class: 'm' }, '−' + (f.removed || 0)))),
    WB.el('div', { class: 'by' }, ...f.by.map((id) => WB.person(author(id))),
      f.open ? WB.el('span', { class: 'sub' }, WB.t('changes.open')) : null));
}

function fileList(files, o, shown) {
  if (C.sort.by !== 'folder') return files.map((f) => fileRow(f, o, shown));
  const out = [];
  let last = null;
  for (const f of files) {
    const dir = folderOf(f.path);
    if (dir !== last) out.push(WB.el('div', { class: 'dir' }, dir || './'));
    last = dir;
    out.push(fileRow(f, o, shown));
  }
  return out;
}

VIEWS.changes = {
  params: ['file', 'by'],
  build: () => [WB.el('div', { class: 'lst' }), WB.el('div', { class: 'main' })],
  draw(o, [list, main], info) {
    const all = answerFor([list, main, info], main, 'view:files', '/api/changes');
    if (all) this.fill(o, all, list, main, info);
    return WB.t('changes.title');
  },
  fill(o, all, list, main, info) {
    const files = sortedFiles(all, o.by);
    // Without a file: all of an agent's changes, or the first file of the wave.
    const meant = o.file ? meantFile(all.data.files, o.file) : null;
    const shown = files.includes(meant) ? meant : o.file || o.by ? null : files[0] || null;
    const missed = o.file && !shown ? WB.t('changes.not_this', { file: o.file }) : '';
    const sum = (what) => files.reduce((n, f) => n + (f[what] || 0), 0);
    fillInfo(info, [all.rev, o.by], () => [
      WB.el('span', {}, WB.t('changes.count', { n: files.length })),
      WB.el('span', { class: 'p' }, '+' + sum('added')), WB.el('span', { class: 'm' }, '−' + sum('removed')),
    ]);
    WB.fill(list, [all.rev, o.by, shown && shown.path, C.sort], () => [
      whoBar(o, all.data.files),
      files.length > 1 ? sortBar(o, shown) : null,
      o.by ? WB.el('div', { class: 'only' }, onlyOf(o.by) + ' ',
        WB.link(WB.t('changes.everyone'), () => openLarge({ ...o, by: '' }), { 'data-k': 'all' })) : null,
      ...fileList(files, o, shown),
      all.data.cut ? WB.dim(WB.t('changes.list_cut')) : null,
    ]);
    if (!shown && !o.by) return WB.fill(main, ['nothing', all.rev, missed], () => [WB.el('div', { class: 'card' }, missed || WB.t('changes.none'))]);
    const args = { ...(shown ? { file: shown.path } : {}), ...(o.by ? { id: askedBy(o.by) } : {}) };
    const some = want('view:patches', ofRun('/api/changes', A.board.run.id, args), stampOfAll());
    WB.fill(main, [some.rev, args, missed], () => [
      missed ? WB.el('div', { class: 'card' }, missed) : null,
      shown ? WB.el('h3', { class: 'path' }, shown.path) : null,
      ...(some.status === 200 ? changeCards(some.data, !shown) : [noAnswer('view:patches', some)]),
    ]);
    toTop(main, args);
  },
};
