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

const changeTime = (c) => (c.commit ? WB.clock(c.time) + ' · ' + c.commit : WB.t('changes.open'));

// One change: who, when, the subject, and the diff. `room`: how many rows may still be drawn at once.
function changeCard(c, key, room, showPath) {
  const who = WB.who(A.board, c.agent, c.who);
  const rows = c.patch ? WB.readDiff(c.patch) : [];
  const n = Math.min(ROWS_EACH, room.rows);
  room.rows -= Math.min(n, rows.length);
  return WB.el('div', { class: 'change' },
    WB.el('div', { class: 'h' },
      WB.el('i', { style: 'background:' + who.color }), WB.person(who), WB.el('span', { class: 'what' }, c.subject || ''),
      WB.el('span', { class: 'at' }, changeTime(c))),
    showPath ? WB.el('div', { class: 'path' }, WB.link(c.path, () => openLarge({ view: 'changes', file: c.path, by: '' }))) : null,
    rows.length ? WB.diff(rows, key, n) : WB.el('div', { class: 'path sub' }, WB.t('changes.no_patch')),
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

function fileRow(f, o, shown) {
  const name = f.path.slice(f.path.lastIndexOf('/') + 1);
  return WB.el('div', { class: 'f' + (f === shown ? ' on' : '') },
    WB.el('button', { class: 'n', title: f.path, 'data-k': f.path, onclick: () => openLarge({ ...o, file: f.path }) },
      name, WB.el('span', {}, WB.el('span', { class: 'p' }, '+' + (f.added || 0)), ' ', WB.el('span', { class: 'm' }, '−' + (f.removed || 0)))),
    WB.el('div', { class: 'by' }, ...f.by.map((id) => WB.person(WB.who(A.board, id))),
      f.open ? WB.el('span', { class: 'sub' }, WB.t('changes.open')) : null));
}

function fileList(files, o, shown) {
  const out = [];
  let last = null;
  for (const f of files) {
    const dir = f.path.slice(0, Math.max(0, f.path.lastIndexOf('/')));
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
    const files = all.data.files.filter((f) => !o.by || f.by.includes(o.by));
    // Without a file: all of an agent's changes, or the first file of the wave.
    const meant = o.file ? meantFile(all.data.files, o.file) : null;
    const shown = files.includes(meant) ? meant : o.file || o.by ? null : files[0] || null;
    const missed = o.file && !shown ? WB.t('changes.not_this', { file: o.file }) : '';
    const sum = (what) => files.reduce((n, f) => n + (f[what] || 0), 0);
    fillInfo(info, [all.rev, o.by], () => [
      WB.el('span', {}, WB.t('changes.count', { n: files.length })),
      WB.el('span', { class: 'p' }, '+' + sum('added')), WB.el('span', { class: 'm' }, '−' + sum('removed')),
    ]);
    WB.fill(list, [all.rev, o.by, shown && shown.path], () => [
      o.by ? WB.el('div', { class: 'only' }, WB.t('changes.only', { who: WB.who(A.board, o.by).name }) + ' ',
        WB.link(WB.t('changes.everyone'), () => openLarge({ ...o, by: '' }), { 'data-k': 'all' })) : null,
      ...fileList(files, o, shown),
      all.data.cut ? WB.dim(WB.t('changes.list_cut')) : null,
    ]);
    if (!shown && !o.by) return WB.fill(main, ['nothing', all.rev, missed], () => [WB.el('div', { class: 'card' }, missed || WB.t('changes.none'))]);
    const args = { ...(shown ? { file: shown.path } : {}), ...(o.by ? { id: o.by } : {}) };
    const some = want('view:patches', ofRun('/api/changes', A.board.run.id, args), stampOfAll());
    WB.fill(main, [some.rev, args, missed], () => [
      missed ? WB.el('div', { class: 'card' }, missed) : null,
      shown ? WB.el('h3', { class: 'path' }, shown.path) : null,
      ...(some.status === 200 ? changeCards(some.data, !shown) : [noAnswer('view:patches', some)]),
    ]);
    toTop(main, args);
  },
};
