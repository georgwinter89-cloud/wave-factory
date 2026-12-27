// The pages with switches: the specification, what is open, and what the owner tries by hand. Each page is `file`, what it
// is made of; `has`, whether the notes hold anything for it; `waits`, how much there waits for the owner; and `draw(text)`,
// its elements, `text` the document itself where it is known. A page with `aboutInside` that says yes tells in `draw` what holds for its
// switches; else that stands above the page. All but `has` are called only while it holds something, and
// `has` only once the notes are there: `switchesOf` sees to both.
'use strict';

const NOTES = {};

// How many entries of a list are drawn at first.
const ENTRIES_AT_ONCE = 300;

// Text of the page's own around an entry must stay short.
const SHORT = 90;
const inShort = (text) => { const all = [...String(text)]; return all.length > SHORT ? all.slice(0, SHORT - 2).join('').trimEnd() + ' …' : all.join(''); };

// An entry: its sign, what it says, and its switch. `look`: `waits` for one that waits for the owner.
const SIGNS = { good: '✓', bad: '✗', half: '◐', none: '○', ask: '?', bullet: '•', gone: '–' };
const entryRow = (sign, body, control, look = '') => WV.el('div', { class: ('point ' + look).trim() },
  WV.el('span', { class: 'sign ' + sign, 'aria-hidden': 'true' }, SIGNS[sign]), WV.el('div', {}, ...body), control || null);

// What an entry says, `lead` in front of it. It can hold a list or a block of code; its first words stand in a line with
// `lead`.
function entryText(text, key, lead = []) {
  const blocks = WV.blocks(text), first = blocks[0] && blocks[0].type === 'text' ? blocks.shift() : null;
  return [first || lead.length ? WV.el('p', {}, lead, first ? WV.inline(first.text) : null) : null, ...WV.someBlocks(blocks, 'entry.' + key)];
}
// What an entry says to agents alone, below everything that the owner reads and clicks.
const agentsText = (p, key = p.key) => (p.for_agents ? WV.forAgents(entryText(p.for_agents, 'agents.' + key), 'agents:' + key) : null);
const small = (...parts) => WV.el('div', { class: 'small' }, parts.filter(Boolean).join(' · '));

// The switch of an entry, `now` its value today. `field`: the name in the change that holds the value; `part`: of a wave,
// which part of it.
function noteSwitch(entry, name, now, options, field, act, part) {
  const change = onItsWay(entry.mark, part);
  return WV.pick(name, now, options, act, { key: entry.key + '=', off: !canSwitch(), busy: !!change, wanted: change ? change[field] : null });
}
// Of most switches a click on what holds already does nothing.
const ifOther = (now, act) => (value) => { if (value !== now) act(value); };

// The owner's words to an entry, `given`, with a way to change them; or a field for them. `o`: { given, options: answers to
// click, words: the phrases, send(text), clear(): takes them back }.
const ANSWER = { given: 'notes.answer.given', field: 'notes.answer.field' };
// Somebody typed it into the file without one, and the page makes none up.
const UNDATED = { ...ANSWER, given: 'notes.answer.undated' };
const INSTEAD = { given: 'notes.instead.given', field: 'notes.instead.field' };
function ownWords(entry, { given, options = [], words, send, clear }) {
  const { key } = entry, on = canSwitch(), busy = !!onItsWay(entry.mark), wait = busy ? 'true' : null, field = fieldOf(key);
  // Only while something is written about a given answer is there a field for it.
  const open = on && (given === null || N.typed.has(key));
  const act = (what) => () => { if (!busy) what(); };
  const parts = [];
  if (given !== null) {
    parts.push(WV.el('div', { class: 'given' }, WV.t(words.given, { text: given }), ...(on && !open ? [
      ' ', WV.link(WV.t('notes.change'), act(() => { typeWords(key, whole(given)); updateNotes(); }), { 'data-k': key + ':change', 'data-then': field }),
      ...(clear ? [' ', WV.link(WV.t('notes.clear'), act(clear), { 'data-k': key + ':clear', 'data-then': field })] : [])] : [])));
  }
  if (!open) return parts;
  const text = WV.el('textarea', { rows: 2, 'aria-label': WV.t(words.field), placeholder: WV.t(words.field), 'data-k': field, 'data-then': key + ':change', readonly: busy, oninput: (e) => typeWords(key, e.target.value) });
  text.value = typedIn(key);
  const take = () => { const t = typedIn(key).trim(); if (t) send(t); else text.focus(); };
  const buttons = [
    WV.button(busy ? 'set.saving' : 'set.entry.take', act(take), { class: 'go', 'aria-disabled': wait, 'data-k': key + ':take', 'data-then': key + ':change' }),
    given === null ? null : WV.button('set.entry.cancel', act(() => { N.typed.delete(key); updateNotes(); }), { 'aria-disabled': wait, 'data-k': key + ':cancel', 'data-then': key + ':change' }),
  ];
  const quick = given === null ? options.map((o, i) => WV.el('button', { disabled: isHidden(o), 'aria-disabled': wait, 'data-k': `${key}:${i}`, 'data-then': key + ':change', onclick: act(() => send(o)) }, o)) : [];
  return [...parts, WV.el('div', { class: 'own' }, quick.length ? WV.el('div', {}, quick) : null, text, WV.el('div', {}, buttons))];
}

