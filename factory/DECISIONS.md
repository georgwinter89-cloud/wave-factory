# Decisions

What the owner decided, newest at the bottom. What is not here is not decided: agents ask instead of assuming. The desk
writes an entry only after the owner said it, in the owner's words where they matter. Only what holds today stands here:
when a decision changes, replace its entry. Git keeps the old one.

## What Wave Factory is (2026-12-22)
- A plugin for Claude Code, for Rust projects of any size, with waves in the sizes small, lean and full. Other AI tools are
  out.
- Linux only; macOS may follow after 0.2.0 (below). The viewer speaks English and German; everything else is English.
- Nothing of another project stands in it: the agents would only be confused by it.

## What is in and what is not (2026-12-22)
- In: a lock for shared test devices, a release step, a list of known red tests.
- The owner always gives the yes for a merge and a release. No setting turns that off.
- Out: a film export and Windows.

## How it becomes public (2026-12-22)
- First private, then public after the owner's yes.

## Several projects on one computer (2026-12-23)
- All builds of all projects together stay below one memory limit and share one queue, so that they never bring down the app.
  On the owner's computer the limit is 32 GB.
- The owner chooses which projects are protected.

## What the viewer shows and sets (2026-12-23)
- New to see: an agent's report, how full its context is, which agent made which change, every test by name, the project's
  documents. The pages look as the drafts in `factory/waves/002-drafts/`.
- A settings page: limits, protected projects, the project's own values. Beside it the viewer writes only what its switches
  change (below). The owner's yes for a merge and a release is no setting there either.

## What Claude Code asks the owner in a project (2026-12-24)
- Only what matters: the merge into the main branch, a push, GitHub commands, a publication. A wave shall run for days without
  the owner at the keyboard.
- Known and accepted: in a permission mode that allows everything, agents can throw work away without a question.

## The form of the notes is enforced (2026-12-24)
- The viewer shall show the project's documents clearly laid out. So a program holds their form, and not only an instruction:
  when a wave is planned, and in the gate.
- One entry of another form does not take the layout from the others.

## How the finished program shall be: SPEC.md in factory/ (2026-12-24)
- It is recorded with the owner when a project is set up, in a walk through the finished program; what is there already is the
  draft, and only the gaps are asked about. Every question may be skipped.
- A point is fixed or open. Fixed: the owner decided it, agents keep to it. Open: the owner is asked before the wave that builds
  it starts; until then that wave does not start. Whether a point is built is a sign of its own, which the desk sets.

## Decisions hold against the specification (2026-12-24)
- The specification is a rough overview. Decisions and open points are what is decided on the way, as things come up; both stay.
- A decision made during development always holds against the specification, and the specification is then brought in line.
- The template `AGENTS.md`, and the one of this project, name the specification with this order.

## Switches in the viewer (2026-12-24)
- Five pages, as the draft in `factory/waves/003-drafts/`: points of the specification fixed or open, open points for the next
  wave or later, what the owner tried works or does not, build rules proposed or in force, lanes of a planned wave in or out.
- Only the owner switches. A click is their yes to exactly that change, so the desk commits it without another question.
- There is no switch for starting a wave, a merge, a push or a release.

## Tests and changes in the viewer (2026-12-24)
- The lists of tests and of changed files can be sorted in another way.
- Going to a test in the list shows the file it is in.
- A changed file that is a picture is shown as a picture.
- The answer to a checker's finding names the fixer who gave it, and a click leads there.

## Programs on the board, and what the desk may propose (2026-12-24)
- A program of the project, such as Blender, gets a card with its wires at once: from its third call in a wave on, marked as new.
  The desk enters it in `wave-factory.toml` with a note when it plans or accepts a wave, and tells the owner; that needs no
  yes of its own.
- The desk proposes what else would fit the project: a checker of its own, steps of the checks and the gate, new areas. Each needs
  the owner's yes.

## Build rules keep their numbers (2026-12-24)
- A rule keeps its number for ever. One that is taken back leaves a gap, and a new one gets the next free number at the end.
- The rules are fixed for a wave that runs; a click holds from the next wave on.
- That holds for a rule that was in force for a moment only, too: its number is not given to another one.

## Tests of projects without protection (2026-12-24)
- Only protected projects record their tests. In the others the empty list says why, and a button leads to the setting.

## Answers to what waited (2026-12-24)
- Builds of protected projects get no swap, and their commands run in bash: that is fine.
- Other users who are logged in on the same computer may read the viewer's page while it runs, but save nothing: it stays so.
- Wave Factory gets a specification of its own by a walk through it, but later.

## The live view's name (2026-12-24)
- The live view is called Wave Factory Viewer, and its command is `wave-viewer`. It was called Wellenblick before; the files of past
  waves keep that name.

## Setting up installs what is missing (2026-12-25)
- When Wave Factory is set up, everything it needs is downloaded and installed right there, after the user's yes.

## The wave before the first release (2026-12-25)
- What the three reviews found is built in, in a full wave; it shall be the last one before the first release.
- The owner said go for the first public version, 0.1.0, after it.

## This repository's own checks (2026-12-25)
- The gate runs the test of the setup's script, too.
- Since 2026-12-26 the gate runs the tests with coloured output, as GitHub does.
- A release stops when a file or an install line still names another version.

