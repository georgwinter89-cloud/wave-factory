// The server's answers for the large view, made by hand in the form both sides agreed on.

export const FOUND = [
  { severity: 'high', file: 'crates/core/src/nested.rs:41', problem: 'A tab counts as one character.', fix: 'Jump to the next stop.' },
  { severity: 'medium', file: 'crates/core/tests/nested.rs', problem: 'An empty child has no test.', fix: 'Add one.' },
  { severity: 'low', file: 'crates/core/src/nested.rs:88', problem: 'push_level does more than push.', fix: 'Rename it.' },
]

export const reports = {
  map: { kind: 'map', earlier: false, data: { map: '# The parser\n\nLists begin in `lists.rs`.' }, findings_for: null },
  build: {
    kind: 'build', earlier: false, findings_for: null,
    data: {
      summary: 'The parser reads lists in lists.', files: ['crates/core/src/nested.rs', 'Cargo.toml'], shared_files: ['Cargo.toml'],
      tests: [{ run: 'cargo test -p core', result: '48 green' }], test_count: '40 before, 48 after', warnings: 0,
      reds: [{ test: 'watch::waits', message: 'timed out', cause: 'load' }], for_owner: ['How deep may lists go?'],
      for_lanes: [{ lane: 'HT', file: 'render.rs', need: 'use ListItem.level' }], later: ['Numbered lists with a start.'],
      head: '5d20be7c5d20be7c5d20be7c5d20be7c5d20be7c', done: true,
    },
  },
  fix: {
    kind: 'fix', earlier: false,
    findings_for: FOUND.map((f, i) => ({ n: i + 1, lens: ['correctness', 'tests', 'upkeep'][i], ...f })),
    data: {
      summary: 'Two fixed, one rejected.', files: [], shared_files: [], tests: [], test_count: 'unchanged', warnings: 0, reds: [], for_owner: [],
      for_lanes: [], later: [], head: 'c09aa41', done: true,
      verdicts: [{ n: 1, verdict: 'fixed', reason: 'It jumps now.' }, { n: 3, verdict: 'rejected', reason: 'The name stands in the contracts.' }],
    },
  },
  find: { kind: 'find', earlier: false, data: { findings: [FOUND[0]] }, findings_for: null },
  scope: { kind: 'scope', earlier: false, data: { lanes: [{ id: 'PA', files: ['src/a.rs', 'src/b.rs'], error: '' }, { id: 'HT', files: [], error: 'no such branch' }] }, findings_for: null },
  branch: { kind: 'branch', earlier: true, data: { commit: 'c09aa41c09aa41', files: ['src/a.rs'], error: '' }, findings_for: null },
}

export const PATCH = `diff --git a/crates/core/src/nested.rs b/crates/core/src/nested.rs
index 1111111..2222222 100644
--- a/crates/core/src/nested.rs
+++ b/crates/core/src/nested.rs
@@ -39,3 +39,4 @@ fn level_of
 fn level_of(line: &str) -> usize {
-    indent / 2
+    let mut indent = 0;
+    indent / 4
 }
`

export const files = {
  cut: false,
  files: [
    { path: 'crates/core/src/nested.rs', added: 96, removed: 4, by: ['a0', 'a2'], open: false },
    { path: 'crates/core/src/a b&c.rs', added: 1, removed: 0, by: ['a0'], open: true },
    { path: 'factory/DECISIONS.md', added: 3, removed: 0, by: [], open: false },
  ],
}

export const change = (over) => ({
  agent: 'a0', who: 'build', commit: 'a81c3f0', time: 1767600540000, subject: 'Read lists in lists', path: 'crates/core/src/nested.rs', patch: PATCH, cut: false, ...over,
})

export const testOf = (i, over = {}) => ({
  crate: i % 3 ? 'core' : 'html', target: 'nested', name: `lists::case_${String(i).padStart(4, '0')}`, outcome: 'ok', message: '', agent: 'a0', who: 'build', time: 2000 + i,
  runs: 3, reds: 0, last: [[2000 + i, 'ok', 'build', 'a0']], ...over,
})
export const runOf = (over) => ({
  agent: 'a0', who: 'build', start: 1500, end: 1600, commit: 'a81c3f0', dirty: false, crate: 'core', target: 'nested', exit: 0, passed: 12, failed: 0, ignored: 1, names: true, whole: false, ...over,
})

const GB = 2 ** 30
export const settings = ({ machine = {}, project = {}, ...over } = {}) => ({
  machine: {
    values: { memory_gb: 32, slots: 20, reserve_gb: 2, ...machine }, defaults: { memory_gb: 32, slots: 20, reserve_gb: 2 }, cores: 20, total: 46 * GB,
    projects: [
      { name: 'notes', path: '/home/x/notes', protected: true, building_outside: false, used: 11 * GB, slots: 12 },
      { name: 'paper boat', path: '/home/x/paper boat', protected: true, building_outside: false, used: 6 * GB, slots: 8 },
      { name: 'trial', path: '/home/x/trial', protected: false, building_outside: true, used: 0, slots: 0 },
    ],
  },
  project: {
    name: 'notes', locked: [], auto_jobs: 5,
    values: {
      size: 'lean', scout_model: '', jobs: 0, min_free_gb: 10, precheck: [{ name: 'format', run: 'cargo fmt --check' }, { name: 'clippy', run: 'cargo clippy' }],
      gate_a: [{ name: 'tests', run: 'cargo test' }], gate_b: [], devices: [], programs: [{ name: 'Blender', note: 'draws pictures', command: 'blender' }, { name: 'jq', note: '' }], ...project,
    },
  },
  seen: { machine: 'm1', project: 'p1' }, writable: true, why_not: null, ...over,
})

