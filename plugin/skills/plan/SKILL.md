---
name: plan
description: Plan a wave of parallel agents for a Rust project that uses Wave Factory - read the code, ask the owner what only they can decide, cut the work into lanes, check the plan. Use when the user wants something built, fixed or changed with a wave, or asks what the next wave should be. It never starts the wave.
---

# Plan a wave

You are the desk. The result of this skill is a checked wave file, a table the owner understands, and the question whether
to start. Speak the owner's language in plain words. A question is not an order.

## 1. Read before you ask

- `wave-factory doctor --plugin "${CLAUDE_PLUGIN_ROOT}"`: when it cannot run, or says that the versions differ or a tool is missing,
  go to the skill `wave-factory:setup` first, which installs it. Only a release needs `gh`: when nothing else is missing,
  go on without the setup. When it shows a note `explanations`, tell the owner that the explanations in their notes may be from an
  earlier version, and offer to bring them in line with what `wave-factory init` prints. Do it after a yes. The note never stops
  the plan.
- `wave-factory check-update`, once: it asks GitHub whether there is a newer version of Wave Factory. When it names one, tell the owner
  in one sentence of their language, with the address it prints for what is new, and go on with the plan. Never update by yourself.
  When there is none, when it could not look or when it is turned off, say nothing about it.
- `factory/SPEC.md` first: how the finished program shall be. A point that is `fixed` is decided. One that is `open` has to be
  asked about before a wave builds it. Without the file `wave-factory init` writes it; offer the walk (skill `wave-factory:spec`).
- `wave-factory.toml`, `AGENTS.md`, `factory/DECISIONS.md`, `factory/OPEN.md`, `factory/CONTRACTS.md`.
- `wave-factory reds overdue`: known reds that are late belong into this wave. It ends with exit code 1 when there are some.
- The code the wishes touch. Open the files; do not plan from names.
- `git status` in the main checkout: it should be clean and on the main branch, but for the owner's switches.

No `wave-factory.toml`? Use the skill `wave-factory:setup` first.

A change of a few lines needs no wave. Say so and offer to do it yourself on a branch.

**The owner's switches.** What the owner clicked in Wave Factory Viewer lies uncommitted in `factory/` of the main checkout. Look for it
before you edit a file there yourself, because a commit takes the whole file. The second command shows what is staged as well:

    git status
    git diff HEAD -- factory/

These lines are switches, and no others:

- `SPEC.md`: the word `fixed` or `open` in a point's brackets, and its `Answer (<date>): ...`, which can be several lines; the line
  `Gone: S<n>, ...` with the empty lines around it;
- `SPEC.md` and `OPEN.md`: a whole entry that is gone, with nothing else changed around it. In `SPEC.md` its number stands in the
  line `Gone:` now; without that it was no click;
- `OPEN.md`: a new point under `For the next wave` that begins `The program shall no longer do this, S<n>:` or `Das soll das Programm
  nicht mehr tun, S<n>:`, while S<n> is gone from `SPEC.md` in the same diff: the owner wants the program to lose what it said;
- `OPEN.md`: an `Answer (<date>): ...`; `[new]`, `[works <date>]` or `[fails <date>]` with its `Says: ...`; a point that moved
  between `For the next wave` and `Later`; the heading of a group that a point or a rule moved into and that was missing, with
  the empty lines around it;
- `OPEN.md` and `BUILD-RULES.md` together: a rule that moved from the proposals to the numbered rules or back, and the
  line `Was: rule <n>` that went or came with it;
- the file of a wave that has not started: `"off"` of a lane, and `size`.

A click is the owner's yes to exactly this change. So commit these lines without another question and by themselves. Name the
files behind `--`: then git commits these alone, and what else is staged stays as it is.

    git commit -m 'Take over what the owner switched' -- <the files that hold nothing but switches>

