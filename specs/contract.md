---
type: Contract
title: App-wide contract
description: Requirements that every LuaBots feature must follow.
status: stable
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-18T12:00:00Z" }
---

# App-wide contract

## Summary
Rules shared by every feature.
A feature must meet them in addition to its own `requirement.md`.
A feature spec overrides one of them only by saying so.

## Requirements
Each requirement has an ID of the form `C-n`.
IDs are stable: never renumber or reuse one.

- C-1: A command that completes its work exits with code 0.
- C-2: When a command fails because of a file it was given (the file cannot be read, or its content is invalid), it writes exactly one line `error: <message>` to stderr, writes nothing to stdout, and exits with code 1.
- C-3: When a command is called with wrong arguments (an unknown option, a missing or invalid option value, a wrong number of files), it writes a message to stderr, writes nothing to stdout, and exits with code 2.
- C-4: Every line a command writes ends with a line feed (`\n`). Results go to stdout. Errors and diagnostics go to stderr.
- C-5: A file path in a message is written exactly as it was given on the command line.
