# Build rules

Builders, fixers and the integrator follow them; checkers hold the work to them. The desk may propose a rule, but adds one
only after the owner's yes. A rule for one area alone belongs into that area's documentation.

An entry begins with its core in bold and ends with the reason: `17. **<core>.** <more>. *Why: ...*` A rule keeps its number for
ever. One that is taken back leaves a gap, and a new one gets the highest number that there ever was plus one. The number in this
file counts: some Markdown viewers count a list with a gap on by themselves.

**Code**

1. **Search before you write.** Before a new helper, type or module, look through the workspace for one that already does
   it, also under another name. *Why: two versions of one thing drift apart, and a bug is fixed in only one of them.*
2. **Share, do not copy.** Parts that do the same use one piece of code. A copy is right only where they truly differ, and
   then the difference is written beside it. *Why: a copy hides which differences are meant.*
3. **One state, one place.** Never keep the same fact in two fields, lists or files. *Why: sooner or later one of them is
   not updated.*
4. **No silent fallback.** Handle an error, pass it on or say it; never drop it with `.ok()`, `let _ =`, `unwrap_or` or a
   catch-all `match` arm. *Why: a hidden error shows up later, somewhere else, as a riddle.*
5. **Input from outside is bounded and never panics.** Check lengths, counts, numbers and paths before you use them.
   *Why: whoever sends the input decides otherwise when the program stops or runs out of memory.*
6. **Every `unsafe` block is as small as it can be and has a `// SAFETY:` comment** that says what must hold and why it
   holds here. *Why: the compiler no longer checks it, so the next reader must be able to.*
7. **Split files by concern** before they pass about 400 lines, in the change that makes them grow. *Why: people and
   agents read whole files, and long ones get skimmed.*
8. **Comments say why, not what.** *Why: a comment that retells the code is wrong after the next change.*
9. **Zero warnings.** An `#[allow]` needs its reason beside it. *Why: among many old warnings nobody sees the new one.*

**Tests**

10. **Every new part has a test that fails without it,** and its name or first comment says what it proves. *Why: a test
    that cannot fail only looks like safety.*
11. **Never weaken a test to make it pass:** no looser expectation, no dropped case, no `#[ignore]` (that is only for slow
    tests that part B of the gate runs). If the expectation itself was wrong, the report says why. *Why: the red test is
    the only one that told you something.*
12. **A longer time limit is not a fix.** Find out why it is slow, or wait for the event instead of the clock. *Why: a
    fixed limit measures how busy the computer is, not whether the code is right.*
13. **Tests run like the real thing:** the same calls, the same lock order, the same user rights. *Why: what only works
    in the test breaks at the first user.*
14. **Nothing in the program exists only for tests.** A seam is fine where the program needs it too. *Why: code that only
    tests reach is never proven to work, and still has to be kept.*

**Reports**

15. **What the report says, the code does,** and a test shows it. An intention is not a result. *Why: the next agent
    builds on the report without looking again.*

**Side by side**

16. **Helper files lie where only you work:** every script, log, exit file and scratch copy in a folder of your own, made with
    `mktemp -d -p <the folder of the worktrees>` and removed again. Never use a folder that agents share, such as the
    session's scratchpad, and never run a file there that you did not write. *Why: two agents pick the same obvious file
    name, and one then runs the other's script; and beside the worktrees nobody is asked for a permission.*
