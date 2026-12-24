// The settings of this project, as they stand in its wave-factory.toml.
'use strict';

// The stepper of the disk space ends here: more is a slip of the finger. The program allows it.
const MOST_FREE_GB = 1000;

const secondOf = (list) => (listsOfThings.includes(list) ? 'note' : 'run');

// Whether something was typed into the open entry that is not in the draft yet.
function isTyped() {
  if (!S.edit) return false;
  const { list, old, name, text } = S.edit, e = old || {};
  return name !== (e.name || '') || text !== (e[secondOf(list)] || '');
}

// Opens an entry. What was typed into another one is taken over first; where it cannot be, that one stays open.
function editEntry(list, old) {
  if (locked('project', list) || (isTyped() && !takeEntry(false))) return;
  const e = old || {};
  updateSettings({ edit: { list, old, name: e.name || '', text: e[secondOf(list)] || '' } });
}

// Takes what was typed into the draft, and says whether it did: without a name, or a step without a command, there is
// nothing to take. What else stands in an entry, as the command of a program, stays in it.
function takeEntry(remove) {
  if (locked('project', S.edit.list)) return false;
  const { list, old, name, text } = S.edit, entries = (chosen('project', list) || []).slice();
  // Somebody may have changed the list meanwhile: then the entry stands elsewhere, or it is a new one.
  const at = entries.findIndex((e) => alike(e, old));
  const entry = { ...old, name: name.trim(), [secondOf(list)]: text.trim() };
  if (!remove && (!entry.name || (listsOfSteps.includes(list) && !entry.run))) return false;
  if (at < 0) entries.push(...(remove ? [] : [entry])); else entries.splice(at, 1, ...(remove ? [] : [entry]));
  S.edit = null;
  change('project', list, entries);
  return true;
}

function editor() {
  const { list, old } = S.edit, off = locked('project', list);
  const field = (tag, name, word) => {
    const e = WB.el(tag, { 'aria-label': WB.t(word), placeholder: WB.t(word), 'data-k': 'edit.' + name, disabled: off,
      // The foot says that there is something typed.
      oninput: (x) => { S.edit[name] = x.target.value; drawLarge(); } });
    e.value = S.edit[name];
    return e;
  };
  return WB.el('div', { class: 'edit' },
    field('input', 'name', 'set.entry.name'), field('textarea', 'text', secondOf(list) === 'note' ? 'set.entry.note' : 'set.entry.run'),
    WB.el('div', {},
      WB.button('set.entry.take', () => takeEntry(false), { class: 'on', disabled: off }),
      WB.button('set.entry.cancel', () => updateSettings({ edit: null }), { disabled: S.saving }),
      !old ? null : WB.button('set.remove', () => takeEntry(true), { disabled: off })));
}

// A list of the config: its entries, each to be changed, and a button for another one.
function listRows(list) {
  const entries = chosen('project', list) || [], off = locked('project', list), word = WB.t('set.' + list);
  const editing = S.edit && S.edit.list === list, at = editing ? entries.findIndex((e) => alike(e, S.edit.old)) : -1;
  const row = (e, i) => (at === i ? editor() : WB.el('div', { class: 'entry' },
    WB.el('span', {}, word), WB.el('div', {}, WB.el('b', {}, e.name), WB.el('code', {}, e[secondOf(list)] || '')),
    WB.button('set.edit', () => editEntry(list, e), { disabled: off, 'data-k': `${list}.${i}` })));
  const none_ = entries.length ? '' : WB.t(off && S.data.writable ? 'set.hidden' : 'set.no_entry');
  return [
    ...entries.map(row),
    editing && at < 0 ? editor() : WB.el('div', { class: 'entry' }, WB.el('span', {}, entries.length ? '' : word), WB.dim(none_),
      WB.button('set.add', () => editEntry(list, null), { disabled: off, 'data-k': list + '.add' })),
  ];
}

function projectPage() {
  const { locked: keys, auto_jobs: auto } = S.data.project;
  // A server from before does not know every list.
  const lists = [...listsOfSteps, ...listsOfThings].filter((list) => holds(S.data, 'project', list) !== undefined);
  const lock = WB.el('canvas', { class: 'padlock', width: 44, height: 48 });
  const g = lock.getContext('2d');
  g.scale(2, 2);
  WB.padlock(g, 11, 13, 'kept');
  return [
    WB.el('div', { class: 'sec' },
      WB.el('h3', {}, WB.t('set.waves')),
      settingRow('size', 'set.size.about', pick('size', ['small', 'lean', 'full'])),
      settingRow('scout_model', 'set.scout_model.about', pick('scout_model', ['', 'sonnet', 'haiku'])),
      settingRow('jobs', auto ? 'set.jobs.about' : 'set.jobs.about_plain', pick('jobs', [0, 2, 4, 8]), { n: auto }),
      settingRow('min_free_gb', 'set.min_free_gb.about', stepper('project', 'min_free_gb', 5, 0, MOST_FREE_GB))),
    WB.el('div', { class: 'sec' },
      WB.el('h3', {}, WB.t('set.checks')), WB.el('p', {}, WB.t('set.checks.about')), ...lists.flatMap(listRows)),
    keys.length ? WB.el('div', { class: 'card' }, WB.t('set.locked', { keys: keys.join(', ') })) : null,
    WB.el('div', { class: 'yes' }, lock, WB.el('div', {}, WB.el('b', {}, WB.t('set.yes')), ' ' + WB.t('set.yes.about'))),
  ];
}