// Sends the text of an entry's field, or one that was clicked. Only what came from the field leaves it.
const sendWords = (entry, change, text) => switchNote(change, inShort(entry.text), text === null ? null : { key: entry.key, text });

// A heading with the number of what stands below it.
const counted = (name, n) => WV.el('h3', {}, name, WV.el('small', {}, String(n)));
const entries = (list, key, make) => (list.length ? WV.some(list, 'switches.' + key, ENTRIES_AT_ONCE, make) : [WV.dim(WV.t('docs.no_points'))]);

// ---- taking a point out ----
// Why the bin of a point is off, where something about the point itself is the reason.
const BIN_OFF = { new: 'notes.bin.new', twice: 'notes.bin.twice', unsure: 'notes.bin.unsure' };
function binWhy(p) {
  if (p.bin !== 'building') return BIN_OFF[p.bin] ? WV.t(BIN_OFF[p.bin]) : '';
  const { building } = N.data;
  // The page names that wave already at a point that is not built.
  return building && building.wave === p.wave && !p.built ? WV.t('notes.bin.after') : WV.t('notes.bin.building', { wave: p.wave });
}
const isAsked = (p) => N.asked !== null && N.asked === p.mark && canSwitch() && !binWhy(p);

function takeOut(p, file, program) {
  N.asked = null;
  if (p.id) N.kept.add(p.id);
  switchNote({ do: 'take', file, mark: p.mark, lose: p.bin === 'changed', program }, inShort(p.text));
}

// What stands at the end of a point's row: its switch, if it has one, and its bin. A server from before sends no `bin`.
function rowEnd(p, file, control) {
  if (!p.bin) return control;
  const why = binWhy(p), open = isAsked(p), busy = !!onItsWay(p.mark), asks = !!p.built || p.bin === 'changed', name = WV.t('notes.bin', { text: inShort(p.text) });
  const act = () => { if (busy) return; if (asks) updateNotes({ asked: open ? null : p.mark }); else takeOut(p, file, null); };
  return WV.el('div', { class: 'right' }, control, WV.el('button', {
    class: 'bin' + (open ? ' hot' : ''), title: why || name, 'aria-label': name, 'aria-expanded': asks && !why ? String(open) : null,
    disabled: !canSwitch() || !!why, 'aria-disabled': busy ? 'true' : null, onclick: act,
    // The keyboard goes from the bin into its question, and from a bin whose click was saved to `Undo`.
    'data-k': p.key + (open ? ':asked' : ':bin'), 'data-then': p.key + (open ? ':bin' : asks && !busy ? ':choice:0' : ':back'),
  }));
}

// What the owner is asked before a point goes: of a built one what the program shall do, and what would be lost of one that was
// changed since the last commit.
function binQuestion(p, file) {
  if (!isAsked(p)) return null;
  const close = () => updateNotes({ asked: null }), change = items(N.data.changes).find((c) => c.undo && c.undo.mark === p.mark), lines = change ? changedLines(change) : [];
  // The changes tell only what a switch can change.
  if (p.more || !lines.length) lines.push(WV.t('notes.bin.lost_text'));
  const choices = [...(p.built ? [['notes.bin.program', () => takeOut(p, file, true)], ['notes.bin.only', () => takeOut(p, file, false)]] : [['notes.bin.anyway', () => takeOut(p, file, null)]]), ['notes.bin.cancel', close]];
  return WV.el('div', {
    class: 'bin-question', role: 'group', 'aria-label': WV.t('notes.bin', { text: inShort(p.text) }),
    // It closes the question alone, not the view around it.
    onkeydown: (e) => { if (e.key === 'Escape') { e.stopPropagation(); close(); } },
  },
  p.bin === 'changed' ? WV.el('div', {}, WV.t('notes.bin.lost'), lines.map((l) => WV.el('div', { class: 'lost' }, l))) : null,
  p.built ? WV.el('div', {}, WV.el('b', {}, WV.t('notes.bin.built')), ' ' + WV.t('notes.bin.what')) : null,
  WV.el('div', { class: 'choices' }, choices.map(([key, act], i) => WV.button(key, act, { 'data-k': `${p.key}:choice:${i}`, 'data-then': p.key + ':bin' }))));
}
// Below what an entry of OPEN.md says: why its bin is off, or the question.
const aboutBin = (p) => [binWhy(p) ? small(binWhy(p)) : null, binQuestion(p, 'open')];

