// Words, numbers and times in the page's language. Every visible word is in lang/en.js and lang/de.js.
'use strict';

WB.lang = 'en';
WB.LOCALES = { en: 'en-GB', de: 'de-DE' };
const dict = () => WB.words[WB.lang];

// The phrase for a key; `{name}` is filled from the values. A count of one may have its own phrase, `<key>.one`.
WB.t = function (key, args) {
  const a = args || {};
  const phrase = (a.n === 1 && dict()[key + '.one']) || dict()[key];
  if (phrase === undefined) return key;
  return phrase.replace(/\{(\w+)\}/g, (_, name) => {
    const v = a[name];
    if (v == null) return '';
    if (typeof v === 'object') return WB.say(v);
    return typeof v === 'number' ? v.toLocaleString(WB.LOCALES[WB.lang]) : v;
  });
};

// A phrase the server sent: a key and values.
WB.say = (s) => WB.t(s.key, s.args);

// A word of a family that the project can extend with its own names: a lens, a status.
WB.word = (family, name) => dict()[family + '.' + name] || name;

WB.clock = (t) => {
  if (!t) return '–';
  return new Date(t).toLocaleTimeString(WB.LOCALES[WB.lang], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
};
WB.day = (t) => {
  if (!t) return '–';
  return new Date(t).toLocaleString(WB.LOCALES[WB.lang], { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' });
};
WB.span = (ms) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(s / 3600), m = Math.floor((s % 3600) / 60);
  if (h) return WB.t('time.hours', { h, m });
  if (m) return WB.t('time.minutes', { m, s: s % 60 });
  return WB.t('time.seconds', { s });
};
WB.big = (n) => {
  const near = (x, digits) => x.toLocaleString(WB.LOCALES[WB.lang], { maximumFractionDigits: digits });
  if (n >= 1e6) return WB.t('number.millions', { x: near(n / 1e6, 1) });
  if (n >= 1e3) return WB.t('number.thousands', { x: near(n / 1e3, 0) });
  return String(n || 0);
};
WB.caps = (s) => s.toLocaleUpperCase(WB.LOCALES[WB.lang]);

// What a part of the board is called: its word in the page's language, or a name from the project.
WB.label = (p) => (p.word ? WB.t(p.word) : p.name || '');
WB.sub = (p) => (p.note != null ? p.note : p.word ? WB.t(p.word + '.sub') : '');

WB.rackName = (rack) => (rack.integ ? WB.t('role.integrate') : WB.t('rack.lane', { id: rack.lane }));

// An agent in words: `Checker Safety PA`.
WB.agentName = function (a) {
  let n = WB.t('role.' + a.role);
  if (a.lens) n += ' ' + WB.word('lens', a.lens);
  if (a.lane !== WB.INTEGRATOR) n += ' ' + a.lane;
  else if (a.role !== 'integrate') n += ' · ' + WB.t(a.post ? 'agent.post' : 'agent.joined');
  return a.retry ? n + ' ' + WB.t('agent.retry') : n;
};

// Fills the page's fixed text and tooltips.
WB.translate = function () {
  document.documentElement.lang = WB.lang;
  for (const e of document.querySelectorAll('[data-t]')) e.textContent = WB.t(e.dataset.t);
  for (const e of document.querySelectorAll('[data-tip]')) e.title = WB.t(e.dataset.tip);
  for (const l of Object.keys(WB.LOCALES)) document.getElementById('lang-' + l).classList.toggle('on', l === WB.lang);
};
