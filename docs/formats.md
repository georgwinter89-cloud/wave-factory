# The forms of what agents and people write

You need this page only to write such a file by hand, or to write a program that reads one. To use Wave Factory,
[the guide](guide.md) is enough.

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

The answer of an agent `fix <ID>`, `fix <ID> last` or `fix IN post`: every field of a builder's report, and one more. `summary`, `test_count`,
`warnings`, `reds` and `head` tell the state of the branch; the lists hold only what is new.

| Field | What it holds |
|---|---|
| `verdicts` | one for every finding: its number `n`, the `verdict` (`fixed`, `rejected` or `later`) and the `reason` |

`fix <ID>` answers what the checkers of the lane found. `fix <ID> last` answers what the second looks found in its repairs; the
numbers begin at 1 again. Only a lane of a full wave has one, and only when a second look found something.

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

There is one for each test program, benchmark and bundle of doc tests that cargo starts through the queue, so only from a
session of a **protected** project (`wave-factory machine protect`), and only when the wave is known: from `WAVE_FACTORY_WAVE`,
which the gate and the workflow set, from the lane's worktree, or from its branch. There is none for `--list`, for
cargo-nextest, for a doc test that rustdoc makes a program of its own from, for a test program that a test starts, and while the
queue cannot be used.

The project is the one whose checkout or worktree the program runs in, also when the session was started for another one and
this one is not protected. A submodule belongs to the project around it; a copy made with `git clone` is a project of its own.
Only where the folder belongs to no project with a `wave-factory.toml`, the project of the session counts
(`WAVE_FACTORY_PROJECT`). Where git cannot read the checkout, no record is kept, and that is said once. In a gate it is always
the gate's.

| Field | What it holds |
|---|---|
| `format` | `wave-factory/tests/1` |
| `wave` | the wave |
| `agent` | `gate a` or `gate b` in a gate (`WAVE_FACTORY_GATE_PART`), else the agent's label from `WAVE_FACTORY_AGENT`, `""` for a person |
| `command` | when the command of Claude Code that the program belongs to was started, in unix milliseconds (`WAVE_FACTORY_COMMAND`); `null` when nobody knows it, as for a command that is typed by hand. New: a record from before lacks it, which means the same as `null` |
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
| `total` | how many tests the program announced in its line `running N tests`; `null` when it had no such line. New: a record from before lacks it, which means the same as `null` |
| `names` | whether `tests` names every test that the three sums count |
| `tests` | each test with its `name`, its `outcome` (`ok`, `failed` or `ignored`) and the `message`: the first lines of a failure, at most 2000 bytes, else `""`. A secret in it is hidden, also a private key whose first line is missing |
| `running` | the names of the tests that had begun and have no outcome, at most 100; `[]` when the program got through or nobody can say it. New: a record from before lacks it, which means the same as `[]` |

- `running` names a test only when the output holds it. libtest, the test harness that comes with Rust, names a test before it
  runs only with one thread
  (`--test-threads=1`, `RUST_TEST_THREADS=1`, or a computer with one core), and then it is one test. With several threads it says
  nothing until a test has ended, with `-q` it names none, and of doc tests the number of threads is not known: `[]`. So it is
  when a test's own output could be taken for an outcome or for another test: a name stands here only when nothing in the output
  since that name can mean that the test is over.
