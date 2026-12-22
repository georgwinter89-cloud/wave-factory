// What an event says in one line: who did what.
'use strict';

const actorName = (e, ag) => {
  if (ag) return WB.agentName(ag);
  return { desk: WB.t('part.desk'), git: WB.t('machine.git'), gate: WB.t('lock.gate') }[e.who] || e.who;
};

// Whether an event is worth a line; reads of ordinary files are not.
WB.isNews = function (e) {
  if (e.kind === 'other' || e.kind === 'wait') return false;
  if (e.kind === 'read') return e.target.startsWith('b:') && e.dir === 'back';
  if (e.dir === 'out' || e.who === 'gate') return true;
  return WB.failed(e) || e.pass != null || (e.kind === 'msg' && e.call === 'prompt');
};

WB.eventLine = function (e, ag) {
  const who = actorName(e, ag);
  const what = WB.say(e.say);
  if (e.call === 'prompt') {
    if (e.target === 'owner') return WB.t('line.owner', { who: WB.t('part.owner') });
    return WB.t(ag ? 'line.starts' : 'line.notice', { who, what: e.detail || what });
  }
  if (e.pass != null) return WB.t('line.tests', { who, pass: e.pass, fail: e.fail });
  if (WB.failed(e) && e.who !== 'gate') return WB.t('line.failed', { who, what });
  return WB.t('line.did', { who, what });
};

WB.renderTicker = function (board) {
  const ol = document.getElementById('ticker');
  const items = board.ticker.slice(-16).reverse();
  const lines = items.map(({ e, ag }) => [WB.clock(e.t), WB.eventLine(e, ag), WB.failed(e) ? WB.BAD : WB.kindColor(e.kind)]);
  const key = lines.join('|');
  if (ol.dataset.key === key) return;
  ol.dataset.key = key;
  // Only a line that was not there yet lights up.
  const told = new Set([...ol.children].map((li) => li.textContent));
  ol.replaceChildren(...lines.map(([t, line, color]) => WB.el(
    'li',
    { title: line, class: told.has(t + line) ? '' : 'new', style: `border-left:3px solid ${color};padding-left:6px` },
    WB.el('span', { class: 't' }, t), line,
  )));
};