// A point that was taken out, at its old place.
function goneRow(p, file) {
  const busy = !!onItsWay(p.mark), what = inShort(p.text);
  return entryRow('gone', [WV.el('div', { class: 'struck' }, entryText(p.text, p.key)), p.id ? small(p.id, WV.t('notes.out.number')) : small(WV.t('notes.out'))],
    WV.el('div', { class: 'right' }, WV.button(busy ? 'set.saving' : 'notes.back', () => { if (!busy) switchNote({ do: 'back', file, mark: p.mark }, what); }, {
      disabled: !canSwitch(), 'aria-disabled': busy ? 'true' : null, 'aria-label': WV.t('notes.back.of', { text: what }), 'data-k': p.key + ':back', 'data-then': p.key + ':bin',
    })), 'gone');
}

// The points that are there, and those that were taken out between them.
function withGone(list, gone) {
  const at = (i) => gone.filter((p) => Math.min(p.at, list.length) === i);
  return gone.length ? [...list.flatMap((p, i) => [...at(i), p]), ...at(list.length)] : list;
}
// The entries of one kind in OPEN.md, each by its row.
const openEntries = (kind, row) => entries(withGone(pointsOf(kind), goneOpen(N.data, kind)), kind, (p) => (p.gone ? goneRow(p, 'open') : row(p)));

// ---- the specification ----
const SPEC_FILTERS = { all: () => true, fixed: (p) => p.fixed, open: (p) => !p.fixed, unbuilt: (p) => !p.built };
const specPoints = () => (N.data.spec ? N.data.spec.points : []);

function setFilter(filter) {
  N.kept.clear();
  updateNotes({ filter });
}

function specRow(p) {
  const { building } = N.data, given = wordsOf(p), unanswered = p.question && given === null;
  const sign = p.built ? 'good' : building && building.points.includes(p.id) ? 'half' : 'none';
  const send = (fixed, answer) => {
    N.kept.add(p.id);
    sendWords(p, { do: 'spec', mark: p.mark, fixed, answer }, answer);
  };
  // A question is fixed with its answer; one whose text is hidden stands in the file already.
  const flip = (fixed) => send(fixed, fixed && p.question ? whole(given) || null : null);
  return entryRow(sign, [
    ...entryText(p.text, p.key),
    small(p.id, { good: WV.t('notes.built'), half: WV.t('notes.in_work', { wave: building ? building.wave : '' }), none: WV.t('notes.not_built') }[sign],
      !p.fixed && !p.question ? WV.t('notes.unconfirmed') : '', !p.fixed && unanswered ? WV.t('notes.answer_first') : '', binWhy(p)),
    ...(p.question ? ownWords(p, { given, words: ANSWER, send: (text) => send(true, text) }) : []),
    binQuestion(p, 'spec'),
  ], rowEnd(p, 'spec', noteSwitch(p, WV.t('notes.fixed_or_open', { id: p.id }), p.fixed,
    [{ value: true, text: WV.t('notes.fixed'), off: !p.fixed && unanswered }, { value: false, text: WV.t('notes.open'), look: 'later' }], 'fixed', ifOther(p.fixed, flip))));
}

NOTES.spec = {
  file: () => N.data.spec.file,
  has: () => specPoints().length + goneSpec(N.data).length > 0,
  waits: () => specPoints().filter(SPEC_FILTERS.open).length,
  draw() {
    const all = specPoints(), shown = withGone(all, goneSpec(N.data)).filter((p) => SPEC_FILTERS[N.filter](p) || N.kept.has(p.id));
    let area = null;
    const row = (p) => {
      const heading = p.area === area ? null : WV.el('h3', {}, p.area);
      area = p.area;
      return [heading, p.gone ? goneRow(p, 'spec') : specRow(p)];
    };
    return [
      WV.el('div', { class: 'filters', role: 'group', 'aria-label': WV.t('notes.filter') }, Object.keys(SPEC_FILTERS).map((k) => WV.el('button', {
        class: N.filter === k ? 'on' : '', 'aria-pressed': String(N.filter === k), 'data-k': 'filter:' + k, onclick: () => setFilter(k),
      }, WV.t('notes.filter.' + k), WV.el('b', {}, String(all.filter(SPEC_FILTERS[k]).length))))),
      ...(shown.length ? WV.some(shown, 'switches.spec', ENTRIES_AT_ONCE, row).flat() : [WV.el('div', { class: 'card good' }, WV.t('notes.nothing_left'))]),
    ];
  },
};

