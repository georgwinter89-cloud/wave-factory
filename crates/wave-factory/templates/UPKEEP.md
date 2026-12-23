# Upkeep: what the upkeep lens looks for

Not bugs: whether the code got simpler to keep alive, or messier. Code can work and still be something nobody wants to
change a year from now. An entry of the list below has the next number and begins with its core in bold:
`13. **<core>.** <more>`

**How to look.** Read every new file and every heavily changed file whole. For each new helper, type or module, search
the workspace for one that already does the job, and say in the finding what you searched for. Judge the change and what
it touches, not the whole project.

**What to report.** Few findings, each one sure, each fixable inside the item without changing what the program does.
Nothing that rustfmt or clippy says, no matters of taste. Name the function, type or file to use instead.

1. **A simpler shape.** Would another way to cut it make whole branches, types or helpers unnecessary? Moving code
   around without fewer ideas to keep in mind is not simpler.
2. **Repeats and copies.** A helper that exists already; the same logic pasted with small changes.
3. **Special cases.** A new flag, mode parameter or `Option` that serves one caller in the middle of shared code; the same
   condition checked in several places.
4. **Silent fallbacks.** An error or an impossible state turned into a default. If the state cannot happen,
   let the type say so.
5. **Two places for one fact.** The same state in two fields, lists or files, kept alike by hand.
6. **Empty layers.** A wrapper that only passes on, a trait with one implementation and no reason, a builder for three
   fields, a module for one function.
7. **Wrong place.** One feature's logic in a shared crate; helpers or public items that only tests use.
8. **`unsafe` wider than needed,** or the same raw access written out in several places.
9. **Dead remains.** Code, fields, features, files and comments of an earlier attempt; an `#[allow]` without its reason; a
   TODO nobody owns.
10. **Comments and names.** A comment that retells the next line; a missing reason beside a strange value; a name that
    needs a comment to be understood.
11. **File size.** A file the change pushed past about 400 lines: name the split by concern.
12. **Magic numbers.** A bare number in the logic that should be one named constant.

**Severity.** *high*: a second copy of something that exists, or a fallback that hides a wrong state. *medium*: a clear
simplification inside the change. *low*: small, or bigger than the item; then write "later" into the fix.
