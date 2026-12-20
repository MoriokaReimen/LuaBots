---
type: Requirement
title: Code editor
description: Edit the player's Lua code with syntax highlighting and automatic formatting inside the game window, build, save and load it, and start a match with it.
status: stable
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-20T09:08:39Z" }
---

# Code editor

## Summary
The Code editor is the screen of the [Game window](../game-window/requirement.md) in which the player writes the Lua code of their robot.
Its buttons test the code, save it to a file, load it back, start a match with it and show a guide to writing it.

Abbreviations: FR (functional requirement), AC (acceptance criterion), ID (identifier), UTF-8 (the text encoding of the file).
"The code" is the text in the edit area. "The start directory" is the directory from which `luabots` was started.
"The file" is the file from which `Load` read the code last; until a `Load` succeeds it is `player.lua` in the start directory. "The file name" is the name of the file without its directory.
"The cursor" is the place in the code where typed text goes; places are counted in characters from 0, the start of the code.
"Whitespace" is a space, a tab, a carriage return or a line break.

## Functional Requirements

### Screen
- FR-1: The Code editor screen shows, from top to bottom: one row with the buttons `Build`, `Save`, `Load`, `Play` and `Docs` in this order, the edit area, and one status line. The edit area fills the window between the button row and the status line.
- FR-2: The edit area edits the code as text of several lines. Typing a character inserts it at the cursor, Enter starts a new line and Tab inserts two spaces. Backspace removes the character before the cursor and Delete the character after it. Left and Right move the cursor by one character. Up and Down move it to the same column of the line above or below, or to the end of that line when it is shorter; Up on the first line and Down on the last line do nothing. Home and End move the cursor to the start and the end of its line. A key that is held down repeats.
- FR-3: The status line is empty when the command starts. After that it shows the message of the button used last.
- FR-4: When the command starts, the code is the content of `player.lua` in the start directory if it can be read as UTF-8 text. Otherwise the code is the template of Game window FR-29.
- FR-5: The code stays as it is while a match runs and is shown again when the player comes back from the match.

### Buttons
- FR-6: `Build` loads the code as Battle FR-5 to FR-9 load a Lua file that was given as `player.lua`, for robot ID 1 and the seed of the next match (Game window FR-6, FR-73). `update` is not called. On success the status line shows `build ok`. On failure it shows `player.lua: <message>`, with the message of Battle FR-7 to FR-9. A message that itself starts with `player.lua:` and a line number (a syntax error or an `error` call) is shown as it is, without a second `player.lua: ` before it.
- FR-7: `Save` writes the code to the file, replacing it without asking. On success the status line shows `saved <file name>`. When the file cannot be written it shows `error: <file name>: cannot write file`.
- FR-8: When the player chooses a file in the dialog of FR-20, `Load` replaces the code with the content of the chosen file, without asking, puts the cursor at the start of the code and forgets the changes of FR-13. The chosen file becomes the file, and the status line shows `loaded <file name>`. When the chosen file cannot be read as UTF-8 text, the code and the file stay as they are and the status line shows `error: <name>: cannot read file`, where `<name>` is the name of the chosen file without its directory.
- FR-9: `Play` does what `Build` does. On failure the status line shows the failure message of FR-6 and the Code editor stays. On success a match starts in which the code controls the player's robot (Game window FR-29). `Play` does not save the code.
- FR-10: The status messages of `Save` and `Load` name a file without its directory. The messages of `Build` and `Play` name the code `player.lua`, whatever the file is.
- FR-20: `Load` opens the dialog of the operating system for opening one file. The dialog starts in the start directory and offers the filter `Lua` for files that end with `.lua`. The window does not react while the dialog is open.
- FR-21: When the player closes the dialog without choosing a file, the code, the file and the status line stay as they are.

### Guide
"The guide" is an English text that explains how to write the code of a robot. It is the file `bots/guide.lua`, built into the binary.

