// The side panel (overview, rack, agent, machine, bank, station), the breadcrumbs and the legend.
'use strict';

WB.legend = function () {
  const row = (color, text) => WB.el('div', {}, WB.dot(color), text);
  document.getElementById('legend').replaceChildren(
    ...Object.entries(WB.KINDS).filter(([k]) => k !== 'other').map(([k, color]) => row(color, WB.t('kind.' + k))),
    row(WB.BAD, WB.t('legend.bad')),
    ...Object.entries(WB.STATES).map(([s, color]) => row(color, WB.t('legend.light', { state: WB.t('state.' + s) }))),
    WB.el('div', { class: 'wide' }, WB.t('legend.about')),
  );
};

// The way back to the board; the board itself needs none.
WB.crumbs = function (path, go) {
  const items = path.map((c) => WB.el('a', { onclick: () => go(c.id) }, c.label));
  const all = items.flatMap((a, i) => (i ? [WB.el('span', { class: 'sep' }, '›'), a] : [a]));
  document.getElementById('crumbs').replaceChildren(...(path.length > 1 ? all : []));
};

function eventRow(e, who) {
  const back = e.dir === 'back';
  const color = WB.failed(e) ? WB.BAD : WB.kindColor(e.kind);
  const d = WB.el('div', { class: 'd' }, (back ? '← ' : '') + (who ? who + ': ' : '') + WB.say(e.say));
  if (!back && e.detail) d.append(WB.el('span', { class: 's' }, e.detail));
  if (back) {
    const counts = e.pass != null ? WB.t('panel.counts', { pass: e.pass, fail: e.fail }) : '';
    const text = [counts, e.detail].filter(Boolean).join(' · ');
    if (text) d.append(WB.el('span', { class: 'r' + (e.ok === false ? ' bad' : '') }, text));
  }
  return WB.el('div', { class: 'row' }, WB.el('span', { class: 't' }, WB.clock(e.t)), WB.dot(color), d);
}

const head = (title, sub) => [WB.el('h2', {}, title), sub ? WB.el('div', { class: 'sub' }, sub) : null];
const table = (rows) => WB.el('div', { class: 'kv' }, ...rows.flatMap(([k, v]) => [WB.el('span', {}, WB.t(k)), WB.el('span', {}, v)]));
const title = (key) => WB.el('h3', {}, WB.t(key));

// The way back into the large view, for a part that opens one.
const opener = (p) => (viewOf(p) ? WB.button('large.open', () => openLarge(viewOf(p))) : null);

const about = () => ['panel.about', 'panel.hint'].map((key) => WB.el('div', { class: 'sub about' }, WB.t(key)));

// What an agent did, step by step, and the numbers about it.
function agentHistory(board, a, all, live) {
  const events = all.filter((e, i) => !WB.sameCall(all[i - 1], e));
  const st = board.agentState(a, live);
  const context = WB.contextOf(a, board, live);
  const until = st === 'running' || st === 'idle' ? board.t : a.end;
  const out = events.filter((e) => e.dir === 'out');
  const task = events.find((e) => e.call === 'prompt' && e.detail);
  // A path is a detail without spaces of a call that reads or writes.
  const isFile = (e) => (e.kind === 'write' || e.kind === 'read') && e.detail && !e.detail.includes(' ');
  const files = [...new Set(out.filter(isFile).map((e) => e.detail))].slice(-14);
  const shown = events.filter((e) => e.kind !== 'other').slice(-160).reverse();
  return [
    task ? WB.dim(task.detail) : null,
    table([
      ['panel.model', a.model || '–'],
      ['panel.began', WB.clock(a.start)],
      ['panel.time', a.start && st !== 'none' ? WB.span(until - a.start) : '–'],
      ['panel.calls', String(live ? a.tools : out.length)],
      ['panel.phase', WB.t('phase.' + a.phase)],
      ['panel.context', context ? WB.contextText(context, board.run && board.run.context_full) : '–'],
    ]),
    ...(files.length ? [title('panel.files'), WB.el('div', { class: 'files' }, ...files.map((f) => WB.el('div', {}, placeLink(f, a.id)))),
      WB.link(WB.t('changes.of_agent'), () => openLarge({ view: 'changes', file: '', by: a.id }))] : []),
    title('panel.steps'),
    ...(shown.length ? shown.map((e) => eventRow(e)) : [WB.el('div', { class: 'sub' }, WB.t(a.earlier ? 'panel.steps_earlier' : 'panel.nothing_yet'))]),
  ];
}

