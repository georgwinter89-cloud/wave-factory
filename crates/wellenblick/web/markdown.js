// A small reader for Markdown: headings, paragraphs, lists, tables, code, bold, and links as text with their address.
// Everything is made with WB.el; HTML in the text stays text. The text can be a megabyte long and of any shape, so nothing
// here calls itself, and nothing looks through the same stretch twice.
'use strict';

const FENCE = /^ *(```+|~~~+)/, HEADING = /^ {0,3}(#{1,6}) +(.*)$/, ITEM = /^( *)([-*+]|\d{1,9}[.)])(?: +(.*))?$/;
const RULE_LINE = /^ {0,3}([-*_])(?: *\1){2,} *$/, TABLE_LINE = /^ *\|?(?: *:?-+:? *\|)+(?: *:?-+:? *)?$/;
// A line above this length is no line of a table's dashes; the pattern would take long to find that out.
const DASHES = 2000;
// How deep lists may lie in each other; a deeper item stays at the last level.
const DEEPEST = 10;

// The text's blocks in order: { type, text, … } with `line`, where it begins. What stands between <!-- and --> is left out.
WB.blocks = function (text) {
  const out = [], lines = text.split(/\r?\n/);
  let open = null;
  const add = (b) => { out.push(b); return b; };
  for (let i = 0; i < lines.length; i++) {
    let line = lines[i];
    const fence = FENCE.exec(line);
    if (fence) {
      const code = [], end = fence[1], at = i;
      while (++i < lines.length && !lines[i].trim().startsWith(end)) code.push(lines[i]);
      add({ type: 'code', text: code.join('\n'), line: at });
      open = null;
      continue;
    }
    const from = line.indexOf('<!--');
    // Inside `code` it is a word like others.
    if (from >= 0 && !line.slice(0, from).includes('`')) {
      let to = line.indexOf('-->', from + 4), rest = to >= 0 ? line.slice(to + 3) : '';
      while (to < 0 && ++i < lines.length) {
        to = lines[i].indexOf('-->');
        if (to >= 0) rest = lines[i].slice(to + 3);
      }
      line = line.slice(0, from) + rest;
      if (!line.trim()) continue;
    }
    if (!line.trim()) { open = null; continue; }
    const heading = HEADING.exec(line), item = ITEM.exec(line);
    if (heading) {
      add({ type: 'heading', level: heading[1].length, text: heading[2].trim(), line: i });
      open = null;
    } else if (RULE_LINE.test(line)) open = null;
    else if (item) open = add({ type: 'item', indent: item[1].length, number: parseInt(item[2], 10) || 0, text: item[3] || '', line: i });
    else if (line.includes('|') && i + 1 < lines.length && lines[i + 1].includes('|') && lines[i + 1].length < DASHES && TABLE_LINE.test(lines[i + 1])) {
      const table = add({ type: 'table', head: cells(line), rows: [], line: i++, text: '' });
      while (i + 1 < lines.length && lines[i + 1].includes('|')) table.rows.push(cells(lines[++i]));
      open = null;
    } else {
      const quote = line.trim().startsWith('>'), words = quote ? line.trim().slice(1).trim() : line.trim();
      if (open) open.text += ' ' + words; else open = add({ type: quote ? 'quote' : 'text', text: words, line: i });
    }
  }
  return out;
};

// A table's row; `\|` is a bar inside a cell.
function cells(line) {
  const out = [''];
  const s = line.trim().replace(/^\|/, '');
  for (let i = 0; i < s.length; i++) {
    if (s[i] === '\\' && s[i + 1] === '|') { out[out.length - 1] += '|'; i++; } else if (s[i] === '|') out.push('');
    else out[out.length - 1] += s[i];
  }
  if (!out[out.length - 1].trim()) out.pop();
  return out.map((c) => c.trim());
}

