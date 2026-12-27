# How the finished program shall be

What a user of the finished program sees and can do, point by point. The desk writes it with the owner, with the skill
`wave-factory:spec`, and the owner can switch the points in Wave Factory Viewer too, and take them out. How the code is built
does not belong here.

This is the overview. What the owner decides on the way stands in `DECISIONS.md` and holds against a point here; the desk then
brings the point in line.

An entry is one bullet below its area, a line `## <area>`: `- S<number> [<state>] <text>`, its further lines set in.

* `[fixed]`: the owner decided it, and agents build exactly that. `[open]`: it is not decided, and no wave builds it before the
  owner has decided. Either becomes `[fixed, built]` or `[open, built]` once a merged wave has built it.
* An open point is a proposal, or a question when its text ends with `?`. A question gets fixed only with the owner's answer in a
  line of its own, `Answer (<yyyy-mm-dd>): <text>`.
* The number of a point that is gone is never given again. A line in front of the first area holds these numbers, going up, with an
  empty line above and below it: `Gone: S9, S12`. A new point gets the highest number of all points and of that line plus one.

<!--
## The pages
- S1 [fixed, built] The program writes one page for each file.
- S2 [open] Without a setting the pages go into the folder `site`.
- S3 [fixed] What happens when the target folder has files already?
  Answer (2027-03-04): it asks, and with --force it does not.
-->