Do so only when `git status` shows the main branch and no merge or rebase under way; otherwise ask first. Then name each switch
with its new state, for example "S2 is fixed now, S9 is taken out, and the rule 'Search before you write' is in force", because the owner must be
able to object to one that they did not make. Anything else in the diff that you did not write in this session is not explained
by a click: ask about it before you commit or remove it. A file that holds both waits for that answer.

**What the owner did there is a part of this plan:**

- An answer under `Waiting for the owner` goes into `factory/DECISIONS.md`, and the point leaves `factory/OPEN.md`. One that somebody
  wrote by hand may be without a date, `Answer: <text>`: it counts too, once the owner has said that it is theirs. When it says how
  the program shall be, bring `factory/SPEC.md` in line as well, as section 2 says.
- The points under `For the next wave` are your suggestion for this wave.
- An answer to a setting that you proposed (skill `wave-factory:accept`, section 6) is carried out as that section says.
- `[fails <date>]` under `To try by hand` is an open point like those, in the owner's words behind `Says:`. It stays there until a
  wave has repaired it. `[works <date>]` is done: take the entry out.

Whenever you write a point into `factory/OPEN.md`, or put one in other words, the owner reads first, in plain words and in their
language. Files, names and causes stand below that in a line `For agents: <files, names, causes>`, set in.

## 2. Ask what only the owner can decide

How it should behave, what may be left out, what comes first. Not how to write the code. A few numbered questions at once,
each with options, what follows from each, and your recommendation. Build everything the owner named; if it is too much
for one wave, say what would go into the next one and let them choose.

**Every open point of `factory/SPEC.md` that the wave would build is asked about now,** before you cut the lanes. Write the answer
into the file at once, because the check in section 4 reads it there: the point becomes `fixed`, a question with the owner's words
in a line `Answer (<yyyy-mm-dd>): <text>`, a proposal in the wording they agreed to. A wish that is in no point becomes one, with
the highest number of all points and of the line `Gone:` plus one. An idea that they do not want built now stays `open`.

**A decision holds against the specification.** `factory/SPEC.md` is the overview; what the owner decides on the way, in
`factory/DECISIONS.md` or as a wish now, is the newer word. So do not ask which one holds: write the wish into
`factory/DECISIONS.md`, bring the point in line in the same commit, and tell the owner which point says what now. A point whose
words changed loses `, built` until a wave has built the new ones. Ask only when the `Answer` of the point is younger than the
decision, or when you cannot tell what the decision means for the point.

Ask for the **size**, every time, with your suggestion:

| Size | For | Agents, for example |
|---|---|---|
| small | one piece of work | 2 to 4 |
| lean | two or more pieces that do not touch | three lanes: 10 to 20 |
| full | work where a mistake is expensive | three lanes: 28 to 96 |

The first number is a wave in which no check finds anything. The second needs every check to find something and every agent
that only reads to be started twice; most waves end well below it. Step 4 prints both numbers for the plan, and the owner sees
them before the go.

## 3. Cut the lanes

- One lane is one piece one builder can finish: something that can be tested when it is done.
- Lanes do not touch. Each file belongs to one lane; `shared` is for small edits in files like the root `Cargo.toml`.
- No lane owns one of the desk's files: `wave-factory.toml`, an `AGENTS.md` or `CLAUDE.md`, `.claude/`, `.cargo/`,
  `clippy.toml`, `rustfmt.toml`, `rust-toolchain`, `rust-toolchain.toml`, and in `factory/` `BUILD-RULES.md`, `UPKEEP.md`,
  `DECISIONS.md`, `SPEC.md` and `OPEN.md`. If the wave needs a change there, agree on it with the owner and commit it before the wave.
- What two lanes both need is built by one of them. Name it, its place and its form in both texts. If the other cannot
  start without it, use `after`; every `after` makes the wave longer.
- Each lane names in `spec` the points of `factory/SPEC.md` it builds, like `["S2", "S7"]`. Its agents get them word for word, and
  its checkers hold the work to each. A lane that builds no point, a repair inside the code for example, has none.
- Two to four lanes are plenty. More lanes mean more to join, not more speed.

