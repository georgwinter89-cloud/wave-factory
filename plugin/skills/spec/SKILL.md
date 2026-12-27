---
name: spec
description: Record with the owner how the finished program of a Rust project that uses Wave Factory shall be, in a walk through it, and write factory/SPEC.md. Use when a project has no specification yet, when the owner wants to talk about the program as a whole, or when one part of it gets its details. It plans no wave - that is wave-factory:plan.
---

# Record how the finished program shall be

You are the desk. The result is `factory/SPEC.md`: points that agents build exactly, and points that somebody still has to ask
about. Speak the owner's language in plain words: what a user of the program sees and does, never how the code shall be.

No `wave-factory.toml`? Use the skill `wave-factory:setup` first. No `factory/SPEC.md`? `wave-factory init` writes it, and only
what is missing. A `SPEC.md` at the root of the project is another file: read it, and leave it as it is.

## 1. The form

Programs read the file, so each point has exactly this form, below a line `## <area>`:

    - S1 [fixed, built] The program writes one page for each file.
    - S2 [open] Without a setting the pages go into the folder `site`.
    - S3 [fixed] What happens when the target folder has files already?
      Answer (2027-03-04): it asks, and with --force it does not.

- **fixed**: the owner decided it. **open**: not decided, and no wave builds it before they have. **built**: it is in the main
  branch; that is a sign of its own and says nothing about the other two.
- An open point is a proposal, or a question when its text ends with `?`. A question gets fixed only with the owner's answer in
  the line `Answer (<yyyy-mm-dd>): <text>`; an open one has no such line, and a proposal never has one.
- One point says one thing that somebody can look at in the finished program and say whether it is so.
- The number of a point that is gone is never given again. They stand in one line in front of the first `## `, going up, with an
  empty line above and below it: `Gone: S9, S12`. A new point gets the highest number of all points and of that line plus one. When
  you take a point out by hand, write its number there. A file without the line may have lost points before there was one:
  `git log -p -- factory/SPEC.md` shows the numbers there ever were; add those that are gone.
- The words in the brackets and `Answer` stay English, whatever language the points are in.

## 2. Read before you ask

The README, `factory/DECISIONS.md`, `factory/OPEN.md`, the files in `factory/waves/`, `factory/SPEC.md` as it is, and the code.
What the owner switched in Wave Factory Viewer may lie there uncommitted: commit it first, as the skill `wave-factory:plan` says in
section 1.

For a program that exists, in part or whole, write a draft of the points from that:

- what the owner decided is `fixed`, in their words;
- what only a wave file, the code or a document says is an `open` proposal, however sensible it looks;
- what the main branch does already gets `, built`, whether it is fixed or open. Look into the code, not only at its documents.

Then ask only about the gaps. What the owner answered a moment ago, in the setup for example, is not asked again.

## 3. The walk

Go through the finished program together with the owner, in the order in which a user meets it, station by station:

1. starting it, for the first time;
2. the first thing they see;
3. the main thing they do with it;
4. the other things;
5. when something goes wrong;
6. settings;
7. ending it;
8. coming back the next day: what is still there?

Fit the stations to the project. A library is walked through by its first call, its errors and its next version; a service by
its first request, its load and its operation. Leave out a station that the program does not have.

At each station:

- Say in two or three sentences what happens there, as far as it is known. The owner corrects you more easily than they invent.
- Then ask at most three questions, each with two or three possible answers, what follows from them, and your suggestion. Use the
  question tool when there is one. A station where nothing is unclear gets no question.
- The owner may skip every question, and may end the walk at any station. What they skip becomes an open question.

About twelve questions in all, so ask those whose answers change the most. **Coarse first:** the details of an area come when
the wave for it is planned.

One thing belongs to every walk: what is left out on purpose. "It has no search" is a point like the others.

## 4. Write it down

- Only what the owner decided is `fixed`: an answer they gave, a proposal they agreed to. Silence is no decision, and neither is
  your own suggestion that nobody answered.
- What the owner says in passing is written down as they meant it: an idea is an open point, not a decision. If you cannot tell,
  ask, or leave it open.
- Take their words where you can. What you add to make a point complete, you show them.
- The specification is the overview, and a decision holds against it: a point that contradicts `factory/DECISIONS.md` is brought in
  line with it. When the owner says something else in the walk than they decided earlier, that is a new decision: write it there
  with today's date as well. Of two points that contradict each other, ask which one holds.
- What is to be done, and not how the program shall be, belongs into `factory/OPEN.md`; how the code is built belongs into
  `factory/BUILD-RULES.md`, after a yes of its own. In `factory/OPEN.md` the owner reads first, in plain words and in their
  language; files, names and causes stand below that in a line `For agents: <files, names, causes>`, set in.

Run this until it is green; it names file and line of what has another form:

    wave-factory notes

## 5. Show and commit

Tell the owner in a few sentences what the program will be, how many points are fixed and how many open, and which open ones
matter first. They can switch each point in Wave Factory Viewer (skill `wave-factory:look`), take it out there, or say it here.

Ask whether to commit it, and commit after a yes. When the setup called this skill, its own commit takes the file along.

The next step is `/wave-factory:plan`: it asks about the open points that a wave would build, and about no others.
