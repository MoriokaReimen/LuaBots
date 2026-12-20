---
type: Requirement
title: Web version
description: Play the game in a web browser from a static page on GitHub Pages, without downloading or building anything.
status: stable
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-20T07:53:59Z" }
---

# Web version

## Summary
The web version is the [Game window](../game-window/requirement.md) compiled to WebAssembly and shown by a static web page.
Anyone who opens the page can play; a workflow publishes the page on GitHub Pages.
Every rule of Game window, [Code editor](../code-editor/requirement.md) and [Battle](../battle/requirement.md) also holds in the web version, unless a requirement below overrides it.

Abbreviations: FR (functional requirement), AC (acceptance criterion), CI (continuous integration), SDK (software development kit), WASI (WebAssembly System Interface), URL (uniform resource locator).
"The site" is the directory `target/web`. "The browser storage" is the `localStorage` of the page.
"The save dialog" is the dialog that the browser opens for `showSaveFilePicker`; Chromium browsers (Chrome, Edge) have it, Firefox and Safari do not.
"The file name" is the name of the file that `Save` wrote or `Load` read last; until then it is `player.lua`.

## Functional Requirements

### Site
- FR-1: `web/build.sh`, run with the environment variable `WASI_SDK_PATH` set to a WASI SDK 34, writes the site. The site has the page `index.html` and every file the page needs.
- FR-2: The page refers to its files only with relative URLs, so it works in a subdirectory of a host (`https://<user>.github.io/<repository>/`). It loads nothing from another host.
- FR-3: The page has the title `LuaBots`. The game fills the browser window and follows its size. Overrides Game window FR-8 (start size).
- FR-4: The page needs no command line. The seed is always chosen from the clock. Overrides Game window FR-1, FR-5 and FR-7: nothing is written to stdout or stderr.

### Player's code
- FR-5: `Save` opens the save dialog. The dialog suggests the file name and offers the filter `Lua` for files that end with `.lua`. `Save` writes the code, as it was when `Save` was pressed, to the chosen file, replacing its content. The chosen file then gives the file name, and the status line shows `saved <file name>`. When the chosen file cannot be written, or the browser refuses to open the dialog, the file name stays and the status line shows `error: <name>: cannot write file`, where `<name>` is the name of the chosen file, or the file name when there is none. Pressing `Save` again before the first one has ended does nothing. Overrides where Code editor FR-7 writes.
- FR-6: `Load` opens the dialog of the browser for opening one file, which offers files that end with `.lua`. It replaces the code with the content of the chosen file as Code editor FR-8 does. The chosen file then gives the file name. Overrides Code editor FR-20: the browser chooses the directory in which the dialog starts, and the game keeps drawing while the dialog is open.
- FR-13: When the browser has no save dialog, `Save` gives the code to the browser as a download with the file name, and the status line shows `saved <file name>`. The settings of the browser decide whether it asks for a place.
- FR-14: When the player closes the dialog of `Save` or `Load` without choosing a file, the code, the file name, the status line and the browser storage stay as they are.
- FR-15: Each time FR-5 or FR-13 shows `saved <file name>`, the code that was saved is also in the browser storage under the key `luabots/player.lua`. When the browser refuses to store the code, nothing else changes. `Load` does not change the browser storage.
- FR-7: When the page opens, the code is the code in the browser storage, or the template when there is none. Overrides where Code editor FR-4 reads.

### Keys
- FR-8: Pressing Escape on the Welcome Page or in the Code editor does nothing. Overrides Game window FR-27 for these two screens; during a match Escape still opens the Code editor.
- FR-9: Every key types the character that the player's keyboard layout gives it, with and without Shift. This includes the keys that the browser names `Quote` and `Slash`.
- FR-10: After Ctrl+C or Ctrl+X in the Code editor, the clipboard of the operating system holds the text copied by this key press, not the one of an earlier key press.

### Publishing
- FR-11: A GitHub Actions workflow builds the site, runs the browser test of AC-2 and then publishes the site on GitHub Pages. It runs on every push to `master` and when started by hand. It does not publish when the build or the browser test fails.

### Desktop version
- FR-12: The desktop game behaves as before.

## Acceptance Criteria
ACs marked "browser" are checked by `web/test.mjs`, which opens the built site in headless Chromium. It exits with code 0 when all hold and with code 1 otherwise.
ACs marked "manual" need a person.

