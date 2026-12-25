// The page: the header, the drawing loop, the two modes, the language, and the start.
'use strict';

let lastFrame = performance.now(), lastUi = 0;

// An answer of the server, or nothing when it has none.
async function getJson(url) {
  const { status, data } = await ask(url);
  if (status === 0) A.connected = false;
  return status === 200 ? data : null;
}

// ---- header ----
function header() {
  const b = A.board, run = b && b.run, live = A.mode === 'live';
  const t = live ? Date.now() : A.replay.t;
  $('st-conn').textContent = WB.t(!live ? (A.info.demo ? 'link.demo' : 'link.replay') : A.connected ? 'link.live' : 'link.lost');
  if (!run) {
    for (const id of ['st-name', 'st-phase', 'st-time', 'st-agents', 'st-tokens']) $(id).textContent = '–';
    if (b) b.count(live);
    return;
  }
  const n = b.count(live);
  $('st-name').textContent = run.wave || run.id;
  const active = run.phases.filter((p) => b.activePhases.has(p)).map((p) => WB.t('phase.' + p));
  $('st-phase').textContent = active.join(', ') || '–';
  const end = run.live ? t : Math.min(t, run.end);
  $('st-time').textContent = run.start && end > run.start ? WB.span(end - run.start) : '–';
  $('st-agents').textContent = WB.t('top.agent_counts', { active: n.running + n.idle, done: n.done, all: b.agents.size });
  $('st-tokens').textContent = WB.big(run.tokens);
}

// What the page has to say above the board: about the setup, the address, and what could not be read. The setup and
// the wave may complain about the same.
function showNotes() {
  const notes = [...A.info.notes, ...A.notes].map(WB.say);
  if (A.missing) notes.push(WB.t('note.no_such_run', { id: A.missing }));
  if (A.skipped) notes.push(WB.t('note.skipped', { n: A.skipped }));
  $('notes').replaceChildren(...[...new Set(notes)].map((n) => WB.el('div', {}, n)));
}

function setNotes(skipped, notes) {
  Object.assign(A, { skipped, notes });
  showNotes();
}

// ---- drawing ----
const DRAW = {
  bank: (p, b, now) => WB.drawBank(ctx, p, b.banks[p.key], now),
  machine: (p, b, now, dt) => WB.drawMachine(ctx, p, b, now, dt),
  rack: (p, b, now) => WB.drawRack(ctx, p, b, now, A.mode === 'live'),
  station: (p, b, now) => WB.drawStation(ctx, p, b, now),
  person: (p, b, now) => WB.drawOwner(ctx, p, b, now),
  desk: (p, b, now) => WB.drawDesk(ctx, p, b, now),
  script: (p, b, now) => WB.drawScript(ctx, p, b, now),
  locks: (p, b) => WB.drawLocks(ctx, p, b),
  computer: (p, b, now) => WB.drawComputer(ctx, p, machineNow(), now),
  chip: (p, b, now) => WB.drawChip(ctx, p, WB.fade(b.station(p.id).p, now, 2000), '#ffffff'),
};

function draw(now, dt) {
  glide(dt);
  drawStill(now);
  const v = WB.view, s = v.scale * dpr, b = A.board;
  if (!b) return;
  ctx.setTransform(s, 0, 0, s, -v.ox * s, -v.oy * s);
  if (A.mode === 'live') b.t = Date.now();
  for (const u of b.used.values()) {
    const age = now - u.p;
    if (age > 2500 || !WB.inView(...box(u))) continue;
    ctx.globalCompositeOperation = 'lighter';
    WB.trace(ctx, u.pts, WB.kindColor(u.kind), 2.2, 0.55 * (1 - age / 2500));
    ctx.globalCompositeOperation = 'source-over';
  }
  for (const p of b.L.parts.values()) if (DRAW[p.type] && WB.inView(p.x, p.y, p.w, p.h)) DRAW[p.type](p, b, now, dt);
  A.balls.draw(ctx, now);
  WB.drawFlashes(ctx, b, now);
}

function frame(now) {
  const dt = WB.clamp((now - lastFrame) / 1000, 0, 0.1);
  lastFrame = now;
  if (A.mode === 'replay') advance(dt, now);
  draw(now, dt);
  if (now - lastUi > 400) {
    lastUi = now;
    header();
    if (A.mode === 'replay') showPlayHead();
    if (A.board) { WB.renderTicker(A.board); showPanel(); }
    pollNotes(now);
    drawLarge();
  }
  requestAnimationFrame(frame);
}

