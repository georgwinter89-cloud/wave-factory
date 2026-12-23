// The racks and the agents in their slots: what each does right now, and its last commands where there is room.
'use strict';

WB.drawRack = function (ctx, rack, board, now, live) {
  const g = ctx.createLinearGradient(rack.x, rack.y, rack.x + rack.w, rack.y);
  g.addColorStop(0, '#16201d'); g.addColorStop(0.5, '#1b2723'); g.addColorStop(1, '#141c19');
  ctx.fillStyle = g;
  WB.rrect(ctx, rack.x, rack.y, rack.w, rack.h, 8);
  ctx.fill();
  const sel = WB.view.focus === rack.id;
  ctx.strokeStyle = sel ? '#4dffb0' : '#2d4a3f';
  ctx.lineWidth = sel ? 2.5 : 1.2;
  ctx.stroke();
  for (const x of [rack.x + 6, rack.x + rack.w - 6]) for (const y of [rack.y + 6, rack.y + rack.h - 6]) WB.via(ctx, x, y, 2.4);
  const { active, done, all } = board.laneCount(rack.lane, live);
  WB.led(ctx, rack.x + rack.w - 18, rack.y + 15, 5, active ? '#4dffb0' : '#5fb8ff', active ? 0.6 + 0.4 * Math.sin(now / 300 + rack.idx) : done ? 0.4 : 0);
  const waits = !active && !done && rack.after;
  const right = waits ? WB.t('rack.after', { id: rack.after }) : WB.t('rack.count', { active, done });
  const room = rack.w > (waits ? 200 : 300);
  if (room) WB.text(ctx, right, rack.x + rack.w - 30, rack.y + 15, 10, waits ? '#ffcf8a' : WB.SILK, { align: 'right', max: 100 });
  const name = WB.rackName(rack) + (rack.title ? ' · ' + rack.title : '');
  WB.text(ctx, name, rack.x + 14, rack.y + 15, 14.5, '#fff', { bold: true, max: rack.w - (room ? 145 : 44) });
  if (!rack.slots.length) {
    const why = live && !all ? (rack.after ? 'rack.waits' : 'rack.soon') : 'rack.never';
    WB.text(ctx, WB.t(why, { id: rack.after }), rack.cx, rack.cy, 13, WB.SILK, { align: 'center', max: rack.w - 30 });
  }
  for (const id of rack.slots) WB.drawSlot(ctx, board.L.parts.get(id), board, now, live);
};

WB.slotTitle = function (p) {
  const role = WB.t('role.' + p.role);
  if (!p.lens) return p.post ? WB.t('slot.post', { role }) : role;
  const lens = WB.word('lens', p.lens);
  if (p.role === 'second') return WB.t('slot.second', { lens });
  return p.short ? lens : role + ' ' + lens;
};

// What an agent does in one line, and that line's colour.
WB.agentLine = function (ag, st) {
  if (st === 'done' || st === 'lost') return [WB.say(ag.outcome), st === 'done' ? '#8fc9ff' : '#ff8a9a'];
  if (ag.waiting) return [WB.say(ag.waiting), '#ffcf8a'];
  if (ag.now) return [WB.say(ag.now), WB.kindColor(ag.nowKind)];
  return [WB.t('agent.reads_task'), '#bfe'];
};

// An agent's last commands, the newest first, `step` apart.
function commands(ctx, ag, x, y, w, count, size, step) {
  const out = [];
  for (let i = ag.log.length - 1; i >= 0 && out.length < count; i--) if (ag.log[i].dir === 'out') out.push(ag.log[i]);
  for (const e of out) {
    ctx.fillStyle = WB.kindColor(e.kind);
    ctx.fillRect(x, y - size * 0.25, size * 0.45, size * 0.45);
    WB.text(ctx, WB.clock(e.t) + '  ' + (e.detail || WB.say(e.say)), x + size, y, size, '#8fb5a6', { mono: true, max: w - size });
    y += step;
  }
}