- FR-22: `Docs` shows the guide when it is not shown, and hides it when it is shown. The guide is hidden when the command starts.
- FR-23: While the guide is shown, the edit area fills the left half of its place in FR-1 and the guide fills the right half, with a cyan line 2 pixels wide between them. While it is hidden, the edit area has the whole place.
- FR-24: The guide is drawn like the code: in the same text size, font and background, and in the colours of FR-16. It has no cursor.
- FR-25: The guide cannot be changed. Keys and mouse presses act on the code as they do without the guide; a mouse press on the guide does nothing.
- FR-26: While the guide is shown, the mouse wheel scrolls the half that the pointer is on, the guide in the same way as FR-14 scrolls the code. Overrides FR-14 for this case.
- FR-27: `Docs` changes neither the code nor the status line. Overrides FR-3 for this button.
- FR-28: The guide stays shown or hidden, at the same scroll position, while a match runs.
- FR-29: The guide is Lua code that `Build` accepts: the explanations are comments and the examples in it are a working robot. The formatter of FR-18 leaves it as it is.
- FR-30: The guide consists of printable ASCII characters and line breaks, and no line is longer than 60 characters, so every line fits in the right half at every window size.
- FR-31: The guide explains, with the values of [Battle](../battle/requirement.md):
  - how `update` is called (Battle FR-19) and that global variables keep their values (Battle FR-34)
  - the field, its axes, and the units of `angle`, `turret` and `aim` (Battle FR-10, FR-40, FR-51)
  - every key of the table that `update` returns, with its range and default (Battle FR-39, FR-51)
  - every key of `input` and of the tables in it (Battle FR-40)
  - the numbers of movement, boost, turret, weapons, shield, missile, strike and health packs (Battle FR-20 to FR-28, FR-50 to FR-76)
  - the Lua libraries, the functions that are not available, `print`, and the limits (Battle FR-33 to FR-38, FR-48)
  - how a match ends (Battle FR-41 to FR-43)
  - the buttons of this screen

### Selection, clipboard and undo
- FR-11: Shift together with an arrow key, Home or End moves the cursor and selects the code between the place where the selection began and the cursor. Pressing the mouse button in the edit area puts the cursor at the character place nearest to the pointer; dragging with the button held selects from there to the pointer. Ctrl+A selects the whole code and puts the cursor at its end. Moving the cursor without Shift, or a mouse press, ends the selection. The selected code has a different background.
- FR-12: While code is selected, typing, Enter, Tab and Ctrl+V first remove the selected code, and Backspace and Delete remove only the selected code. Ctrl+C copies the selected code to the clipboard. Ctrl+X copies it and removes it. Ctrl+V inserts the clipboard text at the cursor; carriage returns in it are dropped. Ctrl+C and Ctrl+X do nothing when nothing is selected.
- FR-13: Ctrl+Z takes back the last change of the code and puts the cursor where it was before that change. Ctrl+Y makes the change that Ctrl+Z took back last again and puts the cursor where it was after that change. One change is one typed character, one Enter, one Tab, one removal by Backspace or Delete, one Ctrl+V, one Ctrl+X, or one automatic format (FR-17). Both keys end the selection. A new change forgets the changes that were taken back. At least the last 1000 changes can be taken back.
- FR-14: The mouse wheel scrolls the code up and down. After each key press that moves the cursor or changes the code, the edit area scrolls, up and down and sideways, so far that the cursor is visible.

### Syntax highlighting
- FR-15: Each character of the code belongs to one class, found by reading the code from its start with these rules, the first that fits at a place wins:
  - **comment:** `--` up to the end of the line (the line break is not part). When `--` is directly followed by a long bracket (`[`, then zero or more `=`, then `[`), the comment runs through the closing long bracket with the same number of `=`, or to the end of the code when there is none.
  - **string:** from `"` or `'` through the next same quote character. A backslash and the character after it are part of the string and do not end it. A string without closing quote ends at the end of its line. A long bracket starts a string that runs through its closing long bracket, or to the end of the code when there is none.
  - **number:** starts at a digit, or at a `.` that is directly followed by a digit, and runs over the letters, digits and `.` that follow. A `+` or `-` is part of the number when it directly follows `e` or `E` in a number that does not start with `0x` or `0X`, or `p` or `P` in a number that does.
  - **keyword:** a name that is one of `and`, `break`, `do`, `else`, `elseif`, `end`, `false`, `for`, `function`, `goto`, `if`, `in`, `local`, `nil`, `not`, `or`, `repeat`, `return`, `then`, `true`, `until`, `while`. A name is a run of letters, digits and `_` that is as long as possible and does not start with a digit.
  - **other:** every other character, including names that are not keywords and whitespace.
- FR-16: The edit area draws each character in the colour of its class, as red, green, blue from 0 to 255: comment (125, 135, 125), string (152, 195, 121), number (209, 154, 102), keyword (198, 120, 221), other (225, 225, 225).

