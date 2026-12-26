// What the lanes and the desk of a wave wrote to each other: what of it waits for an answer, the card on the board, and the
// page's tab with the messages. Nobody writes or answers one from here.
'use strict';

// The messages up to the play head, in the order in which they were written.
WV.Talk = class {
  constructor() {
    this.all = [];
    this.asks = new Map();
    // The answers to each question, by its number.
    this.answers = new Map();
    this.lit = NEVER;
  }

  add(m) {
    this.all.push(m);
    if (m.kind === 'ask') this.asks.set(m.n, m);
    if (m.re != null) this.answers.set(m.re, [...(this.answers.get(m.re) || []), m]);
  }

  // Whether a message is a question without an answer.
  isOpen(m) {
    return m.kind === 'ask' && !this.answers.has(m.n);
  }

  // Those questions, the oldest first.
  open() {
    return [...this.asks.values()].filter((m) => this.isOpen(m));
  }
};

// Once a wave is over nobody waits any more, also for an answer that never came.
WV.waiting = (board) => (board.isOver(board.t) ? [] : board.talk.open());

const TALK_COLORS = { ask: WV.STATES.idle, allow: '#ffd84a' };
WV.talkColor = (kind) => TALK_COLORS[kind] || WV.KINDS.msg;

// Whom a message names as its sender's lane or its receiver: a lane, the integrator, the desk, or everybody.
WV.talkName = (id) => (id === WV.INTEGRATOR ? WV.t('role.integrate') : { desk: WV.t('part.desk'), all: WV.t('talk.everybody') }[id] || WV.t('rack.lane', { id }));
// The same where there is little room.
const shortTalk = (id) => (id === 'desk' ? WV.t('part.desk') : id);

// `1 question waits: HT asks CL, for 2 min 10 s`; of several the one that has waited longest.
function waitLine(board, open) {
  const { at, lane, to } = open[0];
  return WV.t('talk.waits', { n: open.length, who: shortTalk(lane), whom: shortTalk(to), time: WV.span(board.t - at) });
}

// What the card says below its title: `hot` while somebody waits.
WV.talkLine = function (board) {
  const open = board.talk.open(), hot = WV.waiting(board).length > 0;
  if (hot) return { hot, text: waitLine(board, open) };
  if (open.length) return { hot, text: WV.t('talk.unanswered', { n: open.length }) };
  return { hot, text: WV.t(board.talk.all.length ? 'talk.quiet' : 'talk.none') };
};

WV.drawTalk = function (ctx, p, board, now) {
  const { all, lit: since } = board.talk, { hot, text } = WV.talkLine(board), lit = WV.fade(since, now, 2000);
  const color = hot ? WV.STATES.idle : '#ffffff';
  WV.chip(ctx, p.x, p.y, p.w, p.h, { r: 8, edge: hot || lit ? color : '#2f4a40', edgeW: hot ? 1.6 : 1 + lit });
  if (hot || lit) WV.shine(ctx, p.cx, p.cy, p.w * 0.6, color, Math.max(hot ? 0.16 : 0, 0.25 * lit));
  WV.text(ctx, WV.label(p), p.x + 14, p.y + 23, 16, all.length ? '#fff' : '#cfe8dc', { bold: true, max: 200 });
  if (all.length) WV.text(ctx, WV.t('talk.count', { n: all.length }), p.x + p.w - 14, p.y + 23, 12.5, '#cfe8dc', { align: 'right', max: 160 });
  if (hot) WV.led(ctx, p.x + 18, p.y + 46, 4, color, 0.6 + 0.4 * Math.sin(now / 250));
  WV.text(ctx, text, p.x + (hot ? 29 : 14), p.y + 46, 12, hot ? '#ffd89a' : WV.SILK, { max: p.w - (hot ? 43 : 28) });
};

// ---- the page ----
const TALK_TABS = ['', 'files'];
// What the list can show, each by whether a message is one of it.
const TALK_SHOW = {
  '': () => true,
  open: (m, board) => board.talk.isOpen(m),
  ask: (m) => m.kind === 'ask',
  tell: (m) => m.kind === 'tell',
  allow: (m) => m.kind === 'allow',
};
const TALK_WORDS = { '': 'talk.show.all', open: 'talk.show.open', ask: 'talk.show.ask', tell: 'talk.show.tell', allow: 'talk.show.allow' };

// A message to everybody is one to each lane, to the integrator and to the desk, as `wave-factory talk` delivers it.
const isOf = (m, id) => m.lane === id || m.to === id || m.to === 'all';

