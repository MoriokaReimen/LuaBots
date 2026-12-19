---
type: Requirement
title: Battle
description: Run one match between 2 to 16 Lua-controlled robots without a window and print the result.
status: stable
generated: { by: claude-code/claude-fable-5-2, at: "2026-12-19T23:58:00Z" }
---

# Battle

## Summary
The battle engine runs one free-for-all match between 2 to 16 robots, each controlled by a Lua script.
The `luabots-sim` binary runs a match without a window and prints the result.
It exists for automated tests; players use the game window (see [Game window](../game-window/requirement.md)), which runs the same engine.

Abbreviations: FR (functional requirement), AC (acceptance criterion), HP (hit points).
All fixtures named below are in this directory. `<path>` in a message is a file path as given on the command line.

## Functional Requirements

### Command
- FR-1: `luabots-sim [--seed <N>] [--layout <FILE>] <LUA_FILE>...` runs one match to its end and prints the report of FR-3. `<N>` is an unsigned 64-bit integer; the default is 0.
- FR-2: The number of Lua files must be 2 to 16. Otherwise stderr is `error: expected 2 to 16 Lua files, got <n>` and the exit code is 2.
- FR-3: The report on stdout has these lines, in this order:
  1. `seed: <N>`
  2. one line `obstacle: x=<x> y=<y> width=<w> height=<h>` per obstacle, in arena order; each number is printed in its shortest decimal form (`40`, `40.5`)
  3. `frames: <n>`, the number of frames simulated
  4. `result: <result>` (FR-41 to FR-43)
  5. one line per robot in ascending ID order: `robot <id>: hp=<hp> x=<x> y=<y> angle=<angle>` for a living robot, with `x`, `y` and `angle` printed with exactly 2 decimals, or `robot <id>: destroyed at frame <f>`, where `<f>` is the index of the frame in which it was destroyed

### Loading robots
- FR-4: Robots get IDs 1, 2, ... in the order of the Lua files on the command line.
- FR-5: Every Lua file is loaded (its top-level code is run) before the match starts, in command-line order. The first file that fails stops the command with the error of FR-6 to FR-9 in the form of contract C-2.
- FR-6: A file that cannot be read gives `error: <path>: cannot read file`.
- FR-7: A file with a Lua syntax error, or whose top-level code raises an error, gives `error: <path>: <message>`, where `<message>` is the first line of the Lua error message.
- FR-8: A file that does not define a global function `update` gives `error: <path>: function 'update' is not defined`.
- FR-9: Top-level code that exceeds a limit of FR-37 or FR-38 gives `error: <path>: instruction limit exceeded` or `error: <path>: memory limit exceeded`.

