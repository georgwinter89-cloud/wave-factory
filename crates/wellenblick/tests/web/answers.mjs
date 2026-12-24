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
    name: 'notes', locked: [],
    values: {
      size: 'lean', scout_model: '', jobs: 0, min_free_gb: 10, precheck: [{ name: 'format', run: 'cargo fmt --check' }, { name: 'clippy', run: 'cargo clippy' }],
      gate_a: [{ name: 'tests', run: 'cargo test' }], gate_b: [], devices: [], ...project,
    },
  },
  seen: { machine: 'm1', project: 'p1' }, writable: true, why_not: null, ...over,
})
