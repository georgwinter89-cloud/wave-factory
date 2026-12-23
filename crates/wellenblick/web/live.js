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
    A.live = { run: s.run, agents: s.agents, events: s.events, locks: s.locks };
    noteMachine(s.machine);
    setNotes(s.skipped, s.notes);
    buildLive();
    openWanted();
  });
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
  on('locks', (locks) => { A.live.locks = locks; if (A.board) A.board.heldLocks = locks; });
  on('skipped', (n) => setNotes(n, A.notes));
  on('notes', (notes) => setNotes(A.skipped, notes));
  on('reload', () => again(300));
}

// The demo is a replay, but its computer is told live, as it would be of a real wave: that part of the stream alone.
function connectDemo() {
  const es = new EventSource('/api/live');
  es.addEventListener('snapshot', (m) => setMachine(JSON.parse(m.data).machine));
  es.addEventListener('machine', (m) => setMachine(JSON.parse(m.data)));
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
  const old = A.board;
  A.board = new WB.Board(A.live.agents, A.live.run, A.info, !!machineNow());
  A.board.heldLocks = A.live.locks;
  for (const e of A.live.events) A.board.apply(e, false);
  A.board.t = Date.now();
  // A new part must not throw the owner out of what they look at.
  if (!old || A.focus.type === 'board' || !exists(A.focus)) setFocus({ type: 'board' });
  else { WB.view.focus = A.focus.type === 'agent' ? A.board.L.slotOf.get(A.focus.id) : A.focus.id; showPanel(); }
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
