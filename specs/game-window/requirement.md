---
type: Requirement
title: Game window
description: Show one match live in a window, with the player's robot fighting the other Lua-controlled robots.
status: stable
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-18T23:30:00Z" }
---

# Game window

## Summary
The `luabots` binary is the game the player runs.
It loads the player's Lua file and the enemy Lua files, opens a window, and shows the match live at 20 frames per second.
The match itself follows every rule of [Battle](../battle/requirement.md); this feature adds no game rule.

Abbreviations: FR (functional requirement), AC (acceptance criterion), HP (hit points).
`<path>` in a message is a file path as given on the command line. Fixtures named below are in `specs/battle/`.

## Functional Requirements

### Command
- FR-1: `luabots [--seed <N>] <LUA_FILE>...` runs one match in a window. The first Lua file controls the player's robot (ID 1); every other file controls an enemy.
- FR-2: The number of Lua files must be 2 to 8. Otherwise stderr is `error: expected 2 to 8 Lua files, got <n>`, the exit code is 2, and no window opens.
- FR-3: Lua files are loaded before the window opens. A file that fails to load gives the same error line as Battle FR-5 to FR-9, the exit code is 1, and no window opens.
- FR-4: Without `--seed`, the seed is chosen from the system clock. `<N>` is an unsigned 64-bit integer.
- FR-5: When the match starts, stdout gets the line `seed: <N>`.
- FR-6: The arena is generated from the seed as in Battle FR-14 to FR-18.
- FR-7: A robot's runtime errors are written to stderr as in Battle FR-36.

### Window
- FR-8: The window has the title `LuaBots`, starts at 1920 × 1440 and can be resized.
- FR-9: The field is drawn with one scale factor for both axes, the largest at which the whole field fits in the window: `min(window width / 1920, window height / 1440)`. The field is centered in the window.
- FR-10: The match advances one frame for every 0.05 seconds of real time, whatever the drawing rate is.
- FR-11: When the match has ended, the final state stays on screen until the player closes the window or presses Escape. The command then exits with code 0. Closing the window or pressing Escape during the match also exits with code 0.

### Drawing
- FR-12: The field is covered with the floor sprite, repeated every 64 field units. Each obstacle is covered with the wall sprite, repeated every 32 field units from its top-left corner and cut at its right and bottom edges, with a dark outline.
- FR-13: Each living robot is drawn as a 48 × 48 sprite (the 32 × 32 picture, enlarged) centered on the robot and rotated to its angle (the sprite faces right at angle 0). The player's robot uses `robot-player.png` (blue) and every enemy uses `robot-enemy.png` (red).
- FR-14: Each living robot has its ID drawn beside it and a bar above it whose filled part is `hp / 100` of its length. When the bar above the robot would be outside the field, it is drawn below the robot instead.
- FR-15: Each bullet is drawn as a sprite centered on it: `shell.png` at 8 × 8 for the cannon, `round.png` at 4 × 4 for the machine gun.
- FR-16: When a robot is destroyed, an explosion (a circle that grows from radius 24 to radius 72) is drawn at its last position for the next 10 match frames. It is drawn with `explosion.png`, a row of five 32 × 32 pictures, as a square whose side is twice the radius. Picture `floor((radius − 24) × 5 / 48)` (0 to 4, never more than 4) is used. When the match ends during those frames, the explosion still finishes at the same speed (one step per 0.05 seconds) and then disappears.

### Texts
- FR-17: The top-left corner shows `seed <N>` and the time left as `<m>:<ss>`. The time left is `ceil((3600 − frames simulated) / 20)` seconds, so it starts at `3:00` and ends at `0:00`.
- FR-18: Below it, one line per robot shows `#<id> <file name> HP <hp>` for a living robot or `#<id> <file name> destroyed` for a destroyed one. `<file name>` is the last component of the path. The player's line ends with ` (you)`.
- FR-19: A banner in the middle of the window shows the player's outcome:

  | Situation | Banner |
  |---|---|
  | Match running, player's robot alive | none |
  | Player's robot destroyed (match running or ended) | `GAME OVER` |
  | Match ended with `win 1` | `YOU WIN` |
  | Match ended with a win of another robot | `GAME OVER` |
  | Match ended with a draw that includes robot 1 | `DRAW` |
  | Match ended with a draw that does not include robot 1 | `GAME OVER` |
  | Match ended with no survivors | `GAME OVER` |
