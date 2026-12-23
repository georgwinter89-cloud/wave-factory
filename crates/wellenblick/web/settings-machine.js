// The settings of this computer: the memory limit, the places for compilers and tests, the reserve, the projects.
'use strict';

// What Claude, the browser and the desktop need beyond what they use at the moment, in GB.
const SPARE_GB = 3;
// Where their use is not known, this part of the memory should stay free of builds.
const SPARE_PART = 0.2;
// Where the steppers end. The program allows more: these only stop a slip of the finger. More places than this for each
// core gain nothing; a reserve of more than half the memory would keep builds from ever starting.
const MOST_PER_CORE = 4, MOST_RESERVE_PART = 0.5;
// The same where the computer's cores or memory are not known.
const CORES_UNKNOWN = 16, MOST_RESERVE_GB = 64;

// The memory in GB: all of it, what the builds of each project use, and what everything else does (null: not known).
function memoryNow() {
  const total = S.data.machine.total == null ? null : gb(S.data.machine.total);
  const m = machineNow();
  const parts = m && m.used != null ? m.used_by.map((u) => ({ name: u.project, gb: gb(u.bytes) }))
    : known().filter((p) => p.used).map((p) => ({ name: p.name, gb: gb(p.used) }));
  const sum = parts.reduce((all, p) => all + p.gb, 0);
  const used = m && m.used != null ? Math.max(gb(m.used), sum) : sum;
  const others = m && m.available != null && total ? Math.max(0, total - gb(m.available) - used) : null;
  return { total, parts, used, others };
}

// What the limit means, as [look, phrase]: a warning when it is below what is in use, or leaves the app too little.
function aboutLimit(limit, now) {
  const left = Math.max(0, Math.round(now.total - limit)), values = { limit, left, used: Math.round(now.used), others: Math.round(now.others || 0) };
  if (limit < now.used) return ['warn', WB.t('set.memory.low', values)];
  if (now.others === null) return left < now.total * SPARE_PART ? ['warn', WB.t('set.memory.tight', values)] : ['', WB.t('set.memory.fine', values)];
  return left < now.others + SPARE_GB ? ['warn', WB.t('set.memory.tight_now', values)] : ['', WB.t('set.memory.fine_now', values)];
}

// The bar with the limit to drag. The slider is a real one, so the keyboard moves it, too; it is made once, because one
// that is replaced while it is dragged lets go.
function memorySection() {
  const big = WB.el('b', {}), segments = WB.el('div', { class: 'segments' }), message = WB.el('div', {});
  const top = WB.el('div', {});
  const slider = WB.el('input', { type: 'range', min: 0, step: 1, oninput: (e) => change('machine', 'memory_gb', Math.max(1, +e.target.value)) });
  const grip = WB.el('div', { class: 'grip' }, WB.el('span', {}));
  const bar = WB.el('div', { class: 'memory' }, segments, slider, grip);
  const at = WB.el('div', { class: 'sec' }, WB.el('div', { class: 'top' }, top, big), bar, message);
  const draw = () => {
    const now = memoryNow(), limit = chosen('machine', 'memory_gb');
    WB.fill(top, 'top', () => [WB.el('h3', {}, WB.t('set.memory')), WB.el('p', {}, WB.t('set.memory.about'))]);
    const scale = Math.max(Math.round(now.total || 0), limit, 1);
    WB.fill(big, [limit, now.total], () => [WB.el('span', {}, String(limit)), WB.el('em', {}, now.total ? WB.t('set.memory.of', { total: Math.round(now.total) }) : WB.t('number.gb', { x: '' }))]);
    slider.max = scale;
    slider.disabled = locked('machine', 'memory_gb');
    if (+slider.value !== limit) slider.value = limit;
    slider.setAttribute('aria-label', WB.t('set.memory_gb'));
    slider.setAttribute('aria-valuetext', WB.t('number.gb', { x: limit }));
    grip.style.left = (limit / scale) * 100 + '%';
    grip.children[0].textContent = WB.t('set.limit');
    WB.fill(segments, [now, limit], () => segmentsOf(now, limit, scale));
    const [look, text] = now.total ? aboutLimit(limit, now) : ['', ''];
    WB.fill(message, [look, text], () => [text ? WB.el('div', { class: 'card ' + look, role: 'status' }, text) : null]);
  };
  return { at, draw };
}

// From the left: what each project's builds use, what they may still take, what stays free, and what everything else uses.
function segmentsOf(now, limit, scale) {
  const segment = (look, width, name, amount, color) => (width <= 0 ? null : WB.el('div', { class: 'seg ' + look, style: `width:${(width / scale) * 100}%;${color ? 'background:' + color : ''}`, title: `${name} ${amount}` },
    // A narrow part has its words in the tooltip alone.
    ...(width / scale > 0.08 ? [name, WB.el('small', {}, amount)] : [])));
  const size = (x) => WB.size(x * WB.GB), others = now.others || 0;
  const known_ = now.parts.reduce((sum, p) => sum + p.gb, 0);
  const may = Math.min(limit, scale - others) - now.used, rest = scale - others - Math.max(limit, now.used);
  return [
    ...now.parts.map((p) => segment('', p.gb, p.name, size(p.gb), WB.projectColor(p.name))),
    segment('', now.used - known_ > 0.05 ? now.used - known_ : 0, WB.t('set.memory.unnamed'), size(now.used - known_), '#7d9c8f'),
    segment('free', may, WB.t('set.memory.may'), size(may)),
    segment('rest', rest, WB.t('set.memory.rest'), size(rest)),
    segment('used', others, WB.t('set.memory.others'), size(others)),
  ];
}