### Automatic format
- FR-17: When 1 second has passed since the last change of the code made by typing, Enter, Tab, Backspace, Delete, Ctrl+V or Ctrl+X, and no code is selected, the code is formatted once. Ctrl+Z, Ctrl+Y, `Load` and moving the cursor do not cause a format. A format that would not alter the code is not a change of FR-13. The status line is not changed.
- FR-18: The formatted code is the result of the formatter StyLua, version 2.7, for Lua 5.4 syntax, with an indentation of two spaces and all other settings as StyLua has them by default. Code that StyLua cannot read (a syntax error) stays as it is.
- FR-19: After a format the cursor is placed as follows. Let `n` be the number of characters before the cursor that are not whitespace, and `k` the number of line breaks between the `n`-th such character (or the start of the code when `n` is 0) and the cursor. In the formatted code the cursor goes directly after the `n`-th character that is not whitespace (or to the start when `n` is 0, or to the end when the formatted code has fewer such characters). When `k` is 1 or more it then moves forward over whitespace until it has passed `k` line breaks or the next character is not whitespace, and after that over the spaces and tabs that directly follow.

## Acceptance Criteria
This feature adds no command and no command-line argument, so its ACs are tests of the library functions behind the buttons, or manual.
ACs marked "manual" need a display and a person.

