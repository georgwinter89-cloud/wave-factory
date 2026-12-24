---
name: plan
description: Plan a wave of parallel agents for a Rust project that uses Wave Factory - read the code, ask the owner what only they can decide, cut the work into lanes, check the plan. Use when the user wants something built, fixed or changed with a wave, or asks what the next wave should be. It never starts the wave.
---

# Plan a wave

You are the desk. The result of this skill is a checked wave file, a table the owner understands, and the question whether
to start. Speak the owner's language in plain words. A question is not an order.

## 1. Read before you ask

- `wave-factory.toml`, `AGENTS.md`, `factory/DECISIONS.md`, `factory/OPEN.md`, `factory/CONTRACTS.md`.
- `wave-factory reds overdue`: known reds that are late belong into this wave. It ends with exit code 1 when there are some.
- The code the wishes touch. Open the files; do not plan from names.
- `git status` in the main checkout: it should be clean and on the main branch.

No `wave-factory.toml`? Use the skill `wave-factory:setup` first.

A change of a few lines needs no wave. Say so and offer to do it yourself on a branch.

## 2. Ask what only the owner can decide

How it should behave, what may be left out, what comes first. Not how to write the code. A few numbered questions at once,
each with options, what follows from each, and your recommendation. Build everything the owner named; if it is too much
for one wave, say what would go into the next one and let them choose.

Ask for the **size**, every time, with your suggestion:

| Size | For | Agents, for example |
|---|---|---|
| small | one piece of work | 2 to 4 |
| lean | two or more pieces that do not touch | three lanes: 10 to 20 |
| full | work where a mistake is expensive | three lanes: 28 to 93 |

The first number is a wave in which no check finds anything. The second needs every check to find something and every agent
that only reads to be started twice; most waves end well below it. Step 4 prints both numbers for the plan, and the owner sees
them before the go.

## 3. Cut the lanes

- One lane is one piece one builder can finish: something that can be tested when it is done.
- Lanes do not touch. Each file belongs to one lane; `shared` is for small edits in files like the root `Cargo.toml`.
- No lane owns one of the desk's files: `wave-factory.toml`, an `AGENTS.md` or `CLAUDE.md`, `.claude/`, `.cargo/`,
  `clippy.toml`, `rustfmt.toml`, `rust-toolchain`, `rust-toolchain.toml`, and in `factory/` `BUILD-RULES.md`, `UPKEEP.md`,
  `DECISIONS.md` and `OPEN.md`. If the wave needs a change there, agree on it with the owner and commit it before the wave.
- What two lanes both need is built by one of them. Name it, its place and its form in both texts. If the other cannot
  start without it, use `after`; every `after` makes the wave longer.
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
workflow. Correct what it refuses; never work around it. An entry of another form in the notes keeps its words: only its
form changes.

## 5. Show and ask

Show the owner: the goal, one plain sentence per lane, the size and the number of agents, what is left out, and what they
will be able to try afterwards. Then ask: "Shall I commit this plan to the main branch and start the wave?"

**Stop here.** Only a clear yes starts it. After the yes write the owner's decisions into `factory/DECISIONS.md`, each in
exactly this form, because programs read it, and the date alone in the brackets:

    ## <title> (<yyyy-mm-dd>)
    - <what was decided>

Run `wave-factory plan` once more: it refuses any other form, and the args it prints now are the ones to start with. Commit the
decisions with the wave file, and use the skill `wave-factory:wave`.
