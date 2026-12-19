---
type: Requirement
title: Web version
description: Play the game in a web browser from a static page on GitHub Pages, without downloading or building anything.
status: stable
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-19T14:29:20Z" }
---

# Web version

## Summary
The web version is the [Game window](../game-window/requirement.md) compiled to WebAssembly and shown by a static web page.
Anyone who opens the page can play; a workflow publishes the page on GitHub Pages.
Every rule of Game window, [Code editor](../code-editor/requirement.md) and [Battle](../battle/requirement.md) also holds in the web version, unless a requirement below overrides it.

Abbreviations: FR (functional requirement), AC (acceptance criterion), CI (continuous integration), SDK (software development kit), WASI (WebAssembly System Interface), URL (uniform resource locator).
"The site" is the directory `target/web`. "The browser storage" is the `localStorage` of the page.

## Functional Requirements

### Site
- FR-1: `web/build.sh`, run with the environment variable `WASI_SDK_PATH` set to a WASI SDK 34, writes the site. The site has the page `index.html` and every file the page needs.
- FR-2: The page refers to its files only with relative URLs, so it works in a subdirectory of a host (`https://<user>.github.io/<repository>/`). It loads nothing from another host.
- FR-3: The page has the title `LuaBots`. The game fills the browser window and follows its size. Overrides Game window FR-8 (start size).
- FR-4: The page needs no command line. The seed is always chosen from the clock. Overrides Game window FR-1, FR-5 and FR-7: nothing is written to stdout or stderr.

### Player's code
- FR-5: `Save` writes the code to the browser storage under the key `luabots/player.lua`. The status line shows the messages of Code editor FR-7 with the file name `player.lua`; the error message is shown when the browser refuses to store the code. Overrides where Code editor FR-7 writes.
- FR-6: `Load` opens no dialog. It replaces the code with the code in the browser storage as Code editor FR-8 does for a chosen file `player.lua`. When there is no stored code the status line shows `error: player.lua: cannot read file` and the code stays. Overrides Code editor FR-20 and FR-21.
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
- AC-3 (FR-5, FR-7, browser): Given an empty browser storage, when the player opens the Code editor and presses `Save`, then the browser storage holds exactly `bots/template.lua` under `luabots/player.lua`.
- AC-4 (FR-6, FR-7, browser): Given the stored code `-- mine`, when the page is opened, the code is selected with Ctrl+A and copied with Ctrl+C, then the clipboard holds `-- mine`. Given the stored code is then changed to `-- other`, when the player presses `Load`, then Ctrl+A and Ctrl+C, then the clipboard holds `-- other`.
- AC-5 (FR-8, browser): When the player presses Escape on the Welcome Page and then in the Code editor, then the game still draws new frames and `Save` still works.
- AC-6 (FR-9, browser): When the player selects all code and presses the key `Quote` that gives `:`, `Quote` with Shift that gives `*`, `Quote` with Shift that gives `"`, `Slash` that gives `/` and `Slash` with Shift that gives `?`, then the code is `:*"/?`.
- AC-7 (FR-10, browser): Given the code `ab` with the cursor at the start, when the player presses Shift+Right, Ctrl+C, End, Shift+Left and Ctrl+X, then the clipboard holds `b`; it held `a` after Ctrl+C.
- AC-8 (FR-3, FR-4, browser): Given the template, when the player presses `Play`, then the match runs for 3 seconds without an error in the console.
- AC-9 (FR-4): The seed made from the time 1.5 seconds after the Unix epoch is 1500000000.
- AC-10 (FR-11): The workflow `.github/workflows/pages.yml` runs on a push to `master` and by hand, and runs `web/build.sh`, then `web/test.mjs`, before it uploads the site.
- AC-11 (FR-12): All tests of the other features pass.
- AC-12 (FR-11, manual): After a push to `master` on GitHub, the published page opens and `Start Game`, `Build` and `Play` work.

## Out of Scope
- Opening and saving `.lua` files of the player's computer.
- Choosing the seed in the web version, for example with the URL.
- Touch controls and an on-screen keyboard.
- A progress bar or a message while the game loads or when the browser is too old.
- Showing `print` output and runtime errors of a match.
- Making the pictures or the download smaller.