// Who holds places now, as [project, number], and how many wait (null: not known).
function placesNow() {
  const m = machineNow();
  if (!m) return { held: known().filter((p) => p.slots).map((p) => [p.name, p.slots]), waiting: null };
  const held = new Map();
  for (const h of m.holding) held.set(h.project, (held.get(h.project) || 0) + 1);
  return { held: [...held], waiting: m.waiting.length };
}

// More lights than this would only be a pattern.
const LIGHTS = 128, WAITING_LIGHTS = 12;

// The places as lights. They lie in an element of their own: they change with every build that starts or ends, and what is
// typed below them must stay as it is.
function lights({ held, waiting }) {
  const n = chosen('machine', 'slots'), colors = held.flatMap(([name, count]) => Array(count).fill(WB.projectColor(name)));
  const all = Array.from({ length: Math.min(n, LIGHTS) }, (_, i) => WB.el('i', { style: colors[i] ? 'background:' + colors[i] : '' }));
  return [...all, n > LIGHTS ? WB.el('span', {}, '+' + (n - LIGHTS)) : null,
    waiting === null ? null : WB.el('span', {}, WB.t('set.waiting', { n: waiting })),
    ...Array.from({ length: Math.min(waiting || 0, WAITING_LIGHTS) }, () => WB.el('i', { class: 'w' }))];
}

function projectRow(p) {
  const on = isProtected(p), was = !!p.protected;
  const state = on !== was ? WB.t(on ? 'set.protect.next' : 'set.protect.ends')
    : p.building_outside ? WB.t('set.outside')
      : [p.used ? WB.size(p.used) : '', p.slots ? WB.t('set.places', { n: p.slots }) : ''].filter(Boolean).join(' · ') || WB.t('machine.idle');
  return WB.el('div', { class: 'project' },
    WB.el('i', { style: on ? 'background:' + WB.projectColor(p.name) : '' }), WB.el('b', {}, p.name), WB.el('code', { title: p.path }, p.path),
    WB.el('span', { class: on !== was || p.building_outside ? 'warn' : '' }, state),
    WB.button(on ? 'set.remove' : 'set.add', () => protect(p.path, !on), { 'data-k': 'project.' + p.path, disabled: frozen() }));
}

function addFolder() {
  const path = S.folder.trim();
  if (!path || frozen()) return;
  S.folder = '';
  protect(path, true);
}

// `lightsAt`: the element of the lights.
function machinePage(lightsAt) {
  const { cores, projects, total } = S.data.machine;
  // Folders typed here are not known yet.
  const typed = S.draft.protect.filter((path) => !projects.some((p) => p.path === path)).map((path) => ({ name: lastPart(path), path, protected: false }));
  const all = [...projects, ...typed], inside = all.filter(isProtected), outside = all.filter((p) => !isProtected(p));
  const list = (rows, none_) => (rows.length ? rows.map(projectRow) : [WB.dim(WB.t(none_))]);
  const folder = WB.el('input', {
    type: 'text', placeholder: WB.t('set.folder.example'), 'aria-label': WB.t('set.folder'), 'data-k': 'folder', disabled: frozen(),
    oninput: (e) => { S.folder = e.target.value; }, onkeydown: (e) => { if (e.key === 'Enter') addFolder(); },
  });
  folder.value = S.folder;
  return [
    WB.el('div', { class: 'sec' },
      WB.el('div', { class: 'top' },
        WB.el('div', {}, WB.el('h3', {}, WB.t('set.slots.title')), WB.el('p', {}, WB.t('set.slots.about', { n: S.data.machine.defaults.slots }))),
        stepper('machine', 'slots', 1, 1, Math.max(MOST_PER_CORE * (cores || CORES_UNKNOWN), chosen('machine', 'slots')))),
      lightsAt),
    WB.el('div', { class: 'sec' }, settingRow('reserve_gb', 'set.reserve.about', stepper('machine', 'reserve_gb', 1, 0, total ? Math.floor(gb(total) * MOST_RESERVE_PART) : MOST_RESERVE_GB))),
    WB.el('div', { class: 'sec' },
      WB.el('h3', {}, WB.t('set.projects')), WB.el('p', {}, WB.t('set.projects.about')), ...list(inside, 'set.projects.none'),
      WB.el('h3', {}, WB.t('set.outside.title')), ...list(outside, 'set.outside.none'),
      WB.el('div', { class: 'add' }, folder, WB.button('set.add', addFolder, { 'data-k': 'folder.add', disabled: frozen() }))),
  ];
}
