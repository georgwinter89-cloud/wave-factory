// The settings page in the large view: its two pages, the foot with every change, and the controls they share.
'use strict';

// A number with − and +. `step` and the limits are in the value's own unit.
function stepper(part, key, step, min, max) {
  const v = chosen(part, key), off = locked(part, key);
  const button = (sign, d, word) => WB.el('button', {
    'data-k': key + d, 'aria-label': WB.t(word), disabled: off || (d < 0 ? v <= min : v >= max),
    onclick: () => change(part, key, WB.clamp(v + d * step, min, max)),
  }, sign);
  return WB.el('div', { class: 'step', role: 'group', 'aria-label': WB.t('set.' + key) },
    button('−', -1, 'set.less'), WB.el('output', {}, inWords(key, v)), button('+', 1, 'set.more'));
}

// One of a few values. One that holds today and is none of them is offered, too.
function pick(key, options) {
  const v = chosen('project', key), today = holds(S.data, 'project', key);
  const all = today == null || options.includes(today) ? options : [...options, today];
  return WB.el('div', { class: 'pick', role: 'group', 'aria-label': WB.t('set.' + key) }, ...all.map((x) => WB.el('button', {
    'data-k': key + x, class: x === v ? 'on' : '', 'aria-pressed': String(x === v), disabled: locked('project', key),
    onclick: () => change('project', key, x),
  }, inWords(key, x))));
}

const settingRow = (key, about, control, values) => WB.el('div', { class: 'setting' },
  WB.el('div', {}, WB.el('strong', {}, WB.t('set.' + key)), WB.el('p', {}, WB.t(about, values))), control);

function tabButton(tab, about) {
  return WB.el('button', { class: S.tab === tab ? 'on' : '', 'data-k': 'tab.' + tab, onclick: () => updateSettings({ tab }) },
    WB.t('set.' + tab), WB.el('small', {}, about));
}

// Why nothing can be saved: a reason the page has words for, or that it cannot be.
function whyNot() {
  const key = 'set.why.' + String(S.data.why_not).split('.').pop();
  return WB.t(key) === key ? WB.t('set.why.other') : WB.t(key);
}

function foot() {
  const changes = changesToSave(), n = changes.length;
  const what = !S.data.writable ? [whyNot()]
    : n ? changes.map((c) => WB.el('span', { class: 'delta' }, c.label + ': ' + c.from + ' → ', WB.el('b', {}, c.to)))
      : [WB.t(S.tab === 'machine' ? 'set.when.machine' : 'set.when.project')];
  return [
    S.news ? WB.el('div', { class: 'card ' + S.news.look, role: 'status' }, ...S.news.lines.map((l) => WB.el('div', {}, l))) : null,
    isTyped() ? WB.el('div', { class: 'open' }, WB.t('set.entry.open', { list: WB.t('set.' + S.edit.list) })) : null,
    WB.el('div', { class: 'what' }, ...what),
    WB.button('set.reset', resetSettings, { disabled: (!n && !S.edit) || S.saving, 'data-k': 'reset' }),
    WB.button(S.saving ? 'set.saving' : 'set.save', saveSettings, { class: 'go', disabled: !n || frozen(), 'data-k': 'save' }),
  ];
}

VIEWS.settings = {
  params: [],
  // Read anew every time it is opened; what the owner changed before is still there.
  opened: loadSettings,
  build() {
    this.memory = memorySection();
    this.lights = WB.el('div', { class: 'lights' });
    return [WB.el('div', { class: 'lst' }), WB.el('div', { class: 'main' }, this.memory.at, WB.el('div', {})), WB.el('div', { class: 'foot' })];
  },
  draw(o, [nav, main, foot_], info) {
    const [memoryAt, rest] = main.children;
    WB.fill(info, 'none', () => []);
    memoryAt.classList.toggle('hidden', !S.data || S.tab !== 'machine');
    WB.fill(nav, [S.tab, S.data && S.data.project.name], () => [
      tabButton('machine', WB.t('set.machine.about')), tabButton('project', S.data ? S.data.project.name : ''),
    ]);
    if (!S.data) {
      WB.fill(foot_, 'none', () => []);
      WB.fill(rest, ['none', S.status], () => [S.status === null ? WB.dim(WB.t('panel.loading')) : askAgain(S.status, loadSettings)]);
      return WB.t('set.title');
    }
    if (S.tab === 'machine') {
      const now = placesNow();
      this.memory.draw();
      WB.fill(this.lights, [S.rev, now], () => lights(now));
    }
    WB.fill(rest, [S.rev, S.tab], () => (S.tab === 'machine' ? machinePage(this.lights) : projectPage()));
    WB.fill(foot_, [S.rev, S.tab, isTyped()], foot);
    toTop(main, S.tab);
    return WB.t('set.title');
  },
};
