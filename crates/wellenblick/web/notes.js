// The state of the switches: what the project's notes say, as the server reads them, and the owner's clicks on their way
// there. A click is saved at once, one after the other: each answer is the whole state, so two on their way at the same
// time would overwrite each other. The page shows what the server confirmed and nothing else.
'use strict';

// How often the notes are read anew while a document is open, in ms: the desk writes in them, too.
const NOTES_EVERY = 4000;

// `data`: the server's latest state, `json` the same as it came. `version` counts the states after the first one: what
// else is shown of these files is asked for again by it. `queue`: the changes on their way, the first one is being sent:
// { change, what, typed }, `what` the entry in words, `typed` the field its text comes from. `turn`: a reading from before
// a change is worth nothing. `typed`: what stands in the fields for text, by the key of the field; it stays until it is
// saved or thrown away. `news`: what became of the last clicks: { look, lines, seen }. `kept`: points that stay in the list
// although the filter no longer lets them through, so that nothing vanishes under the finger.
const N = {
  data: null, json: '', status: null, version: 0, queue: [], asking: false, turn: 0, polled: null,
  typed: new Map(), news: null, filter: 'all', kept: new Set(), rev: 0,
};

// Every change of what the page shows goes through here: it is drawn anew only when `rev` says so.
function updateNotes(values) {
  Object.assign(N, values);
  N.rev++;
  drawLarge();
}

// ---- what the state says ----
const pointsIn = (data, kind) => (data && data.open ? data.open.groups : []).filter((g) => g.kind === kind).flatMap((g) => g.points);
const pointsOf = (kind) => pointsIn(N.data, kind);
// The rules that are proposed, and behind them those that hold.
const allRules = (data) => [...pointsIn(data, 'rules'), ...(data.rules ? data.rules.rules : [])];

// Gives each entry a `key` of its own that stays when it is switched; its mark does not. Of entries that say the same, the
// place among them counts.
function nameEntries(kind, list, words) {
  const seen = new Map();
  for (const p of list) {
    const text = words(p), n = (seen.get(text) || 0) + 1;
    seen.set(text, n);
    p.key = `${kind}:${n}:${text}`;
  }
}

function takeNotes(data) {
  N.status = 200;
  const json = JSON.stringify(data);
  if (json === N.json) return;
  if (N.data) N.version++;
  Object.assign(N, { data, json });
  if (data.spec) nameEntries('spec', data.spec.points, (p) => p.id);
  nameEntries('point', [...pointsOf('next'), ...pointsOf('later')], (p) => p.text);
  nameEntries('ask', pointsOf('waiting'), (p) => p.text);
  nameEntries('try', pointsOf('try'), (p) => p.text);
  nameEntries('rule', allRules(data), (r) => r.core || r.text);
}

// ---- reading ----
async function readNotes() {
  const { turn } = N;
  N.asking = true;
  const { status, data } = await ask('/api/notes');
  N.asking = false;
  if (turn !== N.turn) return;
  if (status === 200) takeNotes(data); else N.status = status;
}

// Reads the notes anew, unless an answer with the new state is on its way already.
async function loadNotes() {
  if (N.asking || N.queue.length) return;
  const state = () => N.status + N.json, was = state();
  await readNotes();
  if (state() !== was) updateNotes();
}

// Called with every picture of the board: a browser draws none while the page is hidden, and then nothing is read either.
function pollNotes(now) {
  if (!A.open || A.open.view !== 'doc') return;
  if (N.polled !== null && now - N.polled < NOTES_EVERY) return;
  // The view has just been opened, and that has read them.
  const first = N.polled === null;
  N.polled = now;
  if (!first) loadNotes();
}

// A document was opened. What went wrong before is said until it was seen.
function openNotes() {
  N.kept.clear();
  if (N.news && N.news.seen) N.news = null;
  N.polled = null;
  N.rev++;
  loadNotes();
}

// ---- changing ----
const canSwitch = () => !!N.data && N.data.writable;

// All lanes of a wave and its size share the mark of the wave's file.
const partOfWave = (c) => (c.do === 'lane' ? 'lane.' + c.id : c.do === 'size' ? 'size' : '');

// The change of an entry that is on its way, or nothing.
const onItsWay = (mark, part = '') => (N.queue.find((j) => j.change.mark === mark && partOfWave(j.change) === part) || { change: null }).change;

// Sends a change of the interface, when its turn comes. `typed`: { key, text } when it is a text from a field.
function switchNote(change, what, typed = null) {
  if (!canSwitch() || onItsWay(change.mark, partOfWave(change))) return;
  if (!N.queue.length) N.news = null;
  N.queue.push({ change, what, typed });
  updateNotes();
  if (N.queue.length === 1) sendNotes();
}

function sayNotes(look, lines) {
  if (!lines.length) return;
  const old = N.news || { look, lines: [] };
  N.news = { look: old.look === 'warn' ? 'warn' : look, lines: [...old.lines, ...lines], seen: false };
}

// What `mark` became by a change of the page's own, for the clicks that still wait: each change of a wave gives its file a
// new mark, and a rule that moves gives others a new number. A mark that somebody else's change made old stays old, and the
// server refuses the click: the owner did not see what stands there now.
function marksAfter(change, old, now) {
  const marks = new Map();
  if (change.do === 'rule') {
    const after = new Map(allRules(now).map((r) => [r.key, r.mark]));
    for (const { key, mark } of allRules(old)) if (after.has(key)) marks.set(mark, after.get(key));
  } else if (partOfWave(change) && old.wave && now.wave && old.wave.name === now.wave.name) marks.set(old.wave.mark, now.wave.mark);
  return marks;
}

// Why nothing can be changed, or the server's own words.
const NOTES_REASON = { agent: 'set.why.agent', file: 'notes.why_file' };
const notesReason = (text) => WB.t(NOTES_REASON[String(text).split('.').pop()] || 'set.why.other');
const notesError = (e) => (/^\w+\.\w+$/.test(e.text) ? notesReason(e.text) : String(e.text));

// What a refusal says; the notes are read anew where the page can no longer be sure of them.
async function refusedNote(job, status, data) {
  const { what } = job, errors = data && Array.isArray(data.errors) ? data.errors : null;
  if (errors) return sayNotes('warn', [WB.t('notes.not_saved', { what }), ...errors.map(notesError)]);
  sayNotes('warn', status === 409 ? [WB.t('notes.not_saved', { what }), WB.t('notes.stale')] : [WB.t('notes.unsure', { what }), notReached(status)]);
  await readNotes();
}

async function sendNotes() {
  while (N.queue.length) {
    const job = N.queue[0];
    N.turn++;
    const { status, data } = await ask('/api/notes', {
      method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ change: job.change }),
    });
    if (status === 200) {
      const { said, ...now } = data, old = N.data;
      takeNotes(now);
      const marks = marksAfter(job.change, old, N.data);
      for (const j of N.queue.slice(1)) j.change = { ...j.change, mark: marks.get(j.change.mark) || j.change.mark };
      // What was typed on meanwhile stays.
      if (job.typed && ['', job.typed.text].includes((N.typed.get(job.typed.key) || '').trim())) N.typed.delete(job.typed.key);
      sayNotes('good', items(said).map(String));
    } else await refusedNote(job, status, data);
    N.queue.shift();
    updateNotes();
  }
}
