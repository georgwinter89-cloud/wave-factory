# The forms of what agents and people write

What a program reads is JSON. What people read is Markdown with a fixed shape, so that it can be searched, shown and checked
as well. This document describes every one of these forms; `docs/config.md` describes the settings.

## JSON

**For whoever reads it:** pass over a field you do not know, and do not take a missing one for an error when you can go on
without it. That way a newer Wave Factory can add a field and an older reader still works. Whoever writes gives every field
that stands here; what is not known is `null`, `""` or an empty list, as the field says.

### The map of a scout

The answer of an agent `scout <ID>`.

| Field | What it holds |
|---|---|
| `map` | the files and functions to build on and to change, tests, files to stay out of, points the item leaves open |

```json
{ "map": "Build on `src/links.rs:40` (inline links). Tests: `tests/links.rs`. Open: what a label of spaces means." }
```

### The report of a builder

The answer of an agent `build <ID>`, the integrator's (`build IN`) included. It is the hand-off: the next agent knows nothing
else.

| Field | What it holds |
|---|---|
| `summary` | what was done, and what was left out |
| `files` | the files it changed |
| `tests` | every test it ran: the command `run` and its `result` |
| `test_count` | the number of tests before and after, or `unchanged` and how it was checked |
| `warnings` | warnings of the compiler and clippy at its head |
| `reds` | every red that still stands: `test`, `message`, `cause` |
| `for_owner` | questions only the owner can answer |
| `for_lanes` | change requests: the `lane` that owns the `file`, and what is needed there, `need` |
| `shared_files` | the files it edited that other lanes edit as well |
| `later` | work it saw that is bigger than its item |
| `head` | the full commit its branch ends on |
| `done` | whether the item is built and committed and its tests ran |

```json
{
  "summary": "Reference links are read in all three forms. Labels of spaces only are no labels, as the standard says.",
  "files": ["crates/linkcheck-parser/src/links.rs", "crates/linkcheck-parser/tests/links.rs"],
  "tests": [{ "run": "cargo test -p linkcheck-parser", "result": "41 passed" }],
  "test_count": "33 before, 41 after",
  "warnings": 0,
  "reds": [{ "test": "fetch::times_out", "message": "took 3.1 s, at most 2 s", "cause": "load: green three times alone" }],
  "for_owner": [],
  "for_lanes": [{ "lane": "RE", "file": "crates/linkcheck/src/report.rs", "need": "a word for the state undefined" }],
  "shared_files": ["Cargo.toml"],
  "later": ["links in tables are not read at all"],
  "head": "8c2f1e0a7b3d495566e1f0a97c3d2b4415ab60de",
  "done": true
}
```

### The report of a fixer

The answer of an agent `fix <ID>` or `fix IN post`: every field of a builder's report, and one more. `summary`, `test_count`,
`warnings`, `reds` and `head` tell the state of the branch; the lists hold only what is new.

| Field | What it holds |
|---|---|
| `verdicts` | one for every finding: its number `n`, the `verdict` (`fixed`, `rejected` or `later`) and the `reason` |

```json
{
  "summary": "The index past the end is fixed.",
  "files": ["crates/linkcheck-parser/src/links.rs"],
  "tests": [{ "run": "cargo test -p linkcheck-parser", "result": "42 passed" }],
  "test_count": "33 before, 42 after",
  "warnings": 0,
  "reds": [],
  "for_owner": [],
  "for_lanes": [],
  "shared_files": [],
  "later": [],
  "head": "d41e90b27c5a4f3391be0a6c2f7d8e5510cb73fa",
  "done": true,
  "verdicts": [
    { "n": 1, "verdict": "fixed", "reason": "a link cut off after its bracket ends the text now" },
    { "n": 2, "verdict": "rejected", "reason": "the standard wants the first definition, not the last" }
  ]
}
```

### The findings of a checker

The answer of an agent `check <ID> <lens>` or `second <ID> <lens>`. An empty list is a fine answer.

| Field | What it holds |
|---|---|
| `findings` | each with its `severity` (`high`, `medium` or `low`), the `file` with the line, the `problem` and the `fix` |