- AC-1 (FR-1, FR-2, FR-3): `web/index.html` has the title `LuaBots`, and no `src`, `href` or loaded file in it starts with `/` or contains `://`.
- AC-2 (FR-1, FR-2, FR-3, FR-4, browser): Given the site served in the subdirectory `/LuaBots/`, when the page is opened, then every request it makes is below `/LuaBots/` and succeeds, the canvas has the size of the window, and no error is written to the console.
- AC-3 (FR-5, FR-7, FR-15, browser): Given an empty browser storage, when the player opens the Code editor, presses `Save` and chooses the file `mine.lua`, then the dialog suggested `player.lua`, and the file and the browser storage under `luabots/player.lua` hold exactly `bots/template.lua`. When the player presses `Save` again, then the dialog suggests `mine.lua`.
- AC-4 (FR-6, FR-7, FR-15, browser): Given the stored code `-- mine`, when the page is opened, the code is selected with Ctrl+A and copied with Ctrl+C, then the clipboard holds `-- mine`. When the player then presses `Load` and chooses a file `hunter.lua` that holds `-- other`, then Ctrl+A and Ctrl+C, then the clipboard holds `-- other` and the browser storage still holds `-- mine`. When the player then presses `Save`, then the dialog suggests `hunter.lua`.
- AC-5 (FR-8, browser): When the player presses Escape on the Welcome Page and then in the Code editor, then the game still draws new frames and `Save` still works.
- AC-6 (FR-9, browser): When the player selects all code and presses the key `Quote` that gives `:`, `Quote` with Shift that gives `*`, `Quote` with Shift that gives `"`, `Slash` that gives `/` and `Slash` with Shift that gives `?`, then the code is `:*"/?`.
- AC-7 (FR-10, browser): Given the code `ab` with the cursor at the start, when the player presses Shift+Right, Ctrl+C, End, Shift+Left and Ctrl+X, then the clipboard holds `b`; it held `a` after Ctrl+C.
- AC-8 (FR-3, FR-4, browser): Given the template, when the player presses `Play`, then the match runs for 3 seconds without an error in the console.
- AC-9 (FR-4): The seed made from the time 1.5 seconds after the Unix epoch is 1500000000.
- AC-10 (FR-11): The workflow `.github/workflows/pages.yml` runs on a push to `master` and by hand, and runs `web/build.sh`, then `web/test.mjs`, before it uploads the site.
- AC-11 (FR-12): All tests of the other features pass.
- AC-12 (FR-11, manual): After a push to `master` on GitHub, the published page opens and `Start Game`, `Build` and `Play` work.
- AC-13 (FR-13, FR-15, browser): Given a browser without the save dialog and the stored code `-- größe 日本 🤖`, when the player presses `Save`, then the browser downloads a file `player.lua` that holds exactly this code, and the browser storage holds it too.
- AC-14 (FR-14, browser): Given the stored code `-- mine`, when the player types `x`, presses `Save` and closes the dialog without a choice, then the browser storage still holds `-- mine`. When the player then presses `Load` and closes the dialog without a choice, then Ctrl+A and Ctrl+C, then the clipboard holds `x-- mine`.
- AC-15 (FR-5, FR-15, browser): Given the stored code `-- mine`, when the player types `x`, presses `Save` and chooses a file that cannot be written, then the browser storage still holds `-- mine`, and the next `Save` still suggests `player.lua`.
- AC-16 (FR-6, browser): Given the stored code `-- mine`, when the player presses `Load` and chooses a file that holds the two bytes `FF FE`, then Ctrl+A and Ctrl+C, then the clipboard holds `-- mine`.
- AC-17 (FR-15, browser): Given a browser that refuses to store code, when the player presses `Save` and chooses a file, then the file holds the code and the game still draws new frames.
- AC-18 (FR-5, FR-6, FR-13): The status line for the file name `hunter.lua` is `saved hunter.lua` after a save, `error: hunter.lua: cannot write file` after a failed save, `loaded hunter.lua` after a load and `error: hunter.lua: cannot read file` after a failed load (unit test).
- AC-19 (FR-5, FR-6, FR-14, manual): In Chrome, press `Save` and see the dialog of the operating system with `player.lua`; choose a place and see the file there and `saved player.lua`. Press `Load`, choose a `.lua` file and see its code and `loaded <file name>`. Open both dialogs again, close them without a choice and see the code and the status line unchanged.
- AC-20 (FR-5, browser): Given the template and the open save dialog, when the player types `x` and presses `Save` again, then no second dialog opens. When the player then chooses the file `mine.lua`, then the file and the browser storage hold exactly `bots/template.lua`.

## Out of Scope
- Saving to the file of the last `Save` or `Load` without a dialog.
- Choosing the seed in the web version, for example with the URL.
- Touch controls and an on-screen keyboard.
- A progress bar or a message while the game loads or when the browser is too old.
- Showing `print` output and runtime errors of a match.
- Making the pictures or the download smaller.