### Arena
- FR-10: The field is 1920 wide and 1440 high. The origin is the top-left corner, x grows to the right and y grows downward. Angles are radians; 0 points to +x and positive angles turn toward +y (clockwise on screen). A robot's angle is always kept in the range 0 ≤ angle < 2π.
- FR-11: A robot is a circle of radius 24. An obstacle is an axis-aligned rectangle given by its top-left corner, width and height. A bullet is a point.
- FR-12: With `--layout <FILE>`, the arena comes from the file. Each line is `robot <x> <y> <angle>`, `obstacle <x> <y> <width> <height>` or `pack <x> <y>` (FR-74), with decimal numbers separated by spaces or tabs. Blank lines and lines starting with `#` are ignored; leading and trailing whitespace and a carriage return at the end of a line are ignored. The n-th `robot` line gives the start position and angle of robot n. Positions are used as given, without any check for overlaps.
- FR-13: A layout file that cannot be read gives `error: <path>: cannot read file`. Any other line gives `error: <path>:<line number>: invalid layout line` (line numbers start at 1; the first bad line is reported). A robot line count that differs from the number of Lua files gives `error: <path>: expected <n> robot lines, found <m>`. All three follow contract C-2 and are checked before the Lua files are loaded.
- FR-14: Without `--layout`, the arena is generated from the seed: the same seed and the same number of robots always give the same arena.
- FR-15: A generated arena has 5 to 10 obstacles. Each obstacle has integer `x`, `y`, `width` and `height`, with width and height from 40 to 160.
- FR-16: In a generated arena, every obstacle is at least 48 away from each field edge, and the distance between any two obstacles (the shortest distance between their rectangles) is at least 48.
- FR-17: In a generated arena, every robot starts with integer coordinates, with 24 ≤ x ≤ 1896 and 24 ≤ y ≤ 1416, at a distance of at least 24 from every obstacle (measured from the robot's center to the nearest point of the rectangle), and at least 200 from every other robot (center to center).
- FR-18: In a generated arena, every robot's start angle is chosen from the seed, in the range 0 ≤ angle < 2π.

### Frames
- FR-19: A match runs in frames of 0.05 seconds, numbered from 0. Every frame does these steps in order:
  1. Let a health pack appear when one is due (FR-72). Then build the `input` of every living robot from the state at the start of the frame, then call each robot's `update` in ascending ID order.
  2. For each living robot in ascending ID order: turn, turn the turret (FR-50 to FR-52), then move (FR-20 to FR-24). Then the health packs are picked up (FR-75).
  3. For each living robot in ascending ID order: fire the cannon, then the machine gun, then a missile (FR-25 to FR-29, FR-57), then strike (FR-62 to FR-64).
  4. Move every bullet, oldest first, and find what it hits (FR-30 to FR-31). A missile first turns toward its target (FR-58).
  5. Apply all damage of the frame at once, then remove every robot whose HP is 0 or less (FR-32).
  6. Decide whether the match has ended (FR-41 to FR-43).

### Movement
- FR-20: `turn` (−100 to 100) changes the robot's angle by `turn / 100 × π/20` radians in the frame.
- FR-21: `throttle` (0 to 100) sets the forward speed to `throttle` units per second along the robot's angle (after turning), so the robot moves `throttle × 0.05` units in the frame.
- FR-22: The move is applied one axis at a time, x first and then y. The new coordinate is first limited so the robot stays inside the field (24 ≤ x ≤ 1896, 24 ≤ y ≤ 1416). If the robot at the new coordinate would overlap an obstacle (distance from its center to the nearest point of the rectangle is less than 24) or another living robot at its current position (center distance less than 48), that axis keeps its old coordinate. There is no collision damage.
- FR-23: While `boost` is `true` and boost is available, the speed of FR-21 is multiplied by 3 and the boost reserve goes down by 1 per frame. The reserve starts at 100 frames. In every frame in which the robot does not boost, the reserve grows by 0.5, up to 100.
- FR-24: When the reserve reaches 0, boost is unavailable until the reserve is back at 100.

### Turret
- FR-50: Each robot has a turret that carries both weapons. The turret has its own angle on the field, measured as in FR-10 and kept in the range 0 ≤ angle < 2π. It starts equal to the robot's start angle.
- FR-51: The turret's target angle in a frame is the output key `aim` (FR-39): a field angle in degrees, where 0 points to +x and positive angles turn toward +y, as in FR-10. Any finite number is allowed and is taken modulo 360, so `450` and `-270` both mean 90 degrees. When `aim` is missing, is not a Lua number, or is NaN or infinite, the target is the robot's own angle after its turn of that frame, so a robot that never sets `aim` always has its turret pointing straight ahead.
- FR-52: In each frame the turret turns toward its target by the shorter way, at most π/10 radians (18 degrees). When the difference is at most π/10, the turret's angle becomes the target. When the target is exactly opposite (a difference of π), the turret turns toward +y (clockwise on screen). The turret's angle does not change when the robot's body turns.

### Weapons
- FR-25: A weapon fires in a frame when its output key (`cannon` or `machine_gun`) is `true` and the weapon is ready. A new bullet starts at the robot's center (after the move of that frame) and flies along the turret's angle (after the turret's turn of that frame). A request while the weapon is not ready does nothing. Both weapons can fire in the same frame; they do not share timers.

  | | cannon | machine_gun |
  |---|---|---|
  | Damage | 20 | 2 |
  | Bullet speed | 400 per second (20 per frame) | 600 per second (30 per frame) |
  | Fire interval | 100 frames | 5 frames |
  | Magazine | 5 | 40 |
  | Reload | 300 frames | 200 frames |
- FR-26: After a shot in frame f that leaves ammunition in the magazine, the weapon is next ready in frame f + (fire interval).
- FR-27: After the shot in frame f that empties the magazine, the weapon is next ready in frame f + (reload), and the magazine is full again from that frame. Until then its ammunition is 0.
- FR-28: A bullet never hits the robot that fired it.
- FR-29: A bullet can hit every other living robot.

### Shield
- FR-53: The shield of a robot is up in a frame when the output key `shield` of that frame is `true` and the shield is available (FR-71). A request while the shield is not available does nothing: the robot acts as if `shield` were `false`. The `shield` value in `input` (of the robot itself and of an enemy) tells whether the shield was up in the previous frame; it is `false` in frame 0.
- FR-54: In a frame in which its shield is up, a robot fires no weapon and does not strike, as if `cannon`, `machine_gun`, `missile` and `melee` were `false`.
- FR-55: In a frame in which its shield is up, a robot does not boost, as if `boost` were `false`; the frame counts as a frame without boost in FR-23.
- FR-56: A bullet that hits a robot whose shield is up deals no damage when the hit point is on the robot's front: when the angle between the robot's angle (after its turn of that frame) and the direction from the robot's center to the point where the bullet stopped is at most π/3 (60 degrees). The bullet is removed as after any hit. A hit point outside the front deals the full damage.
- FR-69: A shield has a time reserve, which starts at 100 frames, and a strength, which starts at 40. In every frame in which the shield is up, the time reserve goes down by 1; it never goes below 0. Every hit that the shield stops (FR-56) takes the damage of that bullet from the strength, at the moment of the hit; the strength never goes below 0. A hit is stopped in full while the strength is above 0, also when its damage is more than the strength left; a later hit in the same frame is not stopped once the strength is 0.
- FR-70: In every frame in which the shield is not up and is not reloading, the time reserve grows by 0.5, up to 100, and the strength grows by 0.2, up to 40.
- FR-71: When the time reserve or the strength is 0 after frame f, the shield reloads: it is not available in the frames f + 1 to f + 199, and it is available again in frame f + 200, with the time reserve at 100 and the strength at 40. During the reload the two values do not change. At every other time the shield is available.

### Missile
- FR-57: The missile is a third weapon. It fires as in FR-25 to FR-27 with the output key `missile` and these numbers: damage 25, speed 240 per second (12 per frame), fire interval 60 frames, magazine 4, reload 400 frames. It does not share timers with the other weapons. A missile is a bullet: FR-28 to FR-32 hold for it.
- FR-58: In each frame, before it moves, a missile turns toward its target. The target is the nearest living robot other than its owner whose center is at most 400 from the missile (positions after step 2); of two equally near robots the one with the lower ID. The missile's flight direction turns toward the direction from the missile to the target's center by the shorter way, at most π/30 radians (6 degrees) in the frame; when the difference is at most π/30, the direction becomes the direction to the target. When the target is exactly behind (a difference of π), the missile turns toward +y. Its speed stays 240 per second. A missile without a target flies straight on.
- FR-59: A missile also turns in the frame in which it was fired.
- FR-60: A missile that hit nothing in its 60th frame of flight explodes (FR-65) at its position after that frame's move. The frame in which it was fired is its first frame of flight.
- FR-65: An exploding missile is removed, and every living robot, its owner too, whose center is at most 60 from the explosion point takes 10 blast damage, applied in step 5 with the other damage of the frame. A missile explodes when its flight ends by FR-60, when it stops on an obstacle (FR-30; the explosion point is the point where it stopped), and when it is shot down (FR-66). A missile that hits a robot deals only the damage of FR-57 and does not explode; a missile that leaves the field (FR-31) does not explode either, also when that happens in its 60th frame of flight.
- FR-66: A missile can be shot down by a cannon shell, a machine gun bullet or a missile of another robot. While a bullet moves (FR-30), every missile of another owner counts as a circle of radius 8 around that missile's position at that moment, and the bullet stops at the first thing on its segment, such a missile included. If a missile is as near as a robot or an obstacle, the robot or the obstacle counts. A bullet that stops on a missile is removed and deals no damage, and the missile explodes at its own position. When the bullet is itself a missile, it explodes too, at the point where it stopped.
- FR-67: A bullet never stops on a missile of its own owner.
- FR-68: A shield does not reduce blast damage. An explosion does not make other missiles explode.

### Melee
- FR-62: A robot strikes in a frame when the output key `melee` is `true` and the strike is ready. The strike hits every other living robot whose center is at most 80 from the striker's center and for which the angle between the striker's angle and the direction from the striker's center to that robot's center is at most π/3 (60 degrees), with the positions and angles after step 2. Each robot hit takes 30 damage, applied in step 5 with the other damage of the frame. Obstacles do not stop a strike.
- FR-63: After a strike in frame f the strike is next ready in frame f + 40, whether it hit a robot or not. A request while the strike is not ready does nothing.
- FR-64: A shield does not reduce the damage of a strike.

### Health packs
- FR-72: A health pack is due at the start of every frame whose number is a multiple of 200, except frame 0 (frames 200, 400, 600, ...). It appears unless 3 packs are on the field at that moment; then none appears in that frame.
- FR-73: In a generated arena (FR-14), the position of each pack is chosen from the match seed: integer coordinates with 36 ≤ x ≤ 1884 and 36 ≤ y ≤ 1404, at a distance of at least 36 from every obstacle (measured from the pack's position to the nearest point of the rectangle). The same seed and the same number of robots always give the same positions in the same order, whatever the robots do. A generated arena has 17 such positions, one for each frame in which a pack can be due, and the n-th pack that appears uses position n. A pack may appear where a robot or another pack is.
- FR-74: With `--layout`, the packs appear at the positions of the layout's `pack <x> <y>` lines: the n-th pack that appears in the match uses line n, and after the last line the first line is used again. A frame in which no pack appears (FR-72) uses up no line. A layout without `pack` lines gives a match without health packs.
- FR-75: After the moves of step 2, each pack, in the order in which the packs appeared, is picked up by the living robot with the lowest ID whose center is at most 36 from the pack's position. The pack is removed, and the robot's HP grows by 30, up to 100. A robot with 100 HP picks a pack up too. The damage of the frame (step 5) is applied after that.
- FR-76: A pack stays on the field until it is picked up. Bullets and robots pass over it; it stops nothing.

### Bullets
- FR-30: In each frame, including the frame in which it was fired, a bullet travels the straight segment from its position to its position plus one frame of velocity. It stops at the first thing on that segment: a living robot other than its owner (the segment touches the robot's circle, at the robot's position after step 2) or an obstacle (the segment touches the rectangle). If a robot and an obstacle are equally near, the obstacle counts. A bullet that hits a robot deals its damage; a bullet that hits anything is removed. Obstacles are never damaged.
- FR-31: A bullet that hit nothing and whose new position is outside the field (x < 0, x > 1920, y < 0 or y > 1440) is removed.
- FR-32: A robot starts with 100 HP. A robot whose HP is 0 or less after the damage of a frame is destroyed in that frame: it is removed, its `update` is never called again, and its bullets keep flying.

### Lua script
- FR-33: A robot's script runs as Lua 5.4 in its own Lua state. The basic functions and the `math`, `string`, `table`, `coroutine` and `utf8` libraries are available, except `load`, `loadfile`, `dofile`, `collectgarbage`, `setmetatable`, `getmetatable`, `pcall` and `xpcall`, which are `nil`. `print` is the function of FR-48. `io`, `os`, `require`, `package` and `debug` are `nil`.
- FR-34: Global variables of a script keep their values from frame to frame.
- FR-35: The sequence of `math.random` in a script is determined by the match seed and the robot's ID. The same Lua files, seed and arena always give the same report and the same stderr.
- FR-36: When `update` raises an error, the robot does nothing in that frame (as if it returned an empty table) and the match continues. For the first such error of each robot, stderr gets the line `robot <id>: frame <n>: <message>`, where `<message>` is the first line of the Lua error message. Later errors of the same robot print nothing. The exit code is not affected.
- FR-37: One call of `update` may run at most 1,000,000 Lua VM (virtual machine) instructions, counted in steps of 1,000. Exceeding it counts as an error of FR-36 with the message `instruction limit exceeded`.
- FR-38: A robot's Lua state may use at most 16 MiB of memory. Exceeding it counts as an error of FR-36 with the message `memory limit exceeded`.
- FR-48: `print(...)` writes one line to stderr: `robot <id>: <text>`, where `<text>` is the arguments, each turned to text as `tostring` does, joined with single tab characters and cut before its first line feed. It works in top-level code and in `update`. It is not an error of FR-36, and every call writes its line.
- FR-49: The limits of FR-37 and FR-38 also count what runs inside a coroutine. `coroutine.resume` returns a limit error instead of raising it, but the instruction count is not reset, so a script that goes on after that is stopped again within the next 1,000 instructions and the call of `update` ends with the error of FR-37. Each call of `coroutine.create` or `coroutine.wrap` counts as 1,000 instructions, so a script cannot run uncounted code in many short coroutines.

### Output of `update`
- FR-39: `update` returns a table with the optional keys `cannon`, `machine_gun`, `missile`, `melee`, `shield`, `boost` (booleans, default `false`), `throttle` and `turn` (numbers, default 0), and `aim` (FR-51). A boolean key counts as `true` only when its value is the boolean `true`. A number key with a value that is not a Lua number, or is NaN (not a number), counts as 0. `throttle` is limited to 0 to 100 and `turn` to −100 to 100. A return value that is not a table counts as an empty table.

### Input of `update`
- FR-40: `update(input)` receives a new table every frame; changing it has no effect on the match. Its content:

  | Key | Content |
  |---|---|
  | `frame` | index of the current frame (integer) |
  | `field` | `{ width = 1920, height = 1440 }` |
  | `view_radius` | `400` |
  | `self` | the robot itself: `id`, `x`, `y`, `vx`, `vy`, `angle`, `turret`, `hp`, `boost_left` (the boost reserve in frames), `cannon`, `machine_gun` and `missile` (each `{ ammo = <shots left>, wait = <frames until ready> }`, where `wait` is 0 when the weapon is ready in this frame), `melee` (`{ wait = <frames until the next strike is ready> }`, FR-63), `shield` (boolean, FR-53), `shield_time` (the time reserve in frames), `shield_strength` (the strength) and `shield_wait` (frames until the shield is available, 0 when it is available in this frame; FR-69 to FR-71) |
  | `enemies` | array of the other living robots in view, in ascending ID order; each has `id`, `x`, `y`, `vx`, `vy`, `angle`, `turret`, `hp`, `shield` (boolean, FR-53) |
  | `obstacles` | array of the obstacles in view, in arena order; each has `x`, `y`, `width`, `height` |
  | `packs` | array of the health packs in view (the pack's position is at most 400 from the robot's center), in the order in which they appeared; each has `x`, `y` |
  | `bullets` | array of the bullets in view, oldest first, including the robot's own; each has `x`, `y`, `vx`, `vy`, `type` (`"cannon"`, `"machine_gun"` or `"missile"`) and `owner` (ID of the robot that fired it) |

  `id`, `hp`, `ammo`, `wait`, `shield_wait`, `frame` and `owner` are integers.
  `angle` is the robot's angle in radians. `turret` is the turret's angle (FR-50) in degrees, 0 ≤ `turret` < 360, the unit of `aim`.
  `vx` and `vy` of a robot are its position change in the previous frame divided by 0.05 (0 in frame 0). `vx` and `vy` of a bullet are its velocity in units per second.
- FR-44: An enemy is in view when the distance between the two robot centers is at most 400.
- FR-45: An obstacle is in view when the distance from the robot's center to the nearest point of the rectangle is at most 400.
- FR-46: A bullet is in view when its distance from the robot's center is at most 400.

### Result
- FR-41: When exactly one robot is alive after step 5 of a frame, the match ends with `result: win <id>`.
- FR-42: When no robot is alive after step 5 of a frame, the match ends with `result: no survivors`.
- FR-43: When 3600 frames have been simulated and two or more robots are alive, the match ends. If one living robot has more HP than every other, the result is `result: win <id>`. Otherwise it is `result: draw <ids>`, with the IDs of the living robots that share the highest HP, ascending and separated by single spaces.

### Sample bots
- FR-47: The repository has sample bots `bots/hunter.lua`, `bots/patrol.lua` and `bots/sitting-duck.lua` that load and run a match without any error. `hunter.lua` aims its turret at the nearest enemy in view with `aim` and fires when the turret points at it.

## Acceptance Criteria
Unless an AC says otherwise: the command is `luabots-sim --layout <layout> <Lua files in the given order>`, the exit code is 0, and stderr is empty.
"The idle report" means this stdout:
```text
seed: 0
frames: 3600
result: draw 1 2
robot 1: hp=100 x=100.00 y=300.00 angle=0.00
robot 2: hp=100 x=500.00 y=300.00 angle=0.00
```

### Command and loading
- AC-1 (FR-1, FR-3, FR-4, FR-12, FR-43): Given `duel.layout`, `idle.lua`, `idle.lua`, then stdout is the idle report.
- AC-2 (FR-2): When `luabots-sim idle.lua`, then stdout is empty, stderr is `error: expected 2 to 16 Lua files, got 1` and the exit code is 2.
- AC-3 (FR-2): When `luabots-sim` is given `idle.lua` seventeen times, then stdout is empty, stderr is `error: expected 2 to 16 Lua files, got 17` and the exit code is 2.
- AC-74 (FR-2, FR-17): When `luabots-sim --seed 1` is run with `idle.lua` sixteen times, then stdout has 16 `robot` lines, stderr is empty and the exit code is 0.
- AC-4 (FR-1): When `luabots-sim --seed abc idle.lua idle.lua`, then stdout is empty and the exit code is 2.
- AC-5 (FR-5, FR-6): Given `duel.layout`, `idle.lua`, `missing.lua` (which does not exist), then stdout is empty, stderr is `error: <path of missing.lua>: cannot read file` and the exit code is 1.
- AC-6 (FR-7): Given `duel.layout`, `idle.lua`, `syntax-error.lua`, then stdout is empty, stderr is a single line that starts with `error: <path of syntax-error.lua>: ` and the exit code is 1.
- AC-7 (FR-7): Given `duel.layout`, `top-level-error.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of top-level-error.lua>: bad` and the exit code is 1.
- AC-8 (FR-8): Given `duel.layout`, `no-update.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of no-update.lua>: function 'update' is not defined` and the exit code is 1.
- AC-9 (FR-9): Given `duel.layout`, `top-level-loop.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of top-level-loop.lua>: instruction limit exceeded` and the exit code is 1.
- AC-10 (FR-5): Given `duel.layout`, `no-update.lua`, `missing.lua`, then stderr is `error: <path of no-update.lua>: function 'update' is not defined` and the exit code is 1.

### Arena
- AC-11 (FR-12): Given `commented.layout`, `idle.lua`, `idle.lua`, then stdout is the idle report.
- AC-12 (FR-13): Given `bad-line.layout`, `idle.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of bad-line.layout>:2: invalid layout line` and the exit code is 1.
- AC-13 (FR-13): Given `duel.layout` and `idle.lua` three times, then stdout is empty, stderr is `error: <path of duel.layout>: expected 3 robot lines, found 2` and the exit code is 1.
- AC-14 (FR-13): Given `missing.layout` (which does not exist), `idle.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of missing.layout>: cannot read file` and the exit code is 1.
- AC-15 (FR-13): Given `bad-line.layout`, `missing.lua`, `idle.lua`, then stderr is `error: <path of bad-line.layout>:2: invalid layout line` and the exit code is 1.
- AC-16 (FR-3, FR-11): Given `blocked-shot.layout`, `idle.lua`, `idle.lua`, then stdout is the idle report with the line `obstacle: x=280 y=250 width=40 height=100` inserted after the `seed: 0` line.
- AC-17 (FR-14): When `luabots-sim --seed 3 idle.lua idle.lua idle.lua idle.lua` is run twice, then both runs give the same stdout, and its first line is `seed: 3`.
- AC-18 (FR-14): When `luabots-sim --seed 1 idle.lua idle.lua` and `luabots-sim --seed 2 idle.lua idle.lua` are run, then their `obstacle:` lines differ.
- AC-19 (FR-15): For each seed from 1 to 5, when `luabots-sim --seed <seed>` is run with `idle.lua` eight times, then stdout has 5 to 10 `obstacle:` lines, every number in them is an integer, and every width and height is from 40 to 160.
- AC-20 (FR-16): For the runs of AC-19, every obstacle has x ≥ 48, y ≥ 48, x + width ≤ 1872 and y + height ≤ 1392, and the distance between any two obstacles is at least 48.
- AC-21 (FR-17): For the runs of AC-19, stdout has 8 `robot` lines with `hp=100`, every x and y ends in `.00`, 24 ≤ x ≤ 1896, 24 ≤ y ≤ 1416, every robot is at least 24 from every obstacle and at least 200 from every other robot.
- AC-22 (FR-18): When `luabots-sim --seed 1 angle-probe.lua idle.lua`, then stderr is one line `robot 1: frame 0: <a>`, where `<a>` is a decimal number with 0 ≤ a ≤ 6.2832.

### Movement
- AC-23 (FR-19, FR-21): Given `duel.layout`, `half-speed-20.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=150.00 y=300.00 angle=0.00`.
- AC-24 (FR-10, FR-20): Given `duel.layout`, `turn-then-step.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=100.00 y=305.00 angle=1.57`.
- AC-25 (FR-22): Given `wall.layout`, `drive.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=1896.00 y=300.00 angle=0.00`.
- AC-26 (FR-22): Given `bump-robot.layout`, `drive.lua`, `idle.lua`, then the robot lines are `robot 1: hp=100 x=150.00 y=300.00 angle=0.00` and `robot 2: hp=100 x=200.00 y=300.00 angle=0.00`.
- AC-27 (FR-22): Given `bump-obstacle.layout`, `drive.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=175.00 y=300.00 angle=0.00`.
- AC-28 (FR-22): Given `slide.layout`, `drive-10.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=173.54 y=335.36 angle=0.79`.
- AC-29 (FR-23, FR-24): Given `duel.layout`, `boost.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=260.00 y=300.00 angle=0.00`.
- AC-30 (FR-23): Given `duel.layout`, `boost-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 20: 95.0`.

### Weapons and bullets
- AC-31 (FR-25, FR-30, FR-43): Given `duel.layout`, `cannon-once.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 3600
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: hp=80 x=500.00 y=300.00 angle=0.00
  ```
- AC-32 (FR-25): Given `duel.layout`, `both-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=78 x=500.00 y=300.00 angle=0.00`.
- AC-33 (FR-26): Given `duel.layout`, `cannon-150.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=60 x=500.00 y=300.00 angle=0.00`.
- AC-34 (FR-26): Given `duel.layout`, `mg-50.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=80 x=500.00 y=300.00 angle=0.00`.
- AC-35 (FR-27, FR-29, FR-32, FR-41): Given `three-in-line.layout`, `cannon-always.lua`, `idle.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 1121
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: destroyed at frame 418
  robot 3: destroyed at frame 1120
  ```
- AC-36 (FR-27, FR-41): Given `duel.layout`, `mg-always.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 453
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: destroyed at frame 452
  ```
- AC-37 (FR-26, FR-40): Given `duel.layout`, `cannon-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 4 99`.
- AC-38 (FR-27, FR-40): Given `far.layout`, `mg-reload-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 395: 0 199 40 0` (ammunition and wait seen in frame 196, then in frame 395).
- AC-39 (FR-30): Given `blocked-shot.layout`, `cannon-once.lua`, `idle.lua`, then the `result` line is `result: draw 1 2`.
- AC-40 (FR-28, FR-42): Given `face-off.layout`, `cannon-always.lua`, `cannon-always.lua`, then stdout is:
  ```text
  seed: 0
  frames: 419
  result: no survivors
  robot 1: destroyed at frame 418
  robot 2: destroyed at frame 418
  ```
- AC-41 (FR-31, FR-46): Given `near-wall.layout`, `bullet-count-5.lua`, `idle.lua`, then stderr is `robot 1: frame 5: 0 1 1 1 1 0`.

### Lua script
- AC-42 (FR-33): Given `duel.layout`, `sandbox-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 0: nil nil nil nil nil table table nil nil nil function nil nil nil nil nil table table table` (the types of `io`, `os`, `require`, `package`, `debug`, `coroutine`, `utf8`, `load`, `loadfile`, `dofile`, `print`, `collectgarbage`, `setmetatable`, `getmetatable`, `pcall`, `xpcall`, `math`, `string`, `table`).
- AC-43 (FR-34): Given `duel.layout`, `counter.lua`, `counter.lua`, then stderr is the two lines `robot 1: frame 2: 3` and `robot 2: frame 2: 3`.
- AC-44 (FR-35): When `luabots-sim --seed 7 random-walk.lua random-walk.lua random-walk.lua` is run twice, then both runs give the same stdout.
- AC-45 (FR-36): Given `duel.layout`, `error-always.lua`, `idle.lua`, then stdout is the idle report and stderr is the single line `robot 1: frame 0: boom`.
- AC-46 (FR-37): Given `duel.layout`, `loop-once.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 0: instruction limit exceeded`.
- AC-61: (removed)
- AC-47 (FR-38): Given `duel.layout`, `memory-once.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 0: memory limit exceeded`.
- AC-48 (FR-39): Given `duel.layout`, `clamp.lua`, `idle.lua`, then the `robot 1` line is `robot 1: hp=100 x=104.94 y=299.22 angle=6.13`.
- AC-49 (FR-39): Given `duel.layout`, `wrong-types.lua`, `idle.lua`, then stdout is the idle report.
- AC-50 (FR-39): Given `duel.layout`, `not-a-table.lua`, `idle.lua`, then stdout is the idle report.
- AC-51 (FR-40): Given `duel.layout`, `mutate.lua`, `idle.lua`, then stdout is the idle report.
- AC-52 (FR-40): Given `duel.layout`, `self-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 0: 1 100.00 300.00 0.00 0.00 0.00 100 100.0 5 0 40 0`.
- AC-53 (FR-40): Given `duel.layout`, `top-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 3: 3 1920 1440 400`.
- AC-54 (FR-40, FR-44): Given `duel.layout`, `enemy-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 2 500.00 300.00 0.00 0.00 0.00 100`.
- AC-55 (FR-44): Given `far.layout`, `enemy-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: none`.
- AC-56 (FR-40): Given `approach.layout`, `enemy-probe.lua`, `drive.lua`, then stderr is `robot 1: frame 1: 2 305.00 300.00 100.00 0.00 0.00 100`.
- AC-57 (FR-45): Given `obstacle-view.layout`, `obstacle-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 0: 1 500 250 40 100`.
- AC-58 (FR-40): Given `duel.layout`, `bullet-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 1 120.00 300.00 400.00 0.00 cannon 1`.
- AC-59 (FR-46): Given `bullet-view.layout`, `cannon-once.lua`, `bullet-count-2.lua`, then stderr is `robot 2: frame 2: 0 0 1`.
- AC-62 (FR-48): Given `duel.layout`, `print.lua`, `idle.lua`, then stdout is the idle report and stderr is the four lines `robot 1: loaded`, `robot 1: hello`, `robot 1: 1<TAB>nil<TAB>true` (`<TAB>` is one tab character) and `robot 1: first`.
- AC-63 (FR-33, FR-49): Given `duel.layout`, `coroutine-loop.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 0: instruction limit exceeded`.
- AC-64 (FR-49): Given `duel.layout`, `coroutine-catch.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 0: instruction limit exceeded`.
- AC-65 (FR-49): Given `duel.layout`, `coroutine-memory.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 0: memory limit exceeded`.
- AC-66 (FR-33): Given `duel.layout`, `stdlib-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 0: 3 2`.

### Turret
- AC-67 (FR-50, FR-51, FR-52): Given `duel.layout`, `turret-probe.lua`, `idle.lua`, then stdout is the idle report and stderr is `robot 1: frame 6: 18.00 36.00 54.00 72.00 90.00 90.00`.
- AC-68 (FR-51, FR-52): Given `duel.layout`, `aim-left-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 5: 342.00 270.00`.
- AC-69 (FR-52): Given `duel.layout`, `aim-180-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 18.00`.
- AC-70 (FR-51): Given `duel.layout`, `turret-follow-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 10: 1.57 90.00`. The same stderr is given with `aim-nan-probe.lua` in place of `turret-follow-probe.lua`.
- AC-71 (FR-52): Given `duel.layout`, `aim-hold-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 10: 1.57 0.00`.
- AC-72 (FR-25, FR-51): Given `below.layout`, `aim-shot.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 3600
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: hp=80 x=100.00 y=700.00 angle=0.00
  ```
- AC-73 (FR-40): Given `duel.layout`, `enemy-turret-probe.lua`, `aim-90.lua`, then stderr is `robot 1: frame 6: 90.00`.

### Sample bots
- AC-60 (FR-47): When `luabots-sim --seed 1 bots/hunter.lua bots/patrol.lua bots/sitting-duck.lua` (paths from the repository root), then the exit code is 0, stderr is empty and the first line of stdout is `seed: 1`.
- AC-75 (FR-53, FR-56): Given `face-off.layout`, `cannon-once.lua`, `shield-always.lua`, then the `result` line is `result: draw 1 2` and the `robot 2` line is `robot 2: hp=100 x=500.00 y=300.00 angle=3.14`.
- AC-76 (FR-56): Given `duel.layout`, `cannon-once.lua`, `shield-always.lua`, then the `robot 2` line is `robot 2: hp=80 x=500.00 y=300.00 angle=0.00`.
- AC-77 (FR-54): Given `bump-robot.layout`, `shield-attack.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=100 x=200.00 y=300.00 angle=0.00` and stderr is `robot 1: frame 5: 5 0 40 0 4 0 0`.
- AC-78 (FR-55): Given `duel.layout`, `shield-boost-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 20: 200.00 100.0`.
- AC-79 (FR-53): Given `duel.layout`, `shield-probe.lua`, `shield-always.lua`, then stderr is `robot 1: frame 2: false false true true` (the robot's own shield and the enemy's shield seen in frame 0, then both seen in frame 2).
- AC-80 (FR-56): The front function gives, for a robot at (0, 0) with angle 0: front for the hit points (24, 0) and (17, 17), not front for (0, 24), (0, −24) and (−24, 0); for a robot at (0, 0) with angle π/2: front for (0, 24), not front for (24, 0) (unit test).
- AC-81 (FR-57): Given `duel.layout`, `missile-once.lua`, `idle.lua`, then the `result` line is `result: win 1` and the `robot 2` line is `robot 2: hp=75 x=500.00 y=300.00 angle=0.00`.
- AC-82 (FR-57): Given `duel.layout`, `missile-always.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 212
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: destroyed at frame 211
  ```
- AC-83 (FR-57, FR-40): Given `duel.layout`, `missile-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 3 59 1 112.00 300.00 240.00 0.00 missile 1` (ammunition and wait of the missile weapon, then the number of bullets in view and the x, y, vx, vy, type and owner of the first).
- AC-84 (FR-58, FR-59): Given `homing.layout`, `missile-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=75 x=300.00 y=500.00 angle=0.00`. Given `homing.layout`, `cannon-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=100 x=300.00 y=500.00 angle=0.00`.
- AC-85 (FR-56, FR-57): Given `face-off.layout`, `missile-once.lua`, `shield-always.lua`, then the `robot 2` line is `robot 2: hp=100 x=500.00 y=300.00 angle=3.14`.
- AC-86 (FR-60, FR-65): Given `orbit.layout`, `missile-life-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 60: 1 0` (the number of bullets in view in frame 59, then in frame 60), the `robot 1` line is `robot 1: hp=90 x=400.00 y=300.00 angle=0.00` (the missile has flown a full circle and explodes on its owner) and the `robot 2` line is `robot 2: hp=100 x=400.00 y=400.00 angle=0.00`.
- AC-87 (FR-58): The missile-turn function gives, for a missile flying along angle 0: the new angle π/30 for a target direction of π/2, −π/30 for −π/2, π/60 for π/60, and π/30 for π, each to 6 decimals (unit test).
- AC-88 (FR-62): Given `melee.layout`, `melee-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=70 x=170.00 y=300.00 angle=0.00`.
- AC-89 (FR-62, FR-63): Given `melee.layout`, `melee-always.lua`, `idle.lua`, then stdout is:
  ```text
  seed: 0
  frames: 121
  result: win 1
  robot 1: hp=100 x=100.00 y=300.00 angle=0.00
  robot 2: destroyed at frame 120
  ```
- AC-90 (FR-62): Given `duel.layout`, `melee-always.lua`, `idle.lua`, then stdout is the idle report. Given `melee.layout`, `idle.lua`, `melee-always.lua`, then the `robot 1` line is `robot 1: hp=100 x=100.00 y=300.00 angle=0.00`.
- AC-91 (FR-63, FR-40): Given `duel.layout`, `melee-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 1: 0 39` (the wait of the strike seen in frame 0, then in frame 1).
- AC-92 (FR-64): Given `melee-face.layout`, `melee-once.lua`, `shield-always.lua`, then the `robot 2` line is `robot 2: hp=70 x=170.00 y=300.00 angle=3.14`.
- AC-93 (FR-39): Given `melee.layout`, `truthy-keys.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=100 x=170.00 y=300.00 angle=0.00`.
- AC-94 (FR-65): Given `blast.layout`, `missile-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=90 x=250.00 y=300.00 angle=0.00`. Given `blast.layout`, `cannon-once.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=100 x=250.00 y=300.00 angle=0.00`.
- AC-95 (FR-68): Given `blast.layout`, `missile-once.lua`, `shield-always.lua`, then the `robot 2` line is `robot 2: hp=90 x=250.00 y=300.00 angle=0.00`.
- AC-96 (FR-66): Given `face-off.layout`, `missile-once.lua`, `cannon-once.lua`, then the `result` line is `result: draw 1 2`, the `robot 1` line is `robot 1: hp=100 x=100.00 y=300.00 angle=0.00` and the `robot 2` line is `robot 2: hp=100 x=500.00 y=300.00 angle=3.14`.
- AC-97 (FR-66): Given `face-off.layout`, `missile-once.lua`, `missile-once.lua`, then the `result` line is `result: draw 1 2`, the `robot 1` line is `robot 1: hp=100 x=100.00 y=300.00 angle=0.00` and the `robot 2` line is `robot 2: hp=100 x=500.00 y=300.00 angle=3.14`.
- AC-98 (FR-67): Given `duel.layout`, `missile-then-mg.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=73 x=500.00 y=300.00 angle=0.00`.
- AC-99 (FR-65): The blast function gives, for an explosion at (0, 0): damage 10 for robots with their centers at (60, 0), (0, −60) and (0, 0), and no damage for a robot at (60.01, 0) or a destroyed robot at (10, 0) (unit test).
- AC-100 (FR-69, FR-71): Given `duel.layout`, `shield-time-probe.lua`, `idle.lua`, then stderr is the four lines `robot 1: 100 true 0.0 40.0 199`, `robot 1: 101 false 0.0 40.0 198`, `robot 1: 299 false 100.0 40.0 0` and `robot 1: 300 true 99.0 40.0 0` (the frame, then `shield`, `shield_time`, `shield_strength` and `shield_wait` of the robot itself).
- AC-101 (FR-53, FR-54): Given `duel.layout`, `shield-then-fire.lua`, `idle.lua`, then the `robot 2` line is `robot 2: hp=60 x=500.00 y=300.00 angle=0.00` (the cannon fires in frames 100 and 200, while the shield reloads).
- AC-102 (FR-69, FR-71): Given `face-off.layout`, `shield-breaker.lua`, `shield-always.lua`, then the `robot 2` line is `robot 2: hp=98 x=500.00 y=300.00 angle=3.14` (the shell and the missile are stopped, the strength is 0 after the missile, and the machine gun bullet hits during the reload).
- AC-103 (FR-70): Given `duel.layout`, `shield-recover-probe.lua`, `idle.lua`, then stderr is the two lines `robot 1: 50.0` and `robot 1: 70.0` (the time reserve in frame 50 and in frame 90).
- AC-104 (FR-69, FR-70): Given `face-off.layout`, `cannon-once.lua`, `shield-strength-probe.lua`, then stderr is the two lines `robot 2: 20.0` and `robot 2: 30.0` (the strength in frame 20 and in frame 70) and the `robot 2` line is `robot 2: hp=100 x=500.00 y=300.00 angle=3.14`.
- AC-105 (FR-40): Given `duel.layout`, `shield-self-probe.lua`, `idle.lua`, then stderr is `robot 1: frame 0: 100.0 40.0 0`.
- AC-106 (FR-72, FR-74, FR-75): Given `pack.layout`, `pack-runner.lua`, `cannon-150.lua`, then stderr is `robot 1: 90` (the robot's HP in frame 213, after two shells and one pack) and the `robot 1` line is `robot 1: hp=100 x=165.00 y=300.00 angle=0.00`.
- AC-107 (FR-72, FR-74, FR-40): Given `packs.layout`, `pack-probe.lua`, `idle.lua`, then stderr is the five lines `robot 1: 199 0`, `robot 1: 200 1 300 100`, `robot 1: 400 2 300 200`, `robot 1: 600 3 300 400` and `robot 1: 800 3 300 400` (the frame, the number of packs in view and the position of the last of them).
- AC-108 (FR-13, FR-74): Given `bad-pack.layout`, `idle.lua`, `idle.lua`, then stdout is empty, stderr is `error: <path of bad-pack.layout>:3: invalid layout line` and the exit code is 1.
- AC-109 (FR-73): For each seed from 1 to 20 and 2 robots, the first 3 pack positions of the generated arena have integer coordinates with 36 ≤ x ≤ 1884 and 36 ≤ y ≤ 1404 and are at least 36 from every obstacle of that arena; asking twice gives the same positions; and the positions of seed 1 differ from those of seed 2 (unit test).
- AC-110 (FR-75): The pick-up function gives, for a pack at (200, 300): robot 2 when robot 2 is at (236, 300) and robot 3 at (200, 300); no robot when the only robot is at (236.01, 300); no robot when the only robot in reach is destroyed. A robot with 80 HP that picks a pack up has 100 HP, and one with 60 HP has 90 (unit test).

## Out of Scope
- A window or any graphics (see [Game window](../game-window/requirement.md)).
- Replacing a robot's code during a match.
- Teams: every robot is hostile to every other robot.
- Checking a layout file for overlapping robots or obstacles.
- Damage from collisions, and destructible obstacles.
- Health packs that disappear after a time, and packs in the report of FR-3.
- Reloading a magazine before it is empty.
- Choosing a missile's target, and blast damage around a missile that hits a robot.
- Reloading a shield before its time reserve or its strength is used up.
- Moving backward.
- Limiting real time: the limits count Lua instructions and memory, so a script can still stall a match with slow library calls, such as a pathological `string.find` pattern or huge `string.rep` results in a loop.
- Line of sight: obstacles do not hide anything that is in view.
- The `io`, `os`, `package` and `debug` libraries, and catching errors with `pcall`.