// Outside input as text; only words in backticks become code.
const talkText = (text) => WV.el('div', { class: 'txt' }, text.split(/`([^`\n]+)`/).map((part, i) => (i % 2 ? WV.el('code', {}, part) : part)));

// A phrase whose values are elements: `{files}` can stand at another place in each language.
const phraseOf = (key, parts) => WV.t(key, Object.fromEntries(Object.keys(parts).map((k) => [k, `\u0000${k}\u0000`])))
  .split('\u0000').map((part, i) => (i % 2 ? parts[part] : part));

const laneSquare = (board, id) => WV.el('i', { class: 'sq', style: 'background:' + WV.laneColor(board, id) });
const laneNamed = (board, id) => WV.el('span', { style: 'color:' + WV.laneColor(board, id) }, WV.talkName(id));
// Who wrote a message: the agent by its role and lane, in the colour of its lane.
const senderOf = (board, m) => WV.person({ ...WV.who(board, null, m.from), color: WV.laneColor(board, m.lane) });

// What a leave allows, and the desk's reason.
function leaveText(board, m) {
  const files = m.files.flatMap((f, i) => [i ? ', ' : null, WV.el('code', {}, f)]);
  const what = phraseOf('talk.may', { who: laneNamed(board, m.to), files: WV.el('span', {}, files) });
  return WV.el('div', { class: 'txt' }, WV.el('span', { class: 'key' }, WV.t('talk.leave')), ' ', what, m.text ? [' ', ...talkText(m.text).childNodes] : null);
}

const messageText = (board, m) => (m.kind === 'allow' ? leaveText(board, m) : talkText(m.text));

function replyCard(board, m, asked) {
  return WV.el('div', { class: 'reply' + (m.kind === 'allow' ? ' free' : ''), 'data-k': 'message' + m.n, tabindex: '-1' },
    WV.el('div', { class: 'head' }, laneSquare(board, m.lane), senderOf(board, m),
      WV.el('span', { class: 'time' }, WV.clock(m.at) + ' · ' + WV.t('talk.after', { time: WV.span(m.at - asked.at) }))),
    messageText(board, m));
}

// The word between sender and receiver, and the tag: a class and a word.
const TALK_VERBS = { ask: 'talk.asks', answer: 'talk.answers', tell: 'talk.tells', allow: 'talk.allows' };
function tagOf(m, replies, waits, freed) {
  if (freed) return WV.tag('t-free', WV.t('talk.allowed'));
  if (m.kind === 'tell') return WV.tag('t-low', WV.t('talk.told'));
  if (m.kind === 'answer') return WV.tag('t-low', WV.t('talk.answer'));
  return replies.length ? WV.tag('t-ok', WV.t('talk.answered')) : waits ? null : WV.tag('t-mid', WV.t('talk.no_answer'));
}

// A message with its answers below it. An answer stands alone when its question is not there.
function messageCard(board, m) {
  const replies = m.kind === 'ask' ? board.talk.answers.get(m.n) || [] : [];
  const waits = board.talk.isOpen(m) && !board.isOver(board.t);
  const freed = m.kind === 'allow' || replies.some((r) => r.kind === 'allow');
  const look = waits ? ' open' : freed ? ' free' : '';
  return WV.el('div', { class: 'msg' + look, 'data-k': 'message' + m.n, tabindex: '-1' },
    WV.el('div', { class: 'head' }, laneSquare(board, m.lane),
      WV.el('span', {}, senderOf(board, m), WV.el('span', { class: 'sub' }, ` ${WV.t(TALK_VERBS[m.kind])} `), laneNamed(board, m.to)),
      tagOf(m, replies, waits, freed), WV.el('span', { class: 'time' }, WV.clock(m.at))),
    messageText(board, m),
    m.re != null ? WV.el('div', { class: 'lost sub' }, WV.t('talk.lost', { id: String(m.re) })) : null,
    replies.map((r) => replyCard(board, r, m)),
    waits ? WV.el('div', { class: 'wait', 'data-since': m.at }) : null);
}

// A choice on the left, with how many messages it shows.
const choice = (key, on, words, n, hot, act) => WV.el('button', {
  class: 'show' + (on ? ' on' : ''), 'aria-pressed': String(on), 'data-k': key, onclick: act,
}, WV.el('span', {}, words), WV.el('span', { class: hot && n ? hot : 'n' }, String(n)));

function talkChoices(o, board) {
  const { all } = board.talk, count = (fits) => all.filter(fits).length;
  const lanes = [...board.L.lanes, WV.INTEGRATOR, 'desk'].filter((id) => id === o.with || all.some((m) => isOf(m, id)));
  const title_ = (id) => (id === 'desk' || id === WV.INTEGRATOR ? WV.talkName(id) : [id, (board.L.about.get(id) || {}).title].filter(Boolean).join(' · '));
  return [
    title('talk.show'),
    ...Object.entries(TALK_SHOW).map(([k, fits]) => choice('show:' + k, k === o.show, WV.t(TALK_WORDS[k]), count((m) => fits(m, board)),
      { open: 'hot', allow: 'key' }[k], () => openLarge({ ...o, show: k, n: '' }))),
    lanes.length ? title('talk.with') : null,
    ...lanes.map((id) => choice('with:' + id, id === o.with, [laneSquare(board, id), ' ' + title_(id)], count((m) => isOf(m, id)), '',
      () => openLarge({ ...o, with: id === o.with ? '' : id, n: '' }))),
  ];
}

// What the list holds: each message that is no answer to one of the others, when it or an answer to it fits. The open
// questions stand on top, the others are the course.
function talkList(o, board) {
  const { all, asks, answers } = board.talk;
  const fits = (m) => TALK_SHOW[o.show](m, board) && (!o.with || isOf(m, o.with));
  const roots = all.filter((m) => m.re == null || !asks.has(m.re));
  const list = roots.filter((m) => fits(m) || (m.kind === 'ask' && (answers.get(m.n) || []).some(fits))).reverse();
  return { open: list.filter((m) => board.talk.isOpen(m)), course: list.filter((m) => !board.talk.isOpen(m)) };
}

// How many messages of the course are shown until somebody asks for more.
const COURSE_AT_ONCE = 60;

// Shows so much of the course that the message which a link leads to is there, by itself or below its question, and
// stays there when newer ones come.
function reach(n, course, answers) {
  const at = course.findIndex((m) => [m, ...(answers.get(m.n) || [])].some((x) => String(x.n) === n));
  const enough = at + 1 + COURSE_AT_ONCE;
  if (enough > (A.more.get('messages') || COURSE_AT_ONCE)) A.more.set('messages', enough);
}

// Whether something of the record is not here.
const lacks = ({ unreadable, skipped, more }) => unreadable || skipped > 0 || more;

// What the record itself has to say: that there is none, or that not all of it could be read.
function recordNotes(a, some) {
  // The messages came with the board: they need not wait for the answer.
  if (a.status === null && some) return [];
  if (a.status !== 200) return [noAnswer('view:messages', a)];
  const { missing, unreadable, skipped, more } = a.data;
  const warn = (text) => WV.el('div', { class: 'card warn' }, text);
  return [
    missing && !some ? WV.el('div', { class: 'card' }, WV.t('talk.missing')) : null,
    unreadable ? warn(WV.t('talk.unreadable')) : null,
    skipped ? warn(WV.t('talk.skipped', { n: skipped })) : null,
    more ? warn(WV.t('talk.more')) : null,
  ];
}

function talkMain({ open, course }, board, a) {
  const over = board.isOver(board.t), some = board.talk.all.length > 0, isEmpty = !open.length && !course.length;
  const card = (m) => messageCard(board, m);
  // Only a whole record can say that nobody wrote.
  const isSilent = !some && a.status === 200 && !a.data.missing && !lacks(a.data);
  return [
    ...recordNotes(a, some),
    ...(open.length ? [title(over ? 'talk.left' : 'talk.show.open'), ...open.map(card)] : []),
    ...(course.length ? [title('talk.course'), ...WV.some(course, 'messages', COURSE_AT_ONCE, card)] : []),
    isSilent ? WV.dim(WV.t('talk.nothing')) : some && isEmpty ? WV.dim(WV.t('talk.no_fit')) : null,
  ];
}

// The two tabs beside the title.
const talkTabs = (o) => WV.el('div', { class: 'tabs' }, TALK_TABS.map((tab) => WV.button(tab ? 'talk.tab.files' : 'talk.tab.messages',
  () => openLarge({ ...o, tab, n: '' }), { class: tab === o.tab ? 'on' : '', 'aria-pressed': String(tab === o.tab), 'data-k': 'tab:' + tab })));

// How long each question has waited, told anew without building the list again.
function tellWaits(at, board) {
  for (const e of at.querySelectorAll('[data-since]')) e.textContent = '● ' + WV.t('talk.since', { time: WV.span(board.t - e.dataset.since) });
}

function drawMessages(o, [side, main], info, a) {
  const board = A.board, { all, answers } = board.talk, waiting = WV.waiting(board).length, over = board.isOver(board.t);
  const now = [all.length, over, board.agents.size];
  WV.fill(info, ['talk', now, o], () => [
    talkTabs(o), WV.el('span', {}, WV.t('talk.count', { n: all.length })), waiting ? WV.el('span', { class: 'hot' }, WV.t('talk.wait_count', { n: waiting })) : null,
  ]);
  WV.fill(side, ['talk', now, o], () => talkChoices(o, board));
  toTop(main, [o.show, o.with]);
  // The message that a link leads to, once. In a replay it may not have been said yet: then the link waits for it.
  const wanted = all.some((m) => String(m.n) === o.n) ? o.n : '', list = talkList(o, board);
  if (wanted) reach(wanted, list.course, answers);
  WV.fill(main, ['talk', now, o.show, o.with, a.rev, A.more.get('messages')], () => talkMain(list, board, a));
  tellWaits(main, board);
  if (!wanted) return;
  o.n = '';
  // The browser brings into view what has the keyboard. The choices can leave the message out.
  const at = [...main.querySelectorAll('[data-k]')].find((e) => e.dataset.k === 'message' + wanted);
  if (at) at.focus();
}