```json
{
  "findings": [
    {
      "severity": "high",
      "file": "crates/linkcheck-parser/src/links.rs:88",
      "problem": "`[a][` at the end of a file reads one byte past it and panics",
      "fix": "look with `get` and take a missing byte for the end of the link"
    }
  ]
}
```

### The gate's record

`results/<wave>/gate-<a|b>[-N]/run.json` in the project's state folder, with the whole output beside it in `run.log`. It is
written when the run starts and again after every step. The merge and the release go by it.

| Field | What it holds |
|---|---|
| `part` | `a` or `b` |
| `commit` | the full commit the run began with |
| `branch` | its branch, `null` when none is checked out |
| `dirty` | whether the worktree was no longer the commit at the end, which is red |
| `wave` | the wave |
| `start` | when it began, in unix milliseconds |
| `end` | when it ended; `null` while it runs, and for ever when it was killed |
| `exit` | 0 green, 1 red, 128 and the signal's number when it was stopped; `null` as `end` is |
| `steps` | each step that has ended: its `name`, the command `run`, `exit`, `seconds` and `warnings` |

```json
{
  "part": "a",
  "commit": "8c2f1e0a7b3d495566e1f0a97c3d2b4415ab60de",
  "branch": "int/001-parser",
  "dirty": false,
  "wave": "001-parser",
  "start": 1798012345678,
  "end": 1798012399012,
  "exit": 0,
  "steps": [
    { "name": "known reds", "run": "wave-factory reds check", "exit": 0, "seconds": 0.0, "warnings": 0 },
    { "name": "notes", "run": "wave-factory notes", "exit": 0, "seconds": 0.0, "warnings": 0 },
    { "name": "tests", "run": "cargo test --workspace --locked", "exit": 0, "seconds": 51.3, "warnings": 0 }
  ]
}
```

### The test record

`results/<wave>/tests/<start>-<pid>.json` in the project's state folder: one test program, written when it has ended. The
newest 500 of a wave stay.

There is one for each test program, benchmark and bundle of doc tests that cargo starts through the queue, so only in a
**protected** project (`wave-factory machine protect`), and only when the wave is known: from `WAVE_FACTORY_WAVE`, which the
gate and the workflow set, from the lane's worktree, or from its branch. There is none for `--list`, for cargo-nextest, for a doc
test that rustdoc makes a program of its own from, for a test program that a test starts, and while the queue cannot be used.

| Field | What it holds |
|---|---|
| `format` | `wave-factory/tests/1` |
| `wave` | the wave |
| `agent` | `gate a` or `gate b` in a gate (`WAVE_FACTORY_GATE_PART`), else the agent's label from `WAVE_FACTORY_AGENT`, `""` for a person |
| `commit` | the full commit the worktree stood at when the program started, `""` when git did not say it |
| `dirty` | whether there were uncommitted changes; true as well when git did not say it |
| `crate` | the package, `""` when cargo did not start the program |
| `target` | the test program's name without cargo's hash, `documentation` for doc tests. A library and a program of the same name cannot be told apart by it |
| `args` | the program's arguments |
| `start` | when it started, in unix milliseconds |
| `end` | when it ended |
| `exit` | its exit code, or 128 and the signal's number |
| `passed` | how many tests passed; `null` when the program did not say it |
| `failed` | how many failed; `null` as above |
| `ignored` | how many were ignored; `null` as above |
| `names` | whether `tests` names every test that the three sums count |
| `tests` | each test with its `name`, its `outcome` (`ok`, `failed` or `ignored`) and the `message`: the first lines of a failure, at most 2000 bytes, else `""` |

- `names` is false when libtest prints dots (`-q`, `--format terse`), when a test printed a line that cannot be told from a
  result, and with more than 20000 tests. Then `tests` holds only the failures that have a name.
- A harness of its own (`harness = false`) has no sums and no names; its exit code tells. So it is when the output went to a
  terminal, which is left alone.
- When the program was killed or a test ended it, `tests` and the sums hold what was seen until then; with `-q` the sums are
  `null`.
- Benchmarks are neither in `tests` nor in the sums. There is no time for a single test: stable cargo does not tell it.
- What looks like a secret is replaced by `•••`, in names, messages and arguments.

```json
{
  "format": "wave-factory/tests/1",
  "wave": "001-parser",
  "agent": "build PA",
  "commit": "8c2f1e0a7b3d495566e1f0a97c3d2b4415ab60de",
  "dirty": true,
  "crate": "linkcheck-parser",
  "target": "links",
  "args": ["reference"],
  "start": 1798012345678,
  "end": 1798012346012,
  "exit": 101,
  "passed": 1,
  "failed": 1,
  "ignored": 1,
  "names": true,
  "tests": [
    { "name": "reference::full", "outcome": "ok", "message": "" },
    {
      "name": "reference::collapsed",
      "outcome": "failed",
      "message": "thread 'reference::collapsed' (4711) panicked at tests/links.rs:12:5:\nassertion `left == right` failed"
    },
    { "name": "reference::every_example", "outcome": "ignored", "message": "" }
  ]
}
```

## The agent in a commit

Every commit of a wave's agent ends with the line `Wave-Agent: <label>`, a git trailer. It stands in the last paragraph, with
an empty line before it, and with nothing but other such lines beside it:

```text
Read collapsed reference links

A label of spaces only is no label, as the standard says.

Wave-Agent: build PA
```

`git log --format='%h %(trailers:key=Wave-Agent,valueonly)'` lists who made what.

## Markdown in `factory/`

Each file begins with a few lines that say what belongs into it and how an entry looks. `wave-factory notes` names every entry
that looks different, with file and line, and is red then. `wave-factory plan` starts no wave beside such an entry, and part A
of the gate is red when the wave changed the file it stands in. In `doctor` it is a hint. Wellenblick shows such an entry as
plain text beside the others.

| File | An entry |
|---|---|
| `DECISIONS.md` | `## <title> (<yyyy-mm-dd>)`, and below it what was decided, in bullets |
| `OPEN.md` | `## <group>`, and below it one bullet for each point |
| `CONTRACTS.md` | a row of the table: interface, where, owner, used by, the test that holds it |
| `KNOWN-REDS.md` | a row of the table: test, message, class, owner, first, last, due, state |
| `BUILD-RULES.md` | a numbered rule that begins with its core in bold: `7. **Split files by concern** before ...` |
| `UPKEEP.md` | the same |

- A bullet begins with `- ` at the start of the line; its further lines are set in.
- The numbers of rules go up one by one, through all groups. A group is a line in bold, such as `**Tests**`.
- In a table a `|` inside a cell is written `\|`. What each cell of a known red holds stands below its table.
- Comments (`<!-- -->`) and blocks of code are not looked at.

```markdown
## Storage (2027-03-04)
- One file per user, no database: "I want to be able to open it with an editor."
- Left out on purpose: search. It comes when somebody misses it.
```

A wave is JSON: `factory/waves/<wave>.json`. Its fields stand in `factory/waves/README.md`, and `wave-factory plan` checks it.