// Each returns the panel's elements.
const PANELS = {
  board(board, live) {
    const run = board.run, n = board.count(live);
    if (!run) return [...head(WB.t('panel.no_wave')), ...about()];
    const state = live || board.isOver(board.t) ? WB.word('status', run.status)
      : WB.t(board.t < run.start ? 'state.none' : 'status.running');
    const lanes = board.L.lanes.map((id) => {
      const lane = board.L.about.get(id);
      return WB.el('div', { class: 'lane' }, WB.el('b', {}, id), ' ' + ((lane && lane.title) || ''));
    });
    return [
      ...head(run.wave || run.id, run.goal),
      table([
        ['panel.began', WB.day(run.start)],
        ['panel.state', state],
        ['panel.size', WB.word('size', run.size)],
        ['panel.agents', WB.t('panel.agent_counts', { active: n.running + n.idle, done: n.done, lost: n.lost })],
      ]),
      title('panel.lanes'), ...lanes,
      ...about(),
    ];
  },

  rack(board, rack, live, open) {
    const mine = [...board.agents.values()].filter((a) => a.lane === rack.lane).sort((a, b) => a.start - b.start);
    const boxes = mine.map((a) => {
      const st = board.agentState(a, live);
      const line = st === 'none' ? WB.t('state.none') : WB.agentLine(a, st)[0];
      const last = a.log.filter((e) => e.dir === 'out').slice(-3);
      return WB.el('div', { class: 'agent', onclick: () => open(a.id) },
        WB.el('div', { class: 'nm' }, WB.dot(WB.STATES[st], 'margin-right:6px'), WB.agentName(a)),
        WB.el('div', { class: 'now' }, line),
        ...last.map((e) => WB.el('div', { class: 'last' }, WB.clock(e.t) + '  ' + (e.detail || WB.say(e.say)))));
    });
    const after = rack.after ? WB.el('div', { class: 'sub' }, WB.t('rack.after', { id: rack.after })) : null;
    return [...head(WB.rackName(rack), rack.title || (rack.integ ? WB.t('panel.integrator') : '')), after, ...boxes];
  },

  // The report first, once there is one; what the agent did stands on a page of its own.
  agent(board, a, events, live) {
    const st = board.agentState(a, live);
    const tab = A.tab || (st === 'done' ? 'report' : 'history');
    const page = {
      report: () => [...WB.reportPage(WB.askReport('panel', board, a, live), a, false),
        st === 'done' ? WB.button('report.large', () => openLarge({ view: 'report', agent: a.id })) : null],
      context: () => WB.contextPage(a, board, live),
      history: () => agentHistory(board, a, events(), live),
    }[tab];
    const tabs = ['report', 'context', 'history'].map((t) => WB.button('panel.' + t, () => { A.tab = t; showPanel(); },
      { class: t === tab ? 'on' : '', 'aria-pressed': String(t === tab) }));
    const ended = st === 'done' || st === 'lost';
    return [
      ...head(WB.agentName(a), WB.t('state.' + st) + (ended && a.outcome.key !== 'out.done' ? ' · ' + WB.say(a.outcome) : '')),
      WB.el('div', { class: 'tabs' }, ...tabs), ...page(),
    ].filter(Boolean);
  },

  computer: (p, board, m, killedAt) => WB.computerPage(p, board, m, killedAt),

  machine(board, p) {
    const m = board.machines[p.key], busy = board.busy(p.key);
    const rows = [
      ['panel.now', busy.length ? busy.map((b) => WB.shortWho(board, b.who)).join(', ') : WB.t('machine.idle')],
      ['panel.jobs', String(m.uses)],
      ['panel.errors', String(m.bad)],
    ];
    if (p.key === 'tests') rows.push(['panel.tests', WB.t('panel.counts', { pass: m.pass, fail: m.fail })]);
    const last = m.last.slice().reverse();
    return [...head(WB.label(p), WB.sub(p)), table(rows), opener(p), title('panel.last'), ...last.map((e) => eventRow(e, WB.shortWho(board, e.who)))];
  },

  bank(board, p) {
    const b = board.banks[p.key];
    const last = b.last ? [WB.el('div', { class: 'sub' }, WB.t('panel.last_change', { what: WB.eventLine(b.last.e, b.last.ag) }))] : [];
    return [
      ...head(WB.label(p), WB.sub(p)),
      WB.el('div', { class: 'sub' }, WB.t('bank.' + p.key + '.about')),
      table([['panel.reads', String(b.read)], ['panel.writes', String(b.write)]]),
      ...last, opener(p),
    ];
  },

  station(board, p) {
    const s = board.stations.get(p.id);
    const line = s && s.say ? WB.t('panel.used', { n: Math.max(1, s.count), t: WB.clock(s.t), what: WB.say(s.say) })
      : WB.t(WB.UNSEEN.has(p.id) ? 'panel.unseen' : 'panel.unused');
    return [...head(WB.label(p), WB.sub(p)), WB.el('div', {}, line)];
  },
};

// A panel is swapped in only when it changed: rebuilt several times a second, a long list would jump while it is
// scrolled.
WB.showPanel = function (name, ...args) {
  const next = WB.el('div', {}, ...PANELS[name](...args));
  const panel = document.getElementById('panel');
  const same = panel.wbShown && panel.wbName === name && panel.wbShown.isEqualNode(next);
  if (same) return;
  panel.wbName = name;
  panel.wbShown = next.cloneNode(true);
  panel.replaceChildren(...next.childNodes);
};

// A fixed message in the panel; the next panel replaces it whatever it holds.
WB.panelText = function (key) {
  const panel = document.getElementById('panel');
  panel.wbShown = null;
  panel.replaceChildren(WB.el('h2', {}, WB.t(key)));
};