- `total` counts the ignored tests too, and benchmarks, which are in none of the three sums. So a `total` above the sums says
  that the program did not get through only when it ran no benchmark. A program that got through ends with 0 or 101.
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
  "command": 1798012345120,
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
  "total": 3,
  "names": true,
  "tests": [
    { "name": "reference::full", "outcome": "ok", "message": "" },
    {
      "name": "reference::collapsed",
      "outcome": "failed",
      "message": "thread 'reference::collapsed' (4711) panicked at tests/links.rs:12:5:\nassertion `left == right` failed"
    },
    { "name": "reference::every_example", "outcome": "ignored", "message": "" }
  ],
  "running": []
}
```

### The messages of a wave

`results/<wave>/talk.jsonl` in the project's state folder: what the lanes and the desk said to each other while the wave ran
(`wave-factory talk`). One JSON object on each line, in their order. A line is never changed; one that cannot be read is
passed over.

| Field | What it holds |
|---|---|
| `n` | the message's number, from 1 on; none is there twice |
| `at` | when it was sent, in unix milliseconds |
| `kind` | `ask` for a question, `answer`, `tell` for information that wants no answer, or `allow` when the desk lets a lane edit files |
| `from` | the agent's label, such as `build PA`, or `desk`; an `allow` is always from `desk` |
| `to` | a lane's id, `IN` for the integrator, `desk`, or `all`, which only a `tell` has; an `allow` always goes to one lane |
| `re` | the number of the question that an `answer` or an `allow` belongs to, else `null`. An `answer` always has one; with either the question is no longer open |
| `text` | at most 2000 characters; that of an `allow` is the desk's reason, and it alone can be empty |
| `files` | only at an `allow`: the files that the lane may edit from then on until the wave is over. At least one, each a path from the root of the repository with slashes, without a backtick or a control character. The whole list, each path in backticks and `, ` between them, has at most 1500 characters |

```json
{"n":1,"at":1798012345678,"kind":"ask","from":"build PA","to":"RE","re":null,"text":"What is the state of an undefined label called?"}
{"n":2,"at":1798012399012,"kind":"answer","from":"build RE","to":"PA","re":1,"text":"State::Undefined"}
{"n":3,"at":1798012461907,"kind":"allow","from":"desk","to":"PA","re":null,"text":"No other lane has touched it.","files":["tests/common/mod.rs"]}
```

A question can have several answers. The folder `talk/` beside the file is the program's own: who has got which message.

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
of the gate is red when the wave changed the file it stands in. In `doctor` it is a hint. The viewer shows such an entry as
plain text beside the others.

| File | An entry |
|---|---|
| `DECISIONS.md` | `## <title> (<yyyy-mm-dd>)`, and below it what was decided, in bullets |
| `SPEC.md` | `## <area>`, and below it one bullet for each point: `- S7 [fixed] ...` |
| `OPEN.md` | `## <group>`, and below it one bullet for each point; five groups have a meaning |
| `CONTRACTS.md` | a row of the table: interface, where, owner, used by, the test that holds it |
| `KNOWN-REDS.md` | a row of the table: test, message, class, owner, first, last, due, state |
| `BUILD-RULES.md` | a numbered rule that begins with its core in bold: `7. **Split files by concern** before ...` |
| `UPKEEP.md` | the same |

- A bullet begins with `- ` at the start of the line; its further lines are set in.
- The numbers of rules go up, through all groups, and none is there twice. A gap is right: a rule keeps its number for ever, and one
  that is taken back leaves its number free. The number in the file counts: some Markdown viewers count a list with a gap on by
  themselves. A group is a line in bold, such as `**Tests**`.
- In a table a `|` inside a cell is written `\|`. What each cell of a known red holds stands below its table.
- Comments (`<!-- -->`) and blocks of code are not looked at. One that is set in belongs to the entry above it and moves with it.
  In the files with points and rules one that is never closed is an entry of another form, named with the line it begins in: it hides
  everything below it, and nothing can be switched in such a file.

```markdown
## Storage (2027-03-04)
- One file per user, no database: "I want to be able to open it with an editor."
- Left out on purpose: search. It comes when somebody misses it.
```

A wave is JSON: `factory/waves/<wave>.json`. Its fields stand in `factory/waves/README.md`, and `wave-factory plan` checks it.

### The specification, `SPEC.md`

It is the overview: how the finished program shall be, as its user meets it. What the owner decided in `DECISIONS.md` holds against
a point, and the desk brings the point in line. A project's own `SPEC.md` at its root is another file, and
nothing here looks at it.

```markdown
## The pages
- S1 [fixed, built] The program writes one page for each file.
- S2 [open] Without a setting the pages go into the folder `site`.
- S3 [fixed] What happens when the target folder has files already?
  Answer (2027-03-04): it asks, and with --force it does not.
```

