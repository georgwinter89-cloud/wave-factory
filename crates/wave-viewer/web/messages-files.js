// The page of messages in the large view, and its tab with the files: what the plan gave each lane, what lanes share, what the
// desk allowed on the way, and what of it the lanes' commits changed.
'use strict';

const fileLine = (f, more = null) => WV.el('div', { class: 'own-file' }, WV.el('code', {}, f.path),
  f.changed ? WV.el('em', { class: 'p' }, WV.t('talk.changed')) : null, more);

// A file that the desk allowed, with the way to the message that says so.
function allowedLine(f, m) {
  const at = WV.link(WV.t('talk.to_message', { t: WV.clock(m.at) }), () => openLarge({ view: 'messages', tab: '', show: '', with: '', n: String(m.n) }), { 'data-k': `allow:${m.n}:${f.path}` });
  return WV.el('div', { class: 'own-file rel' }, WV.el('code', {}, f.path), f.changed ? WV.el('em', { class: 'p' }, WV.t('talk.changed')) : null, WV.el('em', {}, at));
}

function laneFiles(board, lane, messages) {
  const about = board.L.about.get(lane.id) || {};
  const group = (key, rows) => (rows.length ? [WV.el('div', { class: 'g' }, WV.t(key)), ...rows] : []);
  const owned = lane.owned || [], shared = lane.shared || [];
  const allowed = lane.allowed.filter((f) => messages.has(f.n));
  return WV.el('div', { class: 'lane-files' },
    WV.el('div', { class: 'ttl' }, laneSquare(board, lane.id), ' ', WV.el('span', { style: 'color:' + WV.laneColor(board, lane.id) }, lane.id), about.title ? ' · ' + about.title : ''),
    lane.owned ? null : WV.dim(WV.t('talk.unknown')),
    lane.owned && !owned.length && !shared.length ? WV.dim(WV.t('talk.owns_none')) : null,
    group('talk.owned', owned.map((f) => fileLine(f))),
    group('talk.shared', shared.map((f) => fileLine(f, f.with ? WV.el('em', {}, WV.t('talk.shared_with', { who: f.with.join(', ') })) : null))),
    group('talk.allowed_files', allowed.map((f) => allowedLine(f, messages.get(f.n)))));
}

// What a lane changed although nobody gave it the file.
function foreignFiles(board, foreign) {
  if (!foreign) return [WV.dim(WV.t('talk.foreign.unknown'))];
  if (!foreign.length) return [WV.dim(WV.t('talk.foreign.none'))];
  return [title('talk.foreign'), ...WV.some(foreign, 'foreign', 60, (f) => WV.el('div', { class: 'own-file' }, laneSquare(board, f.lane),
    laneNamed(board, f.lane), placeLink(f.path)))];
}

function drawFiles(o, [side, main], info, a) {
  const board = A.board, { all } = board.talk, leaves = all.filter((m) => m.kind === 'allow');
  WV.fill(side, 'files', () => []);
  fillInfo(info, ['talk files', leaves.length, o], () => [
    talkTabs(o), leaves.length ? WV.el('span', { class: 'key' }, WV.t('talk.leaves', { n: leaves.length })) : null,
  ]);
  toTop(main, 'files');
  const no = noAnswer('view:messages', a);
  WV.fill(main, ['files', a.rev, leaves.length], () => {
    if (no) return [no];
    const messages = new Map(leaves.map((m) => [m.n, m])), { lanes, foreign, cut } = a.data;
    return [
      cut ? WV.el('div', { class: 'card warn' }, WV.t('talk.files_cut')) : null,
      lanes.length ? WV.el('div', { class: 'lanes' }, lanes.map((lane) => laneFiles(board, lane, messages))) : WV.dim(WV.t('talk.unknown')),
      WV.el('div', { class: 'foreign' }, foreignFiles(board, foreign)),
    ];
  });
}

VIEWS.messages = {
  // `n`: the message that a link leads to.
  params: ['tab', 'show', 'with', 'n'],
  build: () => [WV.el('div', { class: 'lst' }), WV.el('div', { class: 'main' })],
  draw(o, parts, info) {
    // The address can hold anything.
    if (!TALK_TABS.includes(o.tab)) o.tab = '';
    if (!Object.hasOwn(TALK_SHOW, o.show || '')) o.show = '';
    o.show = o.show || '';
    const board = A.board, run = board && board.run;
    $('large-body').classList.toggle('files', o.tab === 'files');
    if (!run) {
      onlyCard(parts, parts[1], 'no wave', WV.el('div', { class: 'card' }, WV.t('large.no_wave')));
      return WV.t('talk.title');
    }
    if (![...board.L.lanes, WV.INTEGRATOR, 'desk'].includes(o.with)) o.with = '';
    // Live, a message or a commit brings news.
    const news = A.mode === 'live' ? [stampOfAll(), board.talk.all.length, board.machines.git.commits].join('|') : '';
    const a = want('view:messages', ofRun('/api/messages', run.id), news);
    (o.tab === 'files' ? drawFiles : drawMessages)(o, parts, info, a);
    return WV.t('talk.title');
  },
};