// What the notes say. Every entry has a mark, as the server makes one of the entry's text; here it only tells them apart.
export const noNotes = (over) => ({ spec: null, open: null, rules: null, wave: null, building: null, changes: [], wrong: [], writable: true, why_not: null, ...over })
const point = (id, area, text, over) => ({ id, area, text, fixed: false, built: false, question: text.endsWith('?'), answer: null, bin: 'free', wave: null, more: false, mark: 'm' + id, ...over })
const entry = (text, over) => ({ text, mark: 'm:' + text, options: [], answer: null, state: null, date: null, how: null, says: null, for_agents: null, core: null, was: null, bin: 'free', more: false, ...over })
// Points that were taken out since the last commit.
export const gonePoint = (id, area, text, at, over) => ({ id, area, text, fixed: false, built: false, mark: 'g' + id, at, ...over })
export const goneEntry = (kind, text, at) => ({ kind, text, mark: 'g:' + text, at })
export const notes = (over = {}) => noNotes({
  spec: {
    file: 'factory/SPEC.md', gone: [],
    points: [
      point('S1', 'Goal', 'The program writes one page for each file.', { fixed: true, built: true }),
      point('S2', 'Goal', 'A thousand pages take `two seconds`.', { fixed: true, bin: 'building', wave: '003-lists' }),
      point('S3', 'Pages', 'Pictures stand beside the text.'),
      point('S4', 'Pages', 'What happens when the folder has files?'),
      point('S5', 'Pages', 'May a page hold a script?', { fixed: true, answer: { date: '2027-03-04', text: 'never' } }),
    ],
  },
  open: {
    file: 'factory/OPEN.md', gone: [],
    groups: [
      { name: 'For the next wave', kind: 'next', points: [entry('Titles get lost.'), entry('Two files of one name.')] },
      { name: 'Later', kind: 'later', points: [entry('A search over all pages.')] },
      { name: 'Waiting for the owner', kind: 'waiting', points: [entry('Watch pictures, too?', { options: ['Yes', 'No'] }), entry('Which font?'), entry('Which color?', { answer: { date: '2027-03-01', text: 'green' } }), entry('Which paper?', { answer: { date: null, text: 'plain' } })] },
      { name: 'To try by hand', kind: 'try', points: [
        entry('Make a site of your notes.', { state: 'new', how: '`inkwell ~/notes`' }), entry('Change a file.', { state: 'works', date: '2027-03-02' }),
        entry('Read it on a phone.', { state: 'fails', date: '2027-03-03', says: 'the table is cut off' }),
      ] },
      { name: 'Proposed build rules', kind: 'rules', points: [entry('**Every error names its line.** Also a warning. *Why: nobody wants to search.*', { core: 'Every error names its line', bin: null })] },
      { name: 'Ideas', kind: 'other', points: [entry('A dark page.', { bin: null })] },
    ],
  },
  rules: {
    file: 'factory/BUILD-RULES.md',
    rules: [
      { n: 1, group: 'Code', core: 'Search before you write', text: '**Search before you write.** Look around. *Why: two versions drift apart.*', mark: 'mR1' },
      { n: 4, group: 'Tests', core: 'Never weaken a test', text: '**Never weaken a test.** *Why: the red one told you something.*', mark: 'mR2' },
    ],
  },
  wave: {
    name: '004-pages', file: 'factory/waves/004-pages.json', mark: 'mW', size: 'lean', goal: 'Pages that are nice to read.',
    lanes: [
      { id: 'OU', title: 'The folder', after: null, in: true, spec: ['S4'], text: 'Ask before a file is lost.' },
      { id: 'DA', title: 'Dark page', after: null, in: false, spec: ['S2'], text: 'A second set of colors.' },
      { id: 'CO', title: 'Colors for code', after: 'DA', in: false, spec: [], text: 'Color each language.' },
    ],
    agents: { small: null, lean: [6, 12], full: [16, 54] }, blocked_by: ['S4'], problems: [],
  },
  building: {
    wave: '003-lists', file: 'factory/waves/003-lists.json', goal: 'Lists that hold lists.', size: 'full', points: ['S2'],
    lanes: [
      { id: 'PA', title: 'The parser', after: null, in: true, spec: ['S2'], text: 'Read lists in lists.' },
      { id: 'HT', title: 'The pages', after: 'PA', in: true, spec: [], text: 'Write lists in lists.' },
      { id: 'CL', title: 'The command', after: null, in: false, spec: [], text: 'Count the lists.' },
    ],
  },
  ...over,
})

// What the server says of a wave without messages, whose lanes nobody gave a file.
export const noTalk = (over = {}) => ({ missing: true, unreadable: false, skipped: 0, more: false, lanes: [], foreign: null, cut: false, ...over })
