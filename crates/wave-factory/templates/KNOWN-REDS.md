# Known reds

Tests that are red for a known reason. A row names a red; it never turns a red gate green. A red without a row is new and
gets judged first.

An entry is a row with all eight cells; a `|` inside a cell is written `\|`. For example:
`| lexer::ends | want 3, got 2 | race | parser | 2027-03-04 | 2027-03-06 | 004-lexer | open |`

| test | message | class | owner | first | last | due | state |
|---|---|---|---|---|---|---|---|

- **test**: its full name. **message**: the part of its message that tells this red from others.
- **class**: load (green three times alone with `wave-factory reds rerun`), race, bug, or environment.
- **owner**: the area that fixes it. **first**, **last**: when it was seen, as yyyy-mm-dd.
- **due**: the wave or the date (yyyy-mm-dd) by which it is fixed. `wave-factory reds overdue` lists what is late, and the
  next wave takes it up at its cause, never with a longer time limit or a weaker test.
- **state**: open or closed. Delete a closed row once it has stayed green for a while.