- AC-1 (FR-6): Building the template of Game window FR-29 gives `build ok`.
- AC-2 (FR-6): Building the code `update = 1` gives `player.lua: function 'update' is not defined`.
- AC-3 (FR-6): Building the code `x = (` gives a single line that starts with `player.lua:1:`.
- AC-4 (FR-6): Building the code `while true do end` gives `player.lua: instruction limit exceeded`.
- AC-5 (FR-6): Building the code `calls = 0 function update(input) error("called") end` gives `build ok`.
- AC-6 (FR-7, FR-8, FR-10): In an empty directory, saving the code `function update() return {} end` to the file `player.lua` of that directory gives `saved player.lua` and a file `player.lua` with exactly that content; loading that file then gives `loaded player.lua` and that code.
- AC-7 (FR-7): Saving to the file `player.lua` of a directory that does not exist gives `error: player.lua: cannot write file`.
- AC-8 (FR-8): Loading a file `player.lua` that does not exist gives `error: player.lua: cannot read file`. The same message is given when `player.lua` holds the two bytes `FF FE`.
- AC-21 (FR-7, FR-8, FR-10): In a directory with a file `hunter.lua` that holds `function update() return {} end`, loading that file gives `loaded hunter.lua` and that code. Saving the code `x = 1` to that file then gives `saved hunter.lua`, the file `hunter.lua` holds exactly `x = 1`, and the directory has no `player.lua`. Loading a file `missing.lua` that does not exist gives `error: missing.lua: cannot read file`.
- AC-22 (FR-8, FR-20, FR-21, manual): In the game, press `Load` and see the file dialog open in the start directory; close it without a choice and see the code and the status line unchanged. Press `Load` again, choose another `.lua` file and see its code and `loaded <file name>`; change the code, press `Save` and see `saved <file name>` and the change in that file, while `player.lua` is unchanged.
- AC-9 (FR-4): The start code is the content of `player.lua` when the directory has that file, and the template when it has none or when the file holds the two bytes `FF FE`.
- AC-11 (FR-2): With the code `abcdef`, a line break, `ab`, a line break, `abcdef` and the cursor at 5, Down puts the cursor at 9, a second Down at 12, End at 16 and Home at 10. With the cursor at 0, typing `x`, Enter and Tab gives the code `x`, a line break, two spaces and then the old code, and the cursor at 4.
- AC-12 (FR-11, FR-12): With the code `hello world` and the cursor at 0, Shift+Right twice and then cut gives the clipboard text `he`, the code `llo world` and the cursor at 0. With the code `hello world`, select all and then typing `x` gives the code `x` and the cursor at 1. With the code `abc` and the characters from 1 to 2 selected, Backspace gives `ac` and the cursor at 1. Pasting the text `a`, carriage return, line break, `b` into empty code gives `a`, a line break, `b`.
- AC-13 (FR-13): With the code `ab` and the cursor at 1, typing `c` gives `acb` and the cursor at 2; undo gives `ab` and the cursor at 1; redo gives `acb` and the cursor at 2. After undo, typing `d` gives `adb`, and redo then changes nothing. Undo on code without changes changes nothing.
- AC-14 (FR-15): The classes of the line `local x = 10 -- n` are: `local` keyword, `10` number, `-- n` comment, every other character other.
- AC-15 (FR-15): In `s = "a\"b" .. [[x]] .. 'c'` the three strings `"a\"b"`, `[[x]]` and `'c'` are string and every other character is other. In `"abc`, a line break, `y` the first line is string and `y` is other. In `--[==[ a`, a line break, `b ]==] nil` everything through `]==]` is comment and `nil` is keyword. In `--[[ a` without a closing bracket everything is comment.
- AC-16 (FR-15): In `0x1F 1e-3 .5 3.14 0xAp+2 0xE+1` the numbers are `0x1F`, `1e-3`, `.5`, `3.14`, `0xAp+2`, `0xE` and the last `1`; the `+` before the last `1` and the spaces are other. In `a.b _end endx format` every character is other. Empty code has no characters and no classes.
- AC-17 (FR-18): Formatting `function update(input) return {throttle=50} end` gives the three lines `function update(input)`, `  return { throttle = 50 }` and `end`, each ended by a line break. Formatting `local x = 1`, carriage return, line break, `local y = 2` gives `local x = 1`, line break, `local y = 2`, line break. Formatting empty code and code of only whitespace gives empty code.
- AC-18 (FR-18): Formatting `x = (` leaves the code as it is. Formatting the template of Game window FR-29 leaves it as it is.
- AC-19 (FR-19): Formatting `local   x=1` with the cursor at 9 gives `local x = 1` with a line break and the cursor at 7. Formatting `if x then`, line break, `print(x)`, line break, `end` with the cursor at 10 gives the cursor at 12. Formatting `local x = 1` followed by three line breaks with the cursor at 14 gives the cursor at 12. Formatting `  x=1` with the cursor at 0 gives the cursor at 0.
- AC-20 (FR-2, FR-11, FR-12, FR-13, FR-14, FR-16, FR-17, manual): In the game, see keywords, strings, numbers and comments of the template in their colours. Type `local   t={1,2}` on a new line at the end, wait one second and see it change to `local t = { 1, 2 }`; press Ctrl+Z and see the typed form again. Hold Right and see the cursor run. Select text with Shift+arrows and with the mouse, copy, cut and paste it. Type more lines than fit and see the area follow the cursor; scroll back with the wheel.
- AC-10 (FR-1, FR-2, FR-3, FR-5, FR-9, manual): In the game, type code, press `Build` and see `build ok`; break the code, press `Play` and see the error in the status line; repair it, press `Save`, quit, start again and see the saved code; press `Play`, press Escape in the match and see the code again.
- AC-23 (FR-29): Building the guide gives `build ok`. Formatting the guide leaves it as it is.
- AC-24 (FR-30): Every character of the guide is a line break or from space to `~`, and its longest line has at most 60 characters.
- AC-25 (FR-31): The guide contains, as whole words, every output key of Battle FR-39 and FR-51, every key of `input` and of the tables in it of Battle FR-40, every function that Battle FR-33 makes unavailable, and the names `Build`, `Save`, `Load`, `Play` and `Docs`.
- AC-26 (FR-29): Given the guide as robot 1 and `bots/hunter.lua` as robot 2, when `luabots-sim --seed 1 bots/guide.lua bots/hunter.lua` (paths from the repository root), then the exit code is 0 and stderr is empty.
- AC-27 (FR-22 to FR-28, manual): In the game, press `Docs` and see the guide in the right half and the code in the left half, every line of the guide complete. Scroll each half with the wheel while the pointer is on it. Click on the guide and type: the text goes into the code. Press `Play`, then Escape, and see the guide at the same place. Press `Docs` again and see the code over the whole width.

## Out of Scope
- Selecting and copying text of the guide, searching it, and links in it.
- The guide in other languages than English.
- Closing the guide with a key; Escape ends the command as before (Game window FR-27).
- Line numbers, search, and keyboard shortcuts for the buttons.
- Highlighting of names of the standard library or of the robot's input, and of matching brackets.
- Settings for the formatter, a button to format, and a way to turn the automatic format off.
- Automatic indentation on Enter, moving by words (Ctrl+arrows), Page Up and Page Down, selecting a word by double click, and several typed characters as one undo step.
- Choosing the file for `Save` (a "save as" dialog), and several save slots.
- A warning about unsaved changes on `Load`, `Play` or when the game ends.
- Characters outside ASCII (American Standard Code for Information Interchange): they are kept in the file, but the built-in font cannot draw them.
- Showing `print` output or runtime errors of a match inside the window.
