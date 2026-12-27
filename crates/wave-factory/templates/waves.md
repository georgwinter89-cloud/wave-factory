# Waves

One file per wave, `<wave>.json`, written by the desk with `/wave-factory:plan` and checked by
`wave-factory plan factory/waves/<wave>.json`.

```json
{
  "wave": "001-parser",
  "size": "lean",
  "goal": "What is true after this wave, in two or three sentences.",
  "base": "<the full commit the lanes start from: git rev-parse {{main}}>",
  "lanes": [
    {
      "id": "PA",
      "title": "a few words",
      "areas": ["<area from wave-factory.toml>"],
      "owned": ["<folder or file this lane alone edits>/"],
      "text": "The whole task: what to build, what it must do in which case, the reference to compare with, which tests.",
      "after": null,
      "shared": ["<file it edits together with other lanes>"],
      "spec": ["<point of factory/SPEC.md that this lane builds, like S7>"]
    }
  ]
}
```

- `wave`: lower-case letters, digits and dashes; the name of the file, too.
- `id`: 2 to 4 capitals or digits, a capital first; not `IN`, which is the integrator.
- `after`: the id of a lane whose finished branch this one starts from, or `null`.
- `text` is all the builder knows of the task. It can ask the desk while it works, but often does not see that something is
  missing, and then it guesses.
- `Cargo.lock` belongs to nobody and need not be listed. A new crate that a lane may add stands in its `text`, with the version:
  agents download nothing on their own.
- `spec`: the points of `factory/SPEC.md` that the lane builds; may be missing. Its agents get their texts. No wave starts that
  would build a point that is `open`: the owner decides it first.
- `"off": true` in a lane takes it out of the wave, and its text stays here. The lanes that come after it must be off, too. The
  owner can switch this and the size in Wave Factory Viewer.
- A small wave has exactly one lane.