- The brackets hold `fixed` or `open`, and `, built` may stand behind either. **fixed**: the owner decided it, and agents build
  exactly that. **open**: it is not decided, and `wave-factory plan` starts no wave that would build it. **built**: a merged wave
  built it; the desk sets this by hand.
- A number is there once, without a zero in front. Their order does not matter. The number of a point that is gone is never given
  again: a new point gets the highest number of all points and of the line `Gone:` plus one.
- **`Gone: S9, S12`** holds the numbers of the points that are gone. It stands in front of the first `## `, one line with an empty
  line above and below it, the numbers going up. The viewer writes it when it takes a point out; whoever takes one out by hand
  writes its number there too. A file without the line is right. `wave-factory notes` refuses a second such line, one of another
  form or below a heading, and a point whose number stands in it.
- A point whose text ends with `?` is a question, and an open point that is none is a proposal. A question is fixed when it has a
  line `Answer (<yyyy-mm-dd>): <text>`, and only then: an open question with an answer, a fixed one without, and an answer below
  a proposal are entries of another form. The lines behind the answer belong to it.
- A point begins at the start of its line. One that is set in, below another point or a heading, is an entry of another form: it
  would not be read, and nobody would notice.
- An area may stand there without a point.

### What is open, `OPEN.md`

A project names its groups as it likes. These five have a meaning, by exactly these names. Where a group stands there twice, a
point that is moved goes into the first.

| Group | A point in it |
|---|---|
| `For the next wave`, `Later` | any bullet |
| `Waiting for the owner` | any bullet; it may have the lines `Options` and `Answer` below |
| `To try by hand` | `- [new] <what to try and what to see>`, `- [works <yyyy-mm-dd>] ...` or `- [fails <yyyy-mm-dd>] ...` |
| `Proposed build rules` | `- **<core>.** <more>. *Why: ...*`; it may have a line `Was: rule <n>` |

```markdown
## Waiting for the owner
- Links inside comments are checked as well, since 2027-03-04: keep it so?
  For agents: `src/scan.rs`, `links_in` takes a comment for text
  Options: keep it | leave them out | a setting
  Answer (2027-03-05): leave them out

## To try by hand
- [fails 2027-03-05] A page with a broken link names the line.
  How: `linkcheck docs/`
  Says: it names the line after it

## Proposed build rules
- **Every error names the file and the line.** Also those of a library. *Why: else the user has to search.*
  Was: rule 7
```

- **`For agents: <files, names, causes>`** may stand below every point, in a project's own groups too, but not below a proposed build
  rule: the whole rule is for agents, and there such a line is a part of its text. The viewer folds it away, so that the owner reads
  the rest alone. The word stays English whatever the owner speaks, like the others here, and something must stand behind it. It may
  hold a list or a block of code, set in. A point moves with it.
- `Answer: <text>` without a date, as somebody types it by hand, counts in `Waiting for the owner` as well. Its date is not known,
  the viewer says so, and no program makes one up. In `SPEC.md` the date stays required.
- `Options:` needs at least two options with `|` between them. In `Waiting for the owner` a line that only looks like
  `Options` or `Answer`, `Answer (soon): ...`, `Answer yes` or an `Answer:` with nothing behind it for example, is a part of the
  point's text and no error: the group is older than these lines, and the owner has to see such words. So one that looks like
  `Answer` never belongs to the value above it, whichever that is.
- An entry has each of these lines at most once, set in, in any order. What is set in below such a line belongs to it.
- Nobody follows a proposed rule before the owner's yes. Then it moves to the end of `BUILD-RULES.md`, with
  the highest number of all rules and all lines `Was:` plus one.
- `Was: rule 7` stands below a proposal that was a rule before. With the owner's yes it gets that number and its place again: behind
  the rule with the next lower number, in that rule's group. When it was the first rule of its group, the line names the group,
  `Was: rule 10, first of Tests`, and it comes back as the first one below that group's line. While such a rule waits, the ones that
  stood behind it in its group come back below that line as well, though theirs name no group. When another rule has the number by
  now, it gets a new one like any other proposal. Any other text behind `Was:` is an entry of another form, a comment or a block of
  code behind the group's name too.