// Text with `code`, **bold** and [links](address) as elements and strings.
WB.inline = function (s) {
  const out = [], next = {};
  let bold = null, plain = '';
  // Where a mark comes next, looked for once: a text of nothing but open marks must not take for ever.
  const find = (mark, from) => {
    if (next[mark] === undefined || (next[mark] >= 0 && next[mark] < from)) next[mark] = s.indexOf(mark, from);
    return next[mark];
  };
  const put = (x) => (bold || out).push(x);
  const flush = () => { if (plain) put(plain); plain = ''; };
  for (let i = 0; i < s.length;) {
    if (s[i] === '`') {
      let ticks = '`';
      while (s[i + ticks.length] === '`') ticks += '`';
      const end = ticks.length < 4 ? find(ticks, i + ticks.length) : -1;
      if (end >= 0) {
        flush();
        put(WB.el('code', {}, s.slice(i + ticks.length, end).trim() || ' '));
        i = end + ticks.length;
      } else { plain += ticks; i += ticks.length; }
    } else if (s.startsWith('**', i) && (bold || find('**', i + 2) >= 0)) {
      flush();
      if (bold) { out.push(WB.el('b', {}, ...bold)); bold = null; } else bold = [];
      i += 2;
    } else if (s[i] === '[') {
      const mid = find('](', i + 1), end = mid < 0 ? -1 : find(')', mid + 2);
      if (end < 0 || find(']', i + 1) !== mid) { plain += s[i++]; continue; }
      const name = s.slice(i + 1, mid), to = s.slice(mid + 2, end);
      plain += name.replace(/[`*]/g, '') + (name === to ? '' : ' (' + to + ')');
      i = end + 1;
    } else if (s[i] === '\\' && /[!-/:-@[-`{-~]/.test(s[i + 1] || '')) { plain += s[i + 1]; i += 2; } else plain += s[i++];
  }
  flush();
  // A mark that was opened and not closed is no bold text.
  if (bold) out.push('**', ...bold);
  return out;
};

function tableOf(b) {
  const row = (tag, r) => WB.el('tr', {}, ...b.head.map((_, i) => WB.el(tag, {}, ...WB.inline(r[i] || ''))));
  return WB.el('div', { class: 'wide' },
    WB.el('table', {}, WB.el('thead', {}, row('th', b.head)), WB.el('tbody', {}, ...b.rows.map((r) => row('td', r)))),
    b.rows.length ? null : WB.dim(WB.t('docs.no_rows')));
}

const BLOCK = {
  heading: (b) => WB.el('h' + Math.min(6, b.level + 1), {}, ...WB.inline(b.text)),
  text: (b) => WB.el('p', {}, ...WB.inline(b.text)),
  quote: (b) => WB.el('blockquote', {}, ...WB.inline(b.text)),
  code: (b) => WB.el('pre', {}, b.text),
  table: tableOf,
};

// Blocks as elements; items that follow each other become lists in lists.
WB.blocksToElements = function (blocks) {
  const out = [];
  let lists = [];
  for (const b of blocks) {
    if (b.type !== 'item') {
      lists = [];
      out.push(BLOCK[b.type](b));
      continue;
    }
    while (lists.length > 1 && lists[lists.length - 1].indent > b.indent) lists.pop();
    const top = lists[lists.length - 1], tag = b.number ? 'ol' : 'ul';
    if (!top || (top.indent < b.indent && lists.length < DEEPEST) || (top.tag !== tag && top.indent >= b.indent)) {
      const list = { indent: b.indent, tag, at: WB.el(tag, {}), item: null };
      const deeper = top && top.indent < b.indent;
      if (top && !deeper) lists.pop();
      const parent = lists[lists.length - 1];
      if (parent) parent.item.append(list.at); else out.push(list.at);
      lists.push(list);
    }
    const list = lists[lists.length - 1];
    list.item = WB.el('li', { value: b.number || null }, ...WB.inline(b.text));
    list.at.append(list.item);
  }
  return out;
};

// How much of a text is drawn at first.
const BLOCKS_AT_ONCE = 1500;

WB.markdown = function (text, key) {
  const blocks = WB.blocks(text), n = A.more.get(key) || BLOCKS_AT_ONCE;
  return [...WB.blocksToElements(blocks.slice(0, n)), WB.rest(blocks.length, n, key)].filter(Boolean);
};
