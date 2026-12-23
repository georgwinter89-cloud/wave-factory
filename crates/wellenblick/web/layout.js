// The board's layout: every part's rectangle. Its height and its regions follow the wave: a small one needs no room
// for an integrator, a large one puts its lanes in two rows.
'use strict';

WB.W = 2200;

// The project's knowledge: [key, file]. What each is for is in the language files.
WB.BANKS = [
  ['agents', 'AGENTS.md'], ['decisions', 'factory/DECISIONS.md'], ['contracts', 'factory/CONTRACTS.md'],
  ['waves', 'factory/waves/'], ['open', 'factory/OPEN.md'], ['reds', 'factory/KNOWN-REDS.md'],
  ['rules', 'factory/BUILD-RULES.md'], ['upkeep', 'factory/UPKEEP.md'],
];

// The machines and their heights at rest; the project's devices come after the quick checks.
WB.machines = (info) => [
  { key: 'compiler', h: 150 }, { key: 'tests', h: 120 }, { key: 'precheck', h: 84 },
  ...info.devices.map((d) => ({ key: 'dev-' + d.name, h: 72, name: d.name, note: d.note })),
  { key: 'web', h: 70 }, { key: 'files', h: 84 }, { key: 'git', h: 92 },
];

const RACKS_X = 300, RACKS_W = 1400, RACKS_Y = 330, GAP = 16;

WB.layout = function (agents, run, info, computer) {
  const L = { parts: new Map(), racks: [], slotOf: new Map(), skeleton: [], routes: new Map(), info };
  const add = (p) => { p.cx = p.x + p.w / 2; p.cy = p.y + p.h / 2; L.parts.set(p.id, p); return p; };
  lanesOf(L, agents, run);
  heights(L);
  add({ id: 'owner', type: 'person', word: 'part.owner', x: 560, y: 36, w: 140, h: 128 });
  add({ id: 'quest', type: 'chip', word: 'part.quest', x: 730, y: 70, w: 230, h: 62 });
  add({ id: 'desk', type: 'desk', word: 'part.desk', x: 990, y: 36, w: 340, h: 130 });
  add({ id: 'helper', type: 'chip', word: 'part.helper', x: 1370, y: 70, w: 190, h: 62 });
  add({ id: 'locks', type: 'locks', word: 'part.locks', x: 1600, y: 36, w: 170, h: 130 });
  if (computer) add({ id: 'computer', type: 'computer', word: 'part.computer', x: 1790, y: 36, w: 380, h: 130 });
  add({ id: 'script', type: 'script', word: 'part.script', x: RACKS_X, y: 200, w: RACKS_W, h: 86 });
  const pitch = WB.clamp(L.y.gate / WB.BANKS.length, 100, 124);
  WB.BANKS.forEach(([k, file], idx) => add({
    id: 'b:' + k, type: 'bank', key: k, word: 'bank.' + k, note: file, idx, x: 30, y: 60 + idx * pitch, w: 214, h: pitch - 14,
  }));
  machineHall(L, add);
  WB.addStations(L, add);
  laneRacks(L, add, agents, run);
  if (L.integrator) {
    const rack = add({
      id: 'rack:' + WB.INTEGRATOR, type: 'rack', lane: WB.INTEGRATOR, integ: true, flat: true, idx: 0, row: 0,
      x: RACKS_X, y: L.y.int, w: RACKS_W, h: 195, slots: [],
    });
    L.racks.push(rack);
    WB.fillFlat(L, add, rack, agents.filter((a) => a.lane === WB.INTEGRATOR), run);
  }
  WB.skeleton(L);
  return L;
};

function lanesOf(L, agents, run) {
  const known = run ? run.lanes : [];
  L.lanes = known.map((l) => l.id);
  for (const a of agents) if (a.lane !== WB.INTEGRATOR && !L.lanes.includes(a.lane)) L.lanes.push(a.lane);
  // The page hears of agents and of the run one after the other: an agent may be there before its lane.
  L.about = new Map(known.map((l) => [l.id, l]));
  L.integrator = !!(run && run.integrator) || agents.some((a) => a.lane === WB.INTEGRATOR);
  L.rows = L.lanes.length > 6 ? 2 : 1;
}

// Where each band of the board begins.
function heights(L) {
  const racks = L.lanes.length > 1 || L.integrator ? 530 : 400;
  const end = RACKS_Y + racks;
  const y = { racks: RACKS_Y, racksEnd: end, bus: end + 6, rail: end + 42, int: end + 130 };
  y.gate = L.integrator ? y.int + 237 : end + 110;
  L.y = y;
}

function machineHall(L, add) {
  const list = WB.machines(L.info);
  const gap = 12, x = 1790, top = RACKS_Y, bottom = L.y.gate + (L.integrator ? 242 : 330);
  const rest = list.reduce((sum, m) => sum + m.h, 0);
  const k = WB.clamp((bottom - top - gap * (list.length - 1)) / rest, 0.5, 1.15);
  let y = top;
  L.machines = list.map((m) => m.key);
  list.forEach((m, idx) => {
    const own = m.name ? { name: m.name, note: m.note } : { word: 'machine.' + m.key };
    add({ id: 'm:' + m.key, type: 'machine', key: m.key, idx, x, y, w: 380, h: m.h * k, k, ...own });
    y += m.h * k + gap;
  });
  L.y.hallEnd = y - gap;
}

function laneRacks(L, add, agents, run) {
  const perRow = Math.max(1, Math.ceil(L.lanes.length / L.rows));
  const h = (L.y.racksEnd - RACKS_Y - (L.rows - 1) * GAP) / L.rows;
  const w = (RACKS_W - (perRow - 1) * GAP) / perRow;
  L.lanes.forEach((lane, i) => {
    const col = i % perRow, row = Math.floor(i / perRow);
    const about = L.about.get(lane) || { title: '', after: '' };
    const rack = add({
      id: 'rack:' + lane, type: 'rack', lane, title: about.title, after: about.after, idx: i, row, flat: L.lanes.length === 1,
      x: RACKS_X + col * (w + GAP), y: RACKS_Y + row * (h + GAP), w, h, slots: [],
    });
    L.racks.push(rack);
    const mine = agents.filter((a) => a.lane === lane);
    if (rack.flat) WB.fillFlat(L, add, rack, mine, run);
    else WB.fillTall(L, add, rack, mine, run);
  });
}
