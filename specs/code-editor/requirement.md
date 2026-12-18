---
type: Requirement
title: Code editor
description: Edit, build, save and load the player's Lua code inside the game window and start a match with it.
status: stable
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-19T02:00:00Z" }
---

# Code editor

## Summary
The Code editor is the screen of the [Game window](../game-window/requirement.md) in which the player writes the Lua code of their robot.
Its buttons test the code, save it to a file, load it back and start a match with it.

Abbreviations: FR (functional requirement), AC (acceptance criterion), ID (identifier), UTF-8 (the text encoding of the file).
"The code" is the text in the edit area. "The file" is `player.lua` in the directory from which `luabots` was started.

## Functional Requirements

### Screen
- FR-1: The Code editor screen shows, from top to bottom: one row with the buttons `Build`, `Save`, `Load` and `Play` in this order, the edit area, and one status line. The edit area fills the window between the button row and the status line.
- FR-2: The edit area edits the code as text of several lines: typing a character inserts it, Enter starts a new line, Backspace and Delete remove a character, the arrow keys move the cursor, and Ctrl+V inserts the clipboard text. Text that does not fit in the area can be scrolled.
- FR-3: The status line is empty when the command starts. After that it shows the message of the button used last.
- FR-4: When the command starts, the code is the content of the file if it can be read as UTF-8 text. Otherwise the code is the template of Game window FR-29.
- FR-5: The code stays as it is while a match runs and is shown again when the player comes back from the match.

### Buttons
- FR-6: `Build` loads the code as Battle FR-5 to FR-9 load a Lua file that was given as `player.lua`, for robot ID 1 and the seed of the run. `update` is not called. On success the status line shows `build ok`. On failure it shows `player.lua: <message>`, with the message of Battle FR-7 to FR-9. A message that itself starts with `player.lua:` and a line number (a syntax error or an `error` call) is shown as it is, without a second `player.lua: ` before it.
- FR-7: `Save` writes the code to the file, replacing it without asking. On success the status line shows `saved player.lua`. When the file cannot be written it shows `error: player.lua: cannot write file`.
- FR-8: `Load` replaces the code with the content of the file, without asking. On success the status line shows `loaded player.lua`. When the file cannot be read as UTF-8 text, the code stays as it is and the status line shows `error: player.lua: cannot read file`.
- FR-9: `Play` does what `Build` does. On failure the status line shows the failure message of FR-6 and the Code editor stays. On success a match starts in which the code controls the player's robot (Game window FR-29). `Play` does not save the code.
- FR-10: The status messages name the file as `player.lua`, whatever the directory is.

## Acceptance Criteria
This feature adds no command and no command-line argument, so its ACs are tests of the library functions behind the buttons, or manual.
ACs marked "manual" need a display and a person.

- AC-1 (FR-6): Building the template of Game window FR-29 gives `build ok`.
- AC-2 (FR-6): Building the code `update = 1` gives `player.lua: function 'update' is not defined`.
- AC-3 (FR-6): Building the code `x = (` gives a single line that starts with `player.lua:1:`.
- AC-4 (FR-6): Building the code `while true do end` gives `player.lua: instruction limit exceeded`.
- AC-5 (FR-6): Building the code `calls = 0 function update(input) error("called") end` gives `build ok`.
- AC-6 (FR-7, FR-8, FR-10): In an empty directory, saving the code `function update() return {} end` gives `saved player.lua` and a file `player.lua` with exactly that content; loading then gives `loaded player.lua` and that code.
- AC-7 (FR-7): Saving into a directory that does not exist gives `error: player.lua: cannot write file`.
- AC-8 (FR-8): Loading in a directory without `player.lua` gives `error: player.lua: cannot read file`. The same message is given when `player.lua` holds the two bytes `FF FE`.
- AC-9 (FR-4): The start code is the content of `player.lua` when the directory has that file, and the template when it has none or when the file holds the two bytes `FF FE`.
- AC-10 (FR-1, FR-2, FR-3, FR-5, FR-9, manual): In the game, type code, press `Build` and see `build ok`; break the code, press `Play` and see the error in the status line; repair it, press `Save`, quit, start again and see the saved code; press `Play`, press Escape in the match and see the code again.

## Out of Scope
- Syntax highlighting, line numbers, search, and keyboard shortcuts for the buttons.
- Choosing a file name, several save slots, a file dialog.
- A warning about unsaved changes on `Load`, `Play` or when the game ends.
- Characters outside ASCII (American Standard Code for Information Interchange): they are kept in the file, but the built-in font cannot draw them.
- Showing `print` output or runtime errors of a match inside the window.