// ---- modes and language ----
// `at`: the moment a replay stops at; `wanted`: what to open once there is a wave.
function setMode(mode, at, wanted) {
  closeLarge();
  A.mode = mode;
  $('mode-live').classList.toggle('on', mode === 'live');
  $('mode-replay').classList.toggle('on', mode === 'replay');
  $('replay').classList.toggle('hidden', mode !== 'replay');
  A.balls.clear();
  A.board = null;
  A.focus = { type: 'board' };
  A.replay.data = null;
  A.missing = '';
  A.wanted = wanted || null;
  A.more.clear();
  setNotes(0, []);
  resize();
  if (mode === 'live') {
    writeAddress();
    connect();
    loadRuns().then(showEmpty);
  } else {
    if (A.stream) A.stream.close();
    A.connected = false;
    showEmpty();
    loadReplay($('run-pick').value, at);
  }
}

function setLanguage(lang) {
  WB.lang = lang;
  WB.translate();
  WB.legend();
  listRuns();
  phaseButtons();
  showNotes();
  showEmpty();
  showCrumbs();
  redraw();
}

// The command line's language, else the one chosen here before, else the browser's, else English.
function firstLanguage() {
  const wanted = [A.info.lang, localStorage.getItem('wellenblick.lang'), ...(navigator.languages || []).map((l) => l.slice(0, 2))];
  return wanted.find((l) => l in WB.words) || 'en';
}

// `#replay=wf_…` opens a run, `&at=120` stops it two minutes into the wave, `&open=tests` opens a view. An address
// without a run opens the newest wave, and one that names a run nobody knows says so.
function openAddress() {
  const p = new URLSearchParams(location.hash.slice(1)), run = p.get('replay'), at = p.get('at'), wanted = openIn(p);
  if (run && A.runs.some((r) => r.id === run)) {
    $('run-pick').value = run;
    return setMode('replay', /^\d+$/.test(at || '') ? +at : null, wanted);
  }
  setMode(A.info.demo ? 'replay' : 'live', null, run ? null : wanted);
  A.missing = run ? run.slice(0, 40) : '';
  showNotes();
}

function listen() {
  $('mode-live').onclick = () => setMode('live');
  $('mode-replay').onclick = () => setMode('replay');
  $('mode-settings').onclick = () => (A.open && A.open.view === 'settings' ? closeLarge() : openLarge({ view: 'settings' }));
  $('large-close').onclick = closeLarge;
  $('large-veil').onclick = closeLarge;
  $('picture').onclick = closePicture;
  $('run-pick').onchange = () => setMode('replay');
  $('rp-play').onclick = () => {
    if (A.replay.data && A.replay.t >= A.replay.data.to) seek(A.replay.data.from);
    setPlaying(!A.replay.playing);
  };
  $('rp-speed').onchange = (e) => { A.replay.speed = +e.target.value; };
  $('rp-after').onchange = () => loadReplay($('run-pick').value);
  $('rp-slider').oninput = (e) => {
    const d = A.replay.data;
    if (d) seek(d.from + ((d.to - d.from) * e.target.value) / 1000);
  };
  for (const l of Object.keys(WB.words)) {
    $('lang-' + l).onclick = () => { localStorage.setItem('wellenblick.lang', l); setLanguage(l); };
  }
  // The stage changes with the window, and also when a note appears above it.
  new ResizeObserver(() => { resize(); if (A.focus.type === 'board') home(true); }).observe($('stage'));
  // The address may name a wave that began after the list was read.
  window.addEventListener('hashchange', () => loadRuns().then(openAddress));
}

function showProject() {
  document.title = 'Wellenblick – ' + A.info.project;
  $('project').textContent = A.info.project;
}

async function start() {
  A.info = await getJson('/api/info');
  if (!A.info) return;
  showProject();
  $('demo-mark').classList.toggle('hidden', !A.info.demo);
  $('mode-live').classList.toggle('hidden', A.info.demo);
  $('mode-replay').classList.toggle('hidden', A.info.demo);
  $('run-pick').classList.toggle('hidden', A.info.demo);
  $('rp-after-box').classList.toggle('hidden', A.info.demo);
  // On a low screen the panel needs the room more than the legend.
  $('legend-box').open = window.innerHeight >= 900;
  resize();
  home(true);
  listen();
  await loadRuns();
  setLanguage(firstLanguage());
  // The first project gets the first colour.
  WB.projectColor(A.info.project);
  if (A.info.demo) connectDemo();
  openAddress();
  requestAnimationFrame(frame);
}

start();
