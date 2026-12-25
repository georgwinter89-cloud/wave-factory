// Which lock was held from when to when in a wave that is over, worked out from the runs that take one. Nobody wrote the
// locks down, so a lock that no run shows is not known.
'use strict';

const TAKES = { 'act.device': (e) => e.target.slice(2), 'act.reds_rerun': () => 'gate' };
const GATES = ['g:A', 'g:B'];

// The runs in the order in which they got their lock: {id, who, from, to, ends}. `who` is the actor, or empty when nobody can
// say it. Without `ends` nothing tells how the run ended, and `to` is the last that was heard of it.
WV.lockRuns = function (events) {
  const gates = new Map(), calls = new Map(), asked = [], heard = new Map();
  for (const e of events) {
    heard.set(e.who, e.t);
    const key = e.who + '/' + e.call;
    if (e.who === 'gate') {
      // The record of a gate: `gate-a-2/start`, `gate-a-2/step0`, `gate-a-2/end`.
      const name = e.call.split('/')[0];
      if (!gates.has(name)) gates.set(name, { id: 'gate', who: '', from: e.t, to: e.t, ends: false, target: e.target });
      Object.assign(gates.get(name), { to: e.t, ends: !!e.over });
    } else if (e.dir === 'out') {
      const id = TAKES[e.say.key];
      if (id) calls.set(key, { id: id(e), who: e.who, from: e.t, to: null, ends: false, bg: e.bg });
      else if (GATES.includes(e.target) && !asked.some((c) => c.key === key && c.target === e.target)) {
        asked.push({ key, target: e.target, who: e.who, from: e.t, to: Infinity, bg: e.bg });
      }
    } else {
      // One in the background goes on after its answer, until a wait of its actor comes back because it is over.
      const over = (c) => (c.bg ? !!e.over && c.who === e.who : true);
      const ends = (c) => { if (over(c)) Object.assign(c, { to: e.t, ends: true }); };
      if (calls.has(key)) ends(calls.get(key));
      if (e.over) for (const c of calls.values()) if (c.bg && !c.ends) ends(c);
      for (const c of asked) if (c.key === key && !c.bg) c.to = e.t;
    }
  }
  for (const g of gates.values()) {
    const by = asked.filter((c) => c.target === g.target && c.from <= g.from && g.from <= c.to).pop();
    if (by) g.who = by.who;
  }
  for (const c of calls.values()) if (!c.ends) c.to = heard.get(c.who);
  // A gate's record begins when the gate has its lock. A call may first have waited for whoever had it, or in vain: as one at a
  // time holds a lock, those that ended before it or whose record says when they ran came first.
  const runs = [...gates.values()];
  for (const c of [...calls.values()].sort((a, b) => a.to - b.to)) {
    const before = runs.filter((r) => r.id === c.id && r.from < c.to && r.to > c.from);
    const from = Math.max(c.from, ...before.map((r) => r.to));
    if (from < c.to || !before.length) runs.push({ ...c, from });
  }
  return runs.sort((a, b) => a.from - b.from);
};

// A lock at a moment of the replay, with the runs that had it until then.
WV.lockAt = function (runs, id, t) {
  const its = runs.filter((r) => r.id === id), begun = its.filter((r) => r.from <= t);
  const now = begun.filter((r) => t < r.to).pop(), last = begun[begun.length - 1];
  const lost = !its.length || (!now && !!last && !last.ends);
  return { id, state: now ? 'held' : lost ? 'unknown' : 'free', by: now ? now.who : '', since: now ? now.from : null, runs: begun };
};