// ---- what is open ----
function askRow(p) {
  const given = wordsOf(p), send = (text) => sendWords(p, { do: 'answer', mark: p.mark, text }, text);
  const words = p.answer && p.answer.date === null ? UNDATED : ANSWER;
  return entryRow(given === null ? 'ask' : 'good', [
    ...entryText(p.text, p.key), ...ownWords(p, { given, options: items(p.options), words, send, clear: () => send(null) }), agentsText(p), ...aboutBin(p),
  ], rowEnd(p, 'open', null), given === null ? 'waits' : '');
}

const pointRow = (now) => (p) => entryRow('bullet', [...entryText(p.text, p.key), agentsText(p), ...aboutBin(p)], rowEnd(p, 'open', noteSwitch(p, WV.t('notes.when', { text: inShort(p.text) }), now,
  [{ value: 'next', text: WV.t('notes.group.next') }, { value: 'later', text: WV.t('notes.group.later'), look: 'later' }], 'to',
  ifOther(now, (to) => switchNote({ do: 'point', mark: p.mark, to }, inShort(p.text))))));

// What does not work is work for the next wave. It stands in the file among the tries, and only there.
const failedRow = (p) => entryRow('bad', [
  ...entryText(p.text, p.key),
  p.says ? WV.el('div', { class: 'given' }, WV.t('notes.instead.given', { text: p.says })) : null,
  WV.el('div', { class: 'small' }, WV.link(WV.t('notes.failed_try'), () => openLarge({ view: 'doc', key: 'try' }), { 'data-k': 'open:' + p.key })),
  agentsText(p),
]);
const failedTries = () => pointsOf('try').filter((p) => p.state === 'fails');

// Groups that the page has no switches for look as in the document; without its text, their points stand alone.
function otherGroups(text) {
  const groups = N.data.open.groups.filter((g) => g.kind === 'other'), names = new Set(groups.map((g) => g.name));
  if (text !== null) return groupsOfPoints(groupsIn(text)[1].filter((c) => names.has(c.title)), 'doc.open');
  return groups.flatMap((g) => [counted(g.name, g.points.length), ...entries(g.points, 'other.' + g.name, (p) => entryRow('bullet', [...entryText(p.text, 'other.' + p.text), agentsText(p, 'other.' + p.text)]))]);
}

NOTES.open = {
  file: () => N.data.open.file,
  // A file with groups of its own names alone is read as before.
  has: () => !!N.data.open && (N.data.open.groups.some((g) => g.kind !== 'other') || items(N.data.open.gone).length > 0),
  waits: () => pointsOf('waiting').filter((p) => !p.answer).length,
  draw(text) {
    const asks = pointsOf('waiting'), next = pointsOf('next'), later = pointsOf('later'), failed = failedTries();
    return [
      counted(WV.t('notes.waiting'), asks.length), ...openEntries('waiting', askRow),
      counted(WV.t('notes.next'), next.length + failed.length), ...failed.map(failedRow), ...(next.length || !failed.length || goneOpen(N.data, 'next').length ? openEntries('next', pointRow('next')) : []),
      counted(WV.t('notes.later'), later.length), ...openEntries('later', pointRow('later')),
      ...otherGroups(text),
    ];
  },
};

// ---- to try by hand ----
function tryRow(p) {
  const send = (state, says) => sendWords(p, { do: 'try', mark: p.mark, state, says }, says);
  const tried = p.state !== 'new';
  return entryRow({ works: 'good', fails: 'bad' }[p.state] || 'none', [
    ...entryText(p.text, p.key), p.how ? WV.el('div', { class: 'small' }, WV.inline(p.how)) : null,
    tried && p.date ? small(WV.t('notes.tried', { date: p.date })) : null,
    ...(p.state === 'fails' ? ownWords(p, { given: wordsOf(p), words: INSTEAD, send: (text) => send('fails', text) }) : []),
    agentsText(p), ...aboutBin(p),
  // The state that is on goes back to a new one.
  ], rowEnd(p, 'open', noteSwitch(p, WV.t('notes.result', { text: inShort(p.text) }), p.state, ['works', 'fails'].map((value) => ({ value, text: WV.t('notes.state.' + value), look: value })),
    'state', (state) => send(state === p.state ? 'new' : state, null))));
}

NOTES.try = {
  file: () => NOTES.open.file(),
  has: () => !!N.data.open,
  waits: () => pointsOf('try').filter((p) => p.state === 'new').length,
  draw() {
    const all = pointsOf('try'), done = all.length - this.waits();
    const none = WV.el('div', { class: 'card' }, WV.t('notes.nothing_to_try'));
    if (!all.length && !goneOpen(N.data, 'try').length) return [none];
    return [!all.length ? none : WV.el('div', { class: 'card' + (done === all.length ? ' good' : '') }, WV.t('notes.tried_of', { done, all: all.length })), ...openEntries('try', tryRow)];
  },
};
