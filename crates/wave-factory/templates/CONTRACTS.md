# Contracts

The interfaces that lanes build against, so that several can work at once. The integrator and the desk keep the table. A
lane that needs a change here asks for it in its report and does not edit this file.

An entry is a row with all five cells; a `|` inside a cell is written `\|`. For example:
`| the token list | src/token.rs | parser | writer | tokens.rs in tests/ |`

| Interface | Where | Owner (area) | Used by | The test that holds it |
|---|---|---|---|---|
