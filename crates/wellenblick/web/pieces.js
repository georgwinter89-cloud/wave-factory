// The pieces that the side panel and the large view are built of.
'use strict';

WB.button = (key, act, more) => WB.el('button', { onclick: act, ...more }, WB.t(key));
WB.link = (text, act, more) => WB.el('button', { class: 'link', onclick: act, ...more }, text);
WB.tag = (look, text) => WB.el('span', { class: 'tag ' + look }, text);
WB.dim = (text) => WB.el('div', { class: 'sub' }, text);
const title = (key) => WB.el('h3', {}, WB.t(key));
const head = (name, sub) => [WB.el('h2', {}, name), sub ? WB.dim(sub) : null];
const table = (rows) => WB.el('div', { class: 'kv' }, ...rows.flatMap(([k, v]) => [WB.el('span', {}, WB.t(k)), WB.el('span', {}, v)]));

// Reports and plans are outside input: whatever stands where a text belongs becomes one.
const asText = (v) => (typeof v === 'string' ? v : v == null ? '' : JSON.stringify(v, null, 1));

// A place in the code, `src/lib.rs:41`; a click shows what the wave changed there.
const placeLink = (file, by) => WB.link(asText(file), () => openLarge({ view: 'changes', file: asText(file), by: by || '' }));

// Fills a part of the large view, only when `key` or the language says that it changed: a list that is rebuilt while
// somebody scrolls or types in it would jump. The element that had the keyboard gets it back by its `data-k`. What cannot
// be made says so, and is tried again only with another key: the same one would fail again, twice a second.
WB.fill = function (at, key, make) {
  const text = JSON.stringify([WB.lang, A.unfolded, key]);
  if (at.wbKey === text) return;
  let kids;
  try {
    kids = make().filter(Boolean);
  } catch (e) {
    console.error(e);
    kids = [WB.el('div', { class: 'card warn' }, WB.t('large.broken'))];
  }
  const active = document.activeElement;
  const had = active && at.contains(active) && active.dataset.k;
  at.wbKey = text;
  at.replaceChildren();
  for (const k of kids) at.append(k);
  const again = had && [...at.querySelectorAll('[data-k]')].find((e) => e.dataset.k === had);
  if (again) again.focus({ preventScroll: true });
};

// A part that shows something else than before begins at its top.
function toTop(at, shows) {
  const text = JSON.stringify(shows);
  if (at.wbShows !== undefined && at.wbShows !== text) at.scrollTop = 0;
  at.wbShows = text;
}

const FOLD_LINES = 4, FOLD_CHARS = 320, FOLD_STEP = 1000;

function unfold(key, n) {
  if (n) A.more.set(key, n); else A.more.delete(key);
  A.unfolded++;
  redraw();
}

// The first lines of a long text, or nothing when it is short enough to be shown whole.
function firstLines(text) {
  let short = text.split('\n', FOLD_LINES + 1).slice(0, FOLD_LINES).join('\n');
  if (short.length > FOLD_CHARS) {
    const space = short.lastIndexOf(' ', FOLD_CHARS);
    // Without a space to cut at, not between the two halves of a character.
    const half = /[\uD800-\uDBFF]/.test(short[FOLD_CHARS - 1]) ? 1 : 0;
    short = short.slice(0, space > FOLD_CHARS / 2 ? space : FOLD_CHARS - half);
  }
  return short.length < text.length ? short : null;
}

// A text as it came, folded to its first lines with "more". `whole`: there is room for all of it.
WB.long = function (text, key, whole) {
  const short = whole ? null : firstLines(text);
  if (short === null) return WB.el('div', { class: 'long' }, text);
  const open = A.more.has(key);
  return WB.el('div', { class: 'long' }, open ? text : short + ' … ',
    WB.link(WB.t(open ? 'more.less' : 'more.more'), () => unfold(key, open ? 0 : 1), { 'data-k': key }));
};

// The first `n` of many elements and a button for more of them. `items` are made into elements only when shown.
WB.some = function (items, key, n, make) {
  const [first, rest] = WB.first(items, key, n);
  return [...first.map(make), rest].filter(Boolean);
};

// As many of a list as are shown, `n` until somebody asked for more, and the button for the others or null.
WB.first = function (list, key, n) {
  const shown = A.more.get(key) || n;
  return [list.slice(0, shown), WB.rest(list.length, shown, key)];
};

// The button for what is not shown yet of `all` things, or nothing.
WB.rest = (all, shown, key) => (all <= shown ? null : WB.el('div', { class: 'rest' },
  WB.link(WB.t('more.rest', { n: all - shown }), () => unfold(key, shown + FOLD_STEP), { 'data-k': key })));

// An agent's name in its colour; a click goes to the agent. Others are named only.
WB.person = (who, more) => (who.id
  ? WB.link(who.name, () => goToAgent(who.id), { style: 'color:' + who.color, ...more })
  : WB.el('span', { style: 'color:' + who.color }, who.name));