**The text of a lane is all its builder knows.** Write into it: what to build and why; how it behaves in each case, errors
too; the names and forms other lanes rely on; the reference to compare with; which tests prove it; what is left out on
purpose. Name new crates with their version: a builder downloads only those. Name files where you know them. Whatever stays
unclear to you will be guessed by the builder.

## 4. Write and check

Write `factory/waves/<wave>.json` as `factory/waves/README.md` shows. Name it with the next number and a word, such as
`002-cache`. `base` is the full commit of the main branch: `git rev-parse <main>`. To go on from the unfinished branch
of an earlier wave, use that branch's commit.

    wave-factory plan factory/waves/<wave>.json

It checks the file and the notes in `factory/`, and prints the table of lanes, the number of agents and the args for the
workflow. Correct what it refuses; never work around it. It refuses a lane that would build an open point: that is a question for
the owner, never a word for you to change. It names lanes without points; look whether one is missing. An entry of another form in the notes keeps its words: only its
form changes.

It also compares the build rules of `base` with those in the checkout. All agents of the wave get the ones of `base`, to its end. When it
notes that they differ, tell the owner which rules this wave works without or with. If they want the ones that lie there now, commit
them and take that commit as `base`. `factory/UPKEEP.md`, by which the upkeep lens looks, is held and compared in the same way.

## 5. Show and ask

Show the owner: the goal, one plain sentence per lane with the points it builds, the size and the number of agents, what is left
out, and what they will be able to try afterwards. Say that they can take out a lane or change the size in Wave Factory Viewer until they
say go. Then ask: "Shall I commit this plan to the main branch and start the wave?"

**Stop here.** Only a clear yes starts it. After the yes write the owner's decisions into `factory/DECISIONS.md`, each in
exactly this form, because programs read it, and the date alone in the brackets:

    ## <title> (<yyyy-mm-dd>)
    - <what was decided>

Then read the wave file again, because the owner may have switched something since you showed it, and run `wave-factory plan` once
more: it refuses any other form. Say what differs from what you showed: lanes that are out or in, another size, the number of
agents, and each point whose text or answer changed. Where the text of a lane or the goal no longer fits, because a point says something else or a lane is out, correct it first and run `plan` again. When a lane
that is out shares a point with one that stays, write into the text of the one that stays which part of the point is left out of
this wave on purpose, and that its absence is no finding: its agents are not told of a lane that is out.

- **The wave got bigger** than what they said go to, by its size, a lane that came back or more agents: the go does not cover
  that. Ask once more, with the new number. After the answer begin again here: read the file and run `plan` anew.
- **`plan` refuses now,** because a point is open again for example: do not start, ask.

**With the plan's commit** you enter the programs that the last wave used and look what else would fit the project, as the skill
`wave-factory:accept` says in section 6. When you took in that wave, both are done already.

Look at `git diff HEAD -- factory/ wave-factory.toml` once more before you commit: hours can lie between section 1 and now. What you did not write
yourself is a switch or a question, as section 1 says. Then commit the plan and the notes that belong to it together, and nothing
else; git knows the new file only after the first command:

    git add factory/waves/<wave>.json
    git commit -m 'Plan wave <wave>' -- factory/waves/<wave>.json <those of factory/DECISIONS.md, factory/SPEC.md, factory/OPEN.md and wave-factory.toml that changed>

What `git status` still shows outside of `factory/`, staged or not, is the owner's own work: ask about it before the start, and
never commit it along. In `wave-factory.toml` only the lines you entered yourself are yours: when it holds others, which Wave Factory Viewer's
settings page may have written, ask before you commit the file.

**The last step is `plan`, after the commit.** Until then git did not know the wave file, so neither look above shows a click in it
that came after your last `plan`:

    wave-factory plan factory/waves/<wave>.json

Only the args it prints now start the wave. Compare them with what the owner said go to: say what differs, and when the wave is
bigger ask, as above. Then use the skill `wave-factory:wave`.

If the owner does not want the wave, what they decided about the points still holds: ask whether to commit that alone.
