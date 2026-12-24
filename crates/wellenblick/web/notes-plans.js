// The other two pages with switches: the build rules, proposed or in force, and the wave that has not started.
'use strict';

// ---- the build rules ----

// A rule in its parts: { core, more, why }. The core stands in bold at its beginning, the reason as `*Why: …*` at its end; a
// rule of another shape stays as it is.
function ruleParts(r) {
  let more = String(r.text || '').trim(), why = '';
  const at = more.lastIndexOf('*Why:');
  if (at >= 0 && more.endsWith('*')) {
    why = more.slice(at + 5, -1).trim();
    more = more.slice(0, at).trim();
  }
  if (!r.core) return { core: '', more, why };
  const bold = [`**${r.core}**`, `**${r.core}.**`, r.core].find((b) => more.startsWith(b));
  if (bold) more = more.slice(bold.length).replace(/^[.:]? */, '');
  return { core: /[.!?:]$/.test(r.core) ? r.core : r.core + '.', more, why };
}

const ruleRow = (now) => (r) => {
  const { core, more, why } = ruleParts(r);
  const lead = [now && r.n != null ? r.n + '. ' : null, ...(core ? [WB.el('b', {}, WB.inline(core)), ' '] : [])].filter(Boolean);
  return entryRow(now ? 'good' : 'ask', [
    ...entryText(more, r.key, lead),
    why ? WB.el('div', { class: 'small' }, WB.inline(why)) : null,
  ], noteSwitch(r, WB.t('notes.rule', { text: inShort(r.core || r.text) }), now,
    [{ value: false, text: WB.t('notes.rule.proposed'), look: 'later' }, { value: true, text: WB.t('notes.rule.holds') }], 'holds',
    ifOther(now, (holds) => switchNote({ do: 'rule', mark: r.mark, holds }, inShort(r.core || r.text)))), now ? '' : 'waits');
};

NOTES.rules = {
  // There can be proposals before there is a first rule.
  file: () => (N.data.rules ? N.data.rules.file : 'factory/BUILD-RULES.md'),
  has: () => allRules(N.data).length > 0,
  waits: () => pointsOf('rules').length,
  draw() {
    const proposed = pointsOf('rules'), hold = rulesIn(N.data), { building } = N.data;
    let group = null;
    const row = (r) => {
      const heading = !r.group || r.group === group ? null : WB.el('h4', { class: 'rule-group' }, r.group);
      group = r.group;
      return [heading, ruleRow(true)(r)];
    };
    return [
      // Every agent reads the rules when it starts, from the very file that a click changes.
      building && canSwitch() ? WB.el('div', { class: 'card' }, WB.t('notes.rules.running', { wave: building.wave })) : null,
      counted(WB.t('notes.rules.proposed'), proposed.length), ...entries(proposed, 'proposed', ruleRow(false)),
      counted(WB.t('notes.rules.hold'), hold.length), ...entries(hold, 'rules', row).flat(),
    ];
  },
};

// ---- the wave that has not started ----
const waitingWave = () => N.data.wave;
const laneName = (l) => [l.id, l.title].filter(Boolean).join(' ');

function laneRow(w, l) {
  const base = l.after ? w.lanes.find((x) => x.id === l.after) : null, stuck = !l.in && !!base && !base.in;
  return entryRow(l.in ? 'good' : 'none', [
    WB.el('p', {}, WB.el('b', {}, l.id), ' ' + (l.title || '')),
    small(l.after ? WB.t(stuck ? 'notes.lane.stuck' : 'notes.lane.after', { id: l.after }) : '', items(l.spec).length ? WB.t('notes.lane.spec', { ids: l.spec.join(', ') }) : ''),
  ], noteSwitch({ mark: w.mark, key: 'lane:' + l.id }, WB.t('rack.lane', { id: l.id }), l.in,
    [{ value: true, text: WB.t('notes.lane.in'), off: stuck }, { value: false, text: WB.t('notes.lane.out'), look: 'later' }], 'in',
    ifOther(l.in, (on) => switchNote({ do: 'lane', wave: w.name, mark: w.mark, id: l.id, in: on }, laneName(l))), 'lane.' + l.id));
}

function sizeRow(w) {
  const sizes = ['small', 'lean', 'full'], none_ = sizes.filter((s) => !w.agents[s]), range = w.agents[w.size];
  return WB.el('div', { class: 'size' }, WB.el('b', {}, WB.t('panel.size')),
    noteSwitch({ mark: w.mark, key: 'size' }, WB.t('panel.size'), w.size, sizes.map((s) => ({ value: s, text: WB.word('size', s), off: none_.includes(s) })), 'size',
      ifOther(w.size, (size) => switchNote({ do: 'size', wave: w.name, mark: w.mark, size }, WB.t('panel.size'))), 'size'),
    WB.el('span', { class: 'small' }, [range ? WB.t('notes.agents', { least: range[0], most: range[1] }) : '',
      none_.length && none_.length < sizes.length ? WB.t('notes.size.never', { sizes: none_.map((s) => WB.word('size', s)).join(', ') }) : ''].filter(Boolean).join(' · ')));
}

// What still keeps the wave from starting, or that nothing does.
function waveState(w) {
  if (!w.lanes.some((l) => l.in)) return WB.el('div', { class: 'card warn' }, WB.t('notes.wave.no_lane'));
  const open = items(w.blocked_by), problems = items(w.problems);
  if (!open.length && !problems.length) {
    return WB.el('div', { class: 'card good' }, WB.t(w.lanes.some((l) => l.in && items(l.spec).length) ? 'notes.wave.ready' : 'notes.wave.no_points'));
  }
  const say = (id) => { const p = specPoints().find((x) => x.id === id); return [id + ' ', ...(p ? WB.inline(p.text) : [])]; };
  return WB.el('div', { class: 'card warn' }, WB.el('b', {}, WB.t('notes.wave.blocked')),
    ...(open.length ? [WB.el('div', {}, WB.t('notes.wave.open', { n: open.length })), WB.el('ul', {}, open.map((id) => WB.el('li', {}, say(id)))),
      WB.button('notes.wave.to_open', () => { N.filter = 'open'; openLarge({ view: 'doc', key: 'spec' }); }, { 'data-k': 'wave:open' })] : []),
    ...(problems.length ? [WB.el('ul', {}, problems.map((p) => WB.el('li', {}, String(p))))] : []));
}

NOTES.wave = {
  file: () => waitingWave().file,
  has: () => !!waitingWave(),
  waits: () => 0,
  draw() {
    const w = waitingWave();
    return [WB.el('h3', {}, w.name), ...entries(w.lanes, 'lanes', (l) => laneRow(w, l)), sizeRow(w), waveState(w)];
  },
};