WB.drawSlot = function (ctx, p, board, now, live) {
  if (!WB.inView(p.x, p.y, p.w, p.h)) return;
  const ag = WB.slotAgent(board, p);
  const st = ag ? board.agentState(ag, live) : 'none';
  const color = WB.STATES[st];
  const active = st === 'running' || st === 'idle';
  const sel = WB.view.focus === p.id;
  ctx.fillStyle = active ? '#1a2a24' : st === 'none' ? '#101715' : '#141e1b';
  WB.rrect(ctx, p.x, p.y, p.w, p.h, 4);
  ctx.fill();
  ctx.strokeStyle = sel ? '#ffffff' : active ? WB.hexA(color, 0.8) : '#26392f';
  ctx.lineWidth = sel ? 2 : active ? 1.4 : 1;
  ctx.stroke();
  if (ag && st !== 'none') WB.drawContext(ctx, p, ag, board, live);
  // Zoomed in, the text has its size on the screen, a larger one in a large slot, and the slot has room for more.
  const s = WB.view.scale;
  const close = s > 1.3 && p.h * s > 70;
  const k = close ? WB.clamp(Math.min((p.h * s) / 150, (p.w * s) / 330), 1, 1.6) / s : p.h > 100 ? WB.clamp(p.w / 260, 1, 1.35) : 1;
  const tall = close || p.h >= 34;
  const r = tall ? 4.5 * k : Math.min(4.5, p.h / 5);
  const ty = tall ? p.y + 13 * k : p.h >= 22 ? p.y + p.h * 0.3 : p.cy;
  if (active) WB.shine(ctx, p.x + 10 * k, ty, 30 * k, color, 0.18);
  const pulse = { running: 0.6 + 0.4 * Math.sin(now / 180 + WB.hash(p.id)), idle: 0.5, none: 0 }[st];
  WB.led(ctx, p.x + 4 * k + r * 1.6, ty, r, color, pulse === undefined ? 0.45 : pulse);
  const tx = p.x + 8 * k + r * 3.2;
  const bad = ag && ag.bad && p.w > 60 && !close;
  // A narrow slot of the second looks has room for the lens alone.
  const name = p.role === 'second' && p.w < 78 && !close ? WB.word('lens', p.lens) : WB.slotTitle(p);
  const title = name + (close && ag && st !== 'none' ? ' · ' + WB.t('state.' + st) : '');
  const size = tall ? 12 * k : Math.min(11, p.h * 0.45);
  WB.text(ctx, title, tx, ty, size, st === 'none' ? '#7d9a8e' : '#eafff5', { bold: true, max: p.x + p.w - tx - (bad ? 24 : 3) });
  if (bad) WB.text(ctx, '✕' + ag.bad, p.x + p.w - 5, ty, 9.5, '#ff6b7c', { align: 'right' });
  if (p.h < 22 && !close) return;
  if (st === 'none') {
    if (p.h > 45 || close) WB.text(ctx, WB.t(ag || live ? 'state.none' : 'slot.empty'), p.x + 7 * k, p.y + 31 * k, 10.5 * k, '#5d7a6e', { max: p.w - 12 * k });
    return;
  }
  const [line, col] = WB.agentLine(ag, st);
  if (!tall) return WB.text(ctx, line, p.x + 6, p.y + p.h * 0.72, Math.min(10, p.h * 0.36), col, { max: p.w - 10 });
  const ly = p.h < 46 && !close ? p.y + p.h - 10 : p.y + 31 * k;
  WB.text(ctx, line, p.x + 7 * k, ly, (p.h < 46 ? 10.5 : 11.5) * k, col, { bold: close, max: p.w - 12 * k });
  const y = p.y + 48 * k;
  // The lines end above the bar of the context.
  const count = Math.floor((p.y + p.h - y - 5 * k - 5) / (13 * k)) + 1;
  if (count > 0 && WB.readable(9.5 * k)) commands(ctx, ag, p.x + 7 * k, y, p.w - 14 * k, count, 9.5 * k, 13 * k);
};

// The agent a slot shows: the newest one already started at board time, else the first.
WB.slotAgent = function (board, p) {
  let pick = null;
  for (const id of p.agents) {
    const a = board.agents.get(id);
    if (!a) continue;
    if (!pick) pick = a;
    if (a.start && a.start <= board.t && (!pick.start || pick.start > board.t || a.start >= pick.start)) pick = a;
  }
  return pick;
};