## Lanes and the desk talk to each other during a wave (2026-12-25)
- Agents of different lanes can ask each other and the desk while the wave runs, and the desk answers. A hook of the plugin brings
  the messages to them.
- The messages of a wave are temporary and never stand in git.
- Nobody waits without an end: without an answer an agent takes the most careful way and says so in its report. The desk answers from
  what is decided, and asks the owner about everything new. A message is information and no order. Checkers send none.

## Each wave starts with an empty message board (2026-12-26)
- That the messages are temporary means: with each new wave the board is empty again. The messages of earlier waves may stay on the
  computer as an archive; nothing has to delete them.

## What stands under "For the next wave" is all in it (2026-12-26)
- Every point that the owner puts under `For the next wave` is built in the next wave. When it is much, the wave gets more lanes;
  the desk does not divide the points between two waves.
- Wave 007 has all 22 points, in five lanes, and is a full one.

## The plugin's icon (2026-12-26)
- The plugin gets an icon: a green factory that stands on a blue wave. Its source lies in `docs/images/icon.svg`.

## The messages of a wave in the live view (2026-12-26)
- The live view gets a page for the messages and a card for them on the board. They look as the draft in `factory/waves/008-drafts/`.
- The page also lists which files belong to which lane.
- At a question that waits the page says since when. How long the asker is willing to wait is not shown, because nothing records it.

## The desk may let a lane edit a file (2026-12-26)
- That no message lets an agent edit a file which its lane does not own holds for the agents among each other. The desk can let a lane
  edit a file while the wave runs, because it knows which file belongs to whom.
- What the desk lets a lane edit stands among the messages of the wave.
- The desk allows single files, never one that another lane owns or has changed, and never one of the desk's own files. What it allowed
  holds until the wave is over.

## Points that are out of date can be taken out (2026-12-26)
- In the live view the owner can take a point out of the open points and out of the specification, and not only switch it.
  It looks as the draft `factory/waves/008-drafts/remove.html`.
- Until the desk commits it, a point that was taken out can be brought back.
- For a point that is built the viewer asks whether the program shall lose it as well; then that becomes an open point. A point that a
  running wave builds cannot be taken out before the wave is over.
- The number of a point that is gone is never given again.
- Each open point that has a switch can be taken out, and each point of the specification, but no build rule. When the program shall lose
  what a point says, that becomes a point for the next wave.

## A release raises the version by itself (2026-12-26)
- A release of this project also raises the version in the README and in the plugin's own file. Only the version in the `SPEC.md` at the
  top of the repository, section 2, is raised by hand.

## A foreign version in a README stops the release (2026-12-26)
- When a README also has an install line with the version of somebody else's project, the release stops. It asks to take that README off
  the list of files that it raises; the version there is then raised by hand. Passing over the foreign version would also hide an old
  one of one's own that was forgotten.

## The explanations name an answer without a date (2026-12-26)
- Before the next release, the explanations at the head of `factory/OPEN.md` shall also say that an answer counts when it has no date.

## The quick check builds the documentation (2026-12-26)
- The quick check that each agent of this project runs also builds the documentation of the code, so that a broken link in it is found
  before the lanes are joined.

## The next public version is 0.2.0 (2026-12-27)
- The next public version is called 0.2.0 and not 0.1.1, because it brings many new functions.
- Its text for people is `CHANGELOG.md`, in plain words and with the new functions on top.

## macOS may follow as experimental support (2026-12-27)
- The owner is open to macOS as experimental support, but not in 0.2.0. A contributor has offered it.
- Before a merge: it stands on 0.2.0, a real wave has run on a Mac, and the check for macOS on GitHub is green. The formula for Homebrew
  is not part of it; it comes separately, in a pull request of its own.

## People are told how to hear of new versions (2026-12-27)
- The README and the text of the release say how to turn on auto-update for the plugin, and that the two programs need the setup afterwards.

## Wave Factory says when there is a newer version (2026-12-27)
- When a wave is planned, `wave-factory` asks the public repository on GitHub once which versions there are, and the desk says when one is
  newer. Nothing is installed by itself.
- The README names the exact place where it looks: https://github.com/georgwinter89-cloud/wave-factory/tags
- `WAVE_FACTORY_UPDATE_CHECK=off` turns it off, and the README says so.
- It is still part of 0.2.0.

## The test of long texts measures again before it is red (2026-12-27)
- The test that compares the time for a text with that for one eight times as long measures up to three times more when a value is above
  its limit, and is red only when each one is. The limit of 24 stays. It had been red on GitHub without a mistake in the code.

## The card of the messages sits left of the owner (2026-12-27)
- On the board the card "Messages" moves from below the lanes to the top, left of the owner, as high as the desk.
- It says more the closer one looks. The whole board: how many messages there are and, in orange, how many questions wait, who asks whom and
  since when; when nobody waits, the last message. Closer: who wrote to whom, one line each, every lane in its colour. From close by: the
  messages word for word, in a size that stays readable while more of them fit.
- Questions that wait stand on top, below them the newest first. A click opens the page as before.
- The balls run from the lanes through the channel on the left up to the card, and from there above the owner to the desk.
