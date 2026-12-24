// The computer: the memory that all builds of all projects share, and the places for compilers and tests.
'use strict';

const gb = (bytes) => bytes / WB.GB;
const inUnit = (key, x) => WB.t(key, { x: x.toLocaleString(WB.LOCALES[WB.lang], { maximumFractionDigits: x < 10 ? 1 : 0 }) });
WB.size = (bytes) => inUnit('number.gb', gb(bytes));
// The size of a file: small ones are the rule.
WB.fileSize = (bytes) => (bytes < 2 ** 20 ? inUnit('number.kb', bytes / 2 ** 10) : inUnit('number.mb', bytes / 2 ** 20));

// From this part of the limit on the memory counts as full: the next build may be the one that is ended.
const NEARLY_FULL = 0.95;

// How much of all there is, or the amount alone where that is not known.
const partOf = (x, all) => (x == null ? '–' : all ? WB.t('computer.of', { used: WB.size(x), limit: WB.size(all) }) : WB.size(x));

// Every project's use, and how much of it is known by project; `scale` is the number of bytes at the full width.
function memoryBar(ctx, x, y, w, h, m) {
  const scale = m.limit || m.total || 1;
  ctx.fillStyle = '#0a1914';
  WB.rrect(ctx, x, y, w, h, 4);
  ctx.fill();
  let at = x;
  const part = (bytes, color) => {
    const wide = Math.min(x + w - at, (bytes / scale) * w);
    ctx.fillStyle = color;
    if (wide > 0) ctx.fillRect(at, y, wide, h);
    at += Math.max(0, wide);
  };
  const known = m.used_by.reduce((sum, u) => sum + u.bytes, 0);
  for (const u of m.used_by) part(u.bytes, WB.projectColor(u.project));
  if (m.used > known) part(m.used - known, '#4b5a54');
  ctx.strokeStyle = '#2f6450';
  ctx.lineWidth = 1;
  WB.rrect(ctx, x, y, w, h, 4);
  ctx.stroke();
}

WB.drawComputer = function (ctx, p, m, now) {
  if (!m) return;
  const full = m.limit && m.used >= m.limit * NEARLY_FULL;
  WB.chip(ctx, p.x, p.y, p.w, p.h, { pins: false, r: 8, edge: full ? '#ffb347' : m.waiting.length ? '#7a5a1c' : '#2f4a40' });
  WB.text(ctx, WB.caps(WB.label(p)), p.x + 14, p.y + 17, 11, WB.SILK, { bold: true, max: 170 });
  if (m.used != null) {
    WB.text(ctx, partOf(m.used, m.limit), p.x + p.w - 14, p.y + 17, 11.5, full ? '#ffd89a' : '#fff', { align: 'right', bold: true, max: 170 });
    memoryBar(ctx, p.x + 14, p.y + 30, p.w - 28, 20, m);
  } else WB.text(ctx, WB.t('computer.no_memory'), p.x + 14, p.y + 40, 11, WB.SILK, { max: p.w - 28 });
  // The places, as many as two rows hold; more than that are drawn smaller.
  const n = Math.max(1, m.slots || 0, m.holding.length), row = Math.ceil(n / 2) > 16 ? Math.ceil(n / 2) : 16;
  const pitch = (p.w - 28) / row, size = Math.min(14, pitch * 0.72);
  for (let i = 0; i < n; i++) {
    const h = m.holding[i], x = p.x + 14 + (i % row) * pitch, y = p.y + 60 + Math.floor(i / row) * 20;
    ctx.fillStyle = h ? WB.projectColor(h.project) : '#0e211a';
    ctx.globalAlpha = h ? 0.8 + 0.2 * Math.sin(now / 400 + i) : 1;
    ctx.fillRect(x, y, size, size);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = '#234a3b';
    ctx.lineWidth = 1;
    ctx.strokeRect(x, y, size, size);
  }
  const waits = m.waiting.length;
  WB.text(ctx, WB.t('computer.building', { n: m.holding.length }), p.x + 14, p.y + 114, 11, '#cfe8dc', { max: 165 });
  WB.text(ctx, waits ? WB.t('computer.waiting', { n: waits }) : WB.t('computer.no_queue'), p.x + p.w - 14, p.y + 114, 11, waits ? '#ffcf8a' : WB.SILK, { align: 'right', max: 170 });
};

// Who holds a place or waits for one. The label names an agent of this wave only when the project is this one.
function placeRow(board, x) {
  const who = WB.who(x.mine ? board : null, null, x.who);
  return WB.el('div', { class: 'place' },
    WB.el('i', { style: 'background:' + WB.projectColor(x.project) }),
    WB.el('div', {}, WB.person(who), ' · ' + x.project, WB.el('span', { class: 's' }, [x.what, x.since ? WB.t('computer.since', { t: WB.clock(x.since) }) : ''].filter(Boolean).join(' · '))));
}

// The panel's elements; `killedAt` is when this page saw the limit end a build.
WB.computerPage = function (p, board, m, killedAt) {
  const list = (key, all, none_) => [title(key), ...(all.length ? all.map((x) => placeRow(board, x)) : [WB.dim(WB.t(none_))])];
  return [
    ...head(WB.label(p), WB.sub(p)),
    m.killed ? WB.el('div', { class: 'card warn' }, WB.t('computer.killed', { n: m.killed }) + (killedAt ? ' ' + WB.t('time.last', { t: WB.clock(killedAt) }) : '')) : null,
    table([
      ['computer.memory', partOf(m.used, m.limit)],
      ['computer.free', partOf(m.available, m.total)],
      ['computer.slots', WB.t('computer.taken', { n: m.holding.length, slots: m.slots == null ? '–' : m.slots })],
    ]),
    ...m.used_by.map((u) => WB.el('div', { class: 'place' }, WB.el('i', { style: 'background:' + WB.projectColor(u.project) }), WB.el('div', {}, u.project + ' · ' + WB.size(u.bytes)))),
    ...list('computer.who_builds', m.holding, 'computer.nobody'),
    ...list('computer.who_waits', m.waiting, 'computer.no_queue'),
  ];
};