### What a click changes

The owner can switch these points in the viewer, with the library's module `notes`. A change writes only into its entry, and
every other byte stays, line ends included.

- The words behind `For agents:` are never changed, wherever they stand in the entry.
- An answer or the owner's words become one paragraph of at most 2000 characters, wrapped so that no line can be taken for a
  heading, a bullet, a comment, a block of code or another value. Control characters are refused.
- An answer in `OPEN.md` gets the date of the click. A click that leaves its words as they are writes nothing.
- A question gets fixed with an answer. When it is opened again, the answer goes. No words at a point that was tried take out
  those that were there.
- A point goes behind the last one of its new group. A group that is missing is made, `For the next wave` before `Later` and the
  others at the end, and stays when its last point goes.
- A point that has options or an answer, one to try by hand and a proposed rule are not moved to another wave's group.
- **Taking a point out** is possible for every point of `SPEC.md`, and for those of `OPEN.md` in `For the next wave`, `Later`,
  `Waiting for the owner` and `To try by hand`. It goes with all its lines, and its group or area stays. It is refused when a line
  of its own inside of it is a comment, or stands at the margin and belongs to nobody. A comment inside a line of text goes along.
  In `SPEC.md` its number goes into the line `Gone:`.
- Until the desk commits it, it can be brought back, with the bytes and at the place that the last commit has. So a point that no
  commit has yet is not taken out here, nor one whose text is there twice. The viewer asks first at one that was
  changed or moved since the commit, because that would be lost.
- A point of `SPEC.md` that is `built` leaves an open point under `For the next wave` if the owner wants the program to lose it as
  well. It begins `The program shall no longer do this, S6:`, or `Das soll das Programm nicht mehr tun, S6:` where `[project]
  language` is `de`, has the whole point below, its answer too, and ends with `For agents: it was point S6 of factory/SPEC.md`.
  When S6 is brought back, that point goes again, unless somebody has changed or committed it. It is known by the words that S6
  has in the last commit: while S6 has others, its answer included, only the point alone can go. A point with a line
  `For agents:` of its own is refused here: there would be two.
- A point that a wave builds which has begun and is not merged is not taken out.
- A rule that is taken back becomes the last proposal, with a line `Was:`. The other rules keep their numbers. It is refused when one
  of its further lines is set in by too little to be moved, or when the numbers in the file do not go up.
- A comment below an answer or the owner's words stays. When one stands between their lines, they are not replaced, and the message
  names the line. In the same way a rule is not taken up when a comment would go along with its line `Was:`, nor when
  `BUILD-RULES.md` has no group with the name in that line, or in the line of the waiting rule before it that names the group for
  both: it may hold words that somebody wrote behind the name.
- The way back gives the same file, with these exceptions:
  - the place of a point in its group;
  - the place of a line `Answer` or `Says` that was taken out, which comes back as the last one of its entry;
  - an answer that was not written by the program, which comes back wrapped in the program's way;
  - an answer that had no date, which comes back with that of the click;
  - the empty lines around a point or a rule, where the rest of the file does not show how it separates them;
  - the line end behind an entry in a file with two kinds of them: it is that of the line above;
  - a proposed rule that never held before: taken up and taken back it has a line `Was:`, or its number would be given away;
  - a comment or other words between two rules: a rule that comes back stands right behind the one before it, above them;
  - a rule that stood above all groups, when no other one is left there: it comes back in the group of the rule behind it;
  - the place of a point that was taken out, when somebody wrote or moved something between its neighbours meanwhile: it comes back
    behind the one that stood above it, else before the one below it;
  - a group of `OPEN.md` that somebody took out meanwhile, which is made anew; a missing area of `SPEC.md` is refused;
  - the empty lines around the line `Gone:`, when somebody changed the words above the first area meanwhile;
  - the group `For the next wave`, when it was made for the open point of a built one: it stays.
- The words `fixed`, `open`, `new`, `works`, `Answer` and the others stay English in the files, whatever language the owner
  speaks.