- FR-21: The texts of FR-17 to FR-19 are drawn above the obstacles but below the robots, explosions and bullets, so that no text hides them.
- FR-22: Sprites are PNG files in `assets/`. They are built into the binary, so the game runs from any directory. They are scaled without smoothing, so pixels stay sharp.
- FR-23: Each text is drawn with a dark shadow, one pixel down and right, so that it can be read on the floor.
- FR-20: After the player's robot is destroyed, the match keeps running and stays on screen until it ends.

## Acceptance Criteria
ACs marked "manual" need a display and a person, so they have no integration test.
Where such an AC names a pure function, a unit test of that function covers it.

- AC-1 (FR-2): When `luabots` is run without arguments, then stdout is empty, stderr is `error: expected 2 to 8 Lua files, got 0` and the exit code is 2.
- AC-2 (FR-2): When `luabots idle.lua`, then stdout is empty, stderr is `error: expected 2 to 8 Lua files, got 1` and the exit code is 2.
- AC-3 (FR-3): When `luabots idle.lua missing.lua` (`missing.lua` does not exist), then stdout is empty, stderr is `error: <path of missing.lua>: cannot read file` and the exit code is 1.
- AC-4 (FR-3): When `luabots no-update.lua idle.lua`, then stdout is empty, stderr is `error: <path of no-update.lua>: function 'update' is not defined` and the exit code is 1.
- AC-5 (FR-3): When `luabots idle.lua syntax-error.lua`, then stdout is empty, stderr is a single line that starts with `error: <path of syntax-error.lua>: ` and the exit code is 1.
- AC-6 (FR-4): When `luabots --seed abc idle.lua idle.lua`, then stdout is empty and the exit code is 2.
- AC-7 (FR-1, FR-5, FR-6, FR-8, manual): When `luabots --seed 1 bots/hunter.lua bots/patrol.lua`, then a window titled `LuaBots` opens, stdout is `seed: 1`, and running it again shows the same arena.
- AC-8 (FR-9): The scale function gives scale 1 and offset (0, 0) for a 1920 × 1440 window, scale 0.5 and offset (0, 90) for a 960 × 900 window, and scale 2 and offset (330, 0) for a 4500 × 2880 window (unit test).
- AC-9 (FR-10, FR-17): The time-left function gives `3:00` for 0 frames simulated, `2:59` for 20, `0:01` for 3599 and `0:00` for 3600 (unit test). Manual: the clock on screen counts down one second per real second.
- AC-10 (FR-12, FR-13, FR-14, FR-15, FR-16, FR-22, FR-23, manual): During the match of AC-7, the floor, brick obstacles, a blue player robot and red enemy robots that turn with their angle, ID and HP bar, and bullets of two sizes are visible with sharp pixels; a destroyed robot is replaced by a short explosion.
- AC-15 (FR-16): The explosion-picture function gives 0 for radius 24, 2 for radius 48, 4 for radius 67.2 and 4 for radius 72 (unit test).
- AC-14 (FR-14, FR-16, FR-21, manual): A robot at the top edge of the field shows its bar below it; a robot that moves over a text stays fully visible; the explosion of the last robot destroyed in a match disappears within a second.
- AC-11 (FR-18): The robot-line function gives `#1 hunter.lua HP 80 (you)` for the living player robot loaded from `bots/hunter.lua` with 80 HP, and `#2 patrol.lua destroyed` for destroyed robot 2 loaded from `bots/patrol.lua` (unit test).
- AC-12 (FR-19, FR-20): The banner function gives the banner of each row of the FR-19 table (unit test). Manual: after the player's robot is destroyed, `GAME OVER` shows while the other robots keep fighting.
- AC-13 (FR-7, FR-11, manual): When `luabots specs/battle/error-always.lua bots/sitting-duck.lua`, then stderr gets `robot 1: frame 0: boom` once, and pressing Escape closes the window with exit code 0.

## Out of Scope
- Any change to the match rules of Battle.
- A layout file option.
- Sound.
- Pausing, restarting or changing the speed of a match.
- Choosing or editing Lua files inside the window.
- Online play, user accounts and rankings.
