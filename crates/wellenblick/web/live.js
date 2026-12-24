// Live mode: the server's event stream feeds the board.
'use strict';

// Balls run only for what just happened, not for what was read from before the page opened.
const FRESH = 45000;

function connect() {
  if (A.stream) A.stream.close();
  const es = new EventSource('/api/live');
  A.stream = es;
  const on = (name, act) => es.addEventListener(name, (m) => { if (A.mode === 'live') act(JSON.parse(m.data)); });
  const again = (ms) => setTimeout(() => { if (A.mode === 'live' && A.stream === es) connect(); }, ms);
  es.onopen = () => { A.connected = true; };
  // The browser tries again by itself, unless it takes a server that is gone for a refusal. Then it has closed.
  es.onerror = () => {
    A.connected = false;
    if (es.readyState === 2) again(3000);
  };
  on('snapshot', (s) => {
    listRun(s.run);
    A.live = { run: s.run, agents: s.agents, events: s.events, locks: s.locks, noticed: s.noticed || [] };
    noteMachine(s.machine);
    setNotes(s.skipped, s.notes);
    buildLive();
    openWanted();
    askProject();
  });
  on('info', setProject);
  on('noticed', setNoticed);
  on('machine', setMachine);
  on('events', liveEvents);
  on('agents', liveAgents);
  on('run', (run) => {
    const same = layoutKey(run) === layoutKey(A.live.run);
    listRun(run);
    A.live.run = run;
    if (same && A.board) A.board.run = run;
    else buildLive();
  });
  on('locks', setLocks);
  on('skipped', (n) => setNotes(n, A.notes));
  on('notes', (notes) => setNotes(A.skipped, notes));
  on('reload', () => again(300));
}

// The demo is a replay, but its computer and its locks are told live, as they would be of a real wave: those parts of the
// stream alone.
function connectDemo() {
  const es = new EventSource('/api/live');
  const on = (name, act) => es.addEventListener(name, (m) => act(JSON.parse(m.data)));
  on('snapshot', (s) => { setMachine(s.machine); setLocks(s.locks || []); });
  on('machine', setMachine);
  on('locks', setLocks);
}

// The locks as they are now; nothing where nobody knows them, as in a replay.
const locksNow = () => (A.mode === 'live' || (A.info.demo && A.live.locks.length) ? A.live.locks : null);

function setLocks(locks) {
  A.live.locks = locks;
  if (A.board) A.board.heldLocks = locksNow();
}

// The stream tells of wave-factory.toml only when it changes while the stream is open. An answer that something newer has
// overtaken counts no more.
async function askProject() {
  const told = ++A.told;
  const info = await getJson('/api/info');
  if (info && told === A.told && A.mode === 'live') setProject(info);
}

function setProject(info) {
  A.told++;
  A.info = info;
  A.live.noticed = A.live.noticed.filter((n) => !n.leaves);
  showProject();
  showNotes();
  hallChanged();
}

function setNoticed(list) {
  // Whatever leaves the list stands in the config now. When the page has not heard that yet, the card waits for it.
  const all = [...list, ...(A.info.programs || [])].map((p) => WB.programKey(p.name));
  const leaving = A.live.noticed.filter((n) => !all.includes(WB.programKey(n.name)));
  A.live.noticed = [...list, ...leaving.map((n) => ({ ...n, leaves: true }))];
  hallChanged();
}

// What the board is laid out of: the project, and each program that gets a card. A replay knows from its start what was
// noticed later: a hall that moves while one watches is worse.
function projectNow() {
  const live = A.mode === 'live', { noticed, events } = live ? A.live : A.replay.data;
  return WB.withPrograms(A.info, noticed, events, live ? A.order : []);
}

// The board is laid out anew only when a card or a station comes or goes. Else the cards take their new words where they are.
function hallChanged() {
  if (!A.board) return;
  const { L } = A.board, info = projectNow();
  const parts = (i) => JSON.stringify([i.gate_b, i.release, i.devices.map((d) => d.name), i.programs.map((p) => p.key)]);
  if (parts(info) !== parts(L.info)) {
    // The balls run on the traces of the old board.
    A.balls.clear();
    return buildLive();
  }
  L.info = info;
  const holds = [...L.parts.values()].flatMap((p) => p.holds || []);
  for (const { key, name, note, fresh } of info.programs) {
    const card = L.parts.get('m:' + key) || holds.find((p) => p.key === key);
    Object.assign(card, { name, note, fresh });
  }
  for (const d of info.devices) L.parts.get('m:dev-' + d.name).note = d.note;
  showCrumbs();
}

// The computer as it is now. A replay of a real wave shows the past, of which nobody knows it.
const machineNow = () => (A.mode === 'live' || A.info.demo ? A.machine : null);

function noteMachine(m) {
  if (m && A.machine && m.killed > A.machine.killed) A.killedAt = Date.now();
  A.machine = m || null;
}

// The part of the board is there only while the computer can be read.
function setMachine(m) {
  const was = !!A.machine;
  noteMachine(m);
  if (!A.board || was === !!A.machine) return;
  if (A.mode === 'live') return buildLive();
  rebuildReplay();
  applyUntil(A.replay.t);
}

// A run that began or ended since the list of runs was read brings a new list.
function listRun(run) {
  const known = run && A.runs.find((r) => r.id === run.id);
  if (run && (!known || known.status !== run.status)) loadRuns();
}

// What of a run the layout depends on.
const layoutKey = (run) => run && JSON.stringify([run.id, run.lanes, run.integrator, run.lenses, run.size, run.live, run.phases]);

function liveEvents(events) {
  if (!A.board) return;
  const fresh = Date.now() - FRESH;
  let n = 0;
  for (const e of events) {
    A.live.events.push(e);
    const balls = A.board.apply(e, e.t > fresh && n < 60);
    balls.forEach((b, i) => A.balls.spawn(b, (n + i) * 40));
    n += balls.length;
  }
}

function liveAgents(list) {
  const known = new Set(A.live.agents.map((a) => a.id));
  const same = A.board && list.length === known.size && list.every((a) => known.has(a.id));
  A.live.agents = list;
  if (!same) return buildLive();
  for (const { id, state, outcome, start, end, tools, model, context, context_at, compacted } of list) {
    Object.assign(A.board.agents.get(id), { state, outcome, start, end, tools, model, context, context_at, compacted });
  }
  A.board.phases = WB.phaseTimes(list);
}

function buildLive() {
  const old = A.board, info = projectNow();
  A.order = info.programs.map((p) => p.key);
  A.board = new WB.Board(A.live.agents, A.live.run, info, !!machineNow());
  A.board.heldLocks = locksNow();
  for (const e of A.live.events) A.board.apply(e, false);
  A.board.t = Date.now();
  keepFocus(old);
  showEmpty();
}

// What a board without a wave says.
function showEmpty() {
  const empty = A.mode === 'live' && !A.live.run;
  $('empty').classList.toggle('hidden', !empty);
  if (!empty) return;
  const past = A.runs.length > 0;
  const cmd = (text, key) => WB.el('div', { class: 'cmd' }, WB.el('code', {}, text), WB.el('span', {}, WB.t(key)));
  $('empty').replaceChildren(
    WB.el('h2', {}, WB.t(past ? 'empty.idle' : 'empty.first')),
    WB.el('p', {}, WB.t(past ? 'empty.idle.text' : 'empty.first.text')),
    ...(past ? [WB.el('button', { onclick: () => setMode('replay') }, WB.t('empty.replay'))] : []),
    cmd('/wave-factory:plan', 'empty.plan'),
    cmd('wellenblick --demo', 'empty.demo'),
  );
}
