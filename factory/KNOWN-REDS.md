# Known reds

Tests that are red for a known reason. A row names a red; it never turns a red gate green. A red without a row is new and
gets judged first.

| test | message | class | owner | first | last | due | state |
|---|---|---|---|---|---|---|---|
| worktree::lanes_that_start_at_the_same_moment_all_get_their_worktree | commondir | race | wave-factory | 2026-12-26 | 2026-12-26 | 2027-01-31 | closed |
| tests::documents::without_a_run_the_documents_come_from_the_checkout | WouldBlock | load | wave-viewer | 2026-12-26 | 2026-12-26 | 2027-01-31 | open |
| tests::testfile::state::a_test_file_is_redacted_and_cut | WouldBlock | load | wave-viewer | 2026-12-26 | 2026-12-26 | 2027-01-31 | open |
| machine::queue::one_that_is_paused_holds_nobody_up | the process id did not come | race | wave-factory | 2026-12-27 | 2026-12-27 | 2027-01-31 | open |
| machine::queue::paused::after_pauses_at_any_moment_everybody_is_served | place 38 did not come | load | wave-factory | 2026-12-29 | 2026-12-29 | 2027-01-31 | open |

- **test**: its full name. **message**: the part of its message that tells this red from others.
- **class**: load (green three times alone with `wave-factory reds rerun`), race, bug, or environment.
- **owner**: the area that fixes it. **first**, **last**: when it was seen, as yyyy-mm-dd.
- **due**: the wave or the date (yyyy-mm-dd) by which it is fixed. `wave-factory reds overdue` lists what is late, and the
  next wave takes it up at its cause, never with a longer time limit or a weaker test.
- **state**: open or closed. Delete a closed row once it has stayed green for a while.
