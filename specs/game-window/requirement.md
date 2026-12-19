---
type: Requirement
title: Game window
description: The game the player runs, with a Welcome Page, the code editor and live matches against the built-in robots in a window.
status: stable
generated: { by: claude-code/claude-opus-5-5, at: "2026-12-19T14:05:08Z" }
---

# Game window

## Summary
The `luabots` binary is the game the player runs.
It opens a window with a Welcome Page, then the code editor, and shows each match live at 20 frames per second.
In a match the player's robot fights fifteen built-in robots.
The match itself follows every rule of [Battle](../battle/requirement.md); this feature adds no game rule.

Abbreviations: FR (functional requirement), AC (acceptance criterion), HP (hit points), ID (identifier).
`<path>` in a message is a file path as given on the command line. Fixtures named below are in `specs/battle/`.

## Functional Requirements

### Command
- FR-1: `luabots [--seed <N>]` opens the game window. It takes no file arguments: any other argument is a wrong argument (contract C-3).
- FR-2: (removed)
- FR-3: (removed)
- FR-4: Without `--seed`, the seed is chosen from the system clock. `<N>` is an unsigned 64-bit integer.
- FR-5: Before the window opens, stdout gets the line `seed: <N>`.
- FR-6: Every match of one run has sixteen robots and uses the arena generated from the seed for sixteen robots as in Battle FR-14 to FR-18, so every match of a run starts the same.
- FR-7: A robot's runtime errors and its `print` output are written to stderr as in Battle FR-36 and FR-48.

### Window
- FR-8: The window has the title `LuaBots`, starts at 2440 × 1440 and can be resized.
- FR-9: The Match screen has a side panel to the left of the field, 520 field units wide and as high as the field. Panel and field together are 2440 × 1440 field units. They are drawn with one scale factor for both axes, the largest at which both fit in the window: `min(window width / 2440, window height / 1440)`, and are centered in the window together. The field's left edge is the panel's right edge.
- FR-10: The match advances one frame for every 0.05 seconds of real time, whatever the drawing rate is.
- FR-11: When the match has ended, the final state stays on screen until the Code editor opens (FR-27, FR-66, FR-67).

### Drawing
- FR-12: The field is covered with the floor sprite `floor.png` (the worn concrete of a battlefield), repeated every 64 field units. Each obstacle is covered with `hill.png` (a concrete bunker block) when its width and its height are both at least 96, and with `rock.png` (a steel armour plate) otherwise. The sprite is repeated every 32 field units from the obstacle's top-left corner and cut at its right and bottom edges, with a dark outline.
- FR-13: Each living robot is drawn as two 48 × 48 sprites (256 × 256 pictures), both centered on the robot: first the hull, one picture of its file (FR-49), rotated to the robot's angle, then the turret with its gun barrel, rotated to the turret's angle (Battle FR-50). The robot is the armoured walking robot of the Welcome Page (FR-25) seen from above: the hull picture shows its two legs and its engine block with two thrusters, and the turret picture its wedge-shaped body with a glowing visor, the two shoulders with a gun on each arm, a missile pod, and the long cannon on the center line, whose barrel is the gun barrel. Both pictures face right at angle 0. The player's robot uses `robot-player.png` and `turret-player.png` (blue and white armour with a light blue visor) and every enemy uses `robot-enemy.png` and `turret-enemy.png` (dark grey and red armour with a red visor).
- FR-49: The legs of a robot walk while it moves. Each hull file is a row of eight square pictures (2048 × 256), the steps of one walking cycle: in picture 0 both legs are level, in pictures 1 to 3 the upper leg of the picture is ahead of the other, picture 4 is like picture 0, and in pictures 5 to 7 the lower leg is ahead. The hull is drawn with picture `floor(d / 6) mod 8`, where `d` is the distance the robot has walked in this match: the sum, over all simulated frames, of the straight distance between its center before and after the frame. So the legs of a robot that does not move stand still, and they move faster with boost. Turning on the spot does not move the legs.
- FR-14: Each living robot has its ID drawn beside it and a bar above it whose filled part is `hp / 100` of its length. When the bar above the robot would be outside the field, it is drawn below the robot instead.
- FR-15: Each bullet is drawn as a sprite centered on it and rotated to its flight direction, the angle `atan2(vy, vx)` of its velocity: `shell.png` (a steel shell with a glowing trail behind it) at 24 × 24 for the cannon, `round.png` (a thin yellow tracer streak) at 12 × 12 for the machine gun, `missile.png` (a white missile with a red tip, fins and an exhaust flame) at 24 × 24 for the missile (Battle FR-57). The pictures are square and point right.
- FR-16: When a robot is destroyed, an explosion (a circle that grows from radius 24 to radius 72) is drawn at its last position for the next 10 match frames. It is drawn with `explosion.png`, a row of five square pictures, as a square whose side is twice the radius. Picture `floor((radius − 24) × 5 / 48)` (0 to 4, never more than 4) is used. When the match ends during those frames, the explosion still finishes at the same speed (one step per 0.05 seconds) and then disappears.

### Texts
- FR-17: The top-left corner of the side panel shows the time left as `<m>:<ss>`, in a text 36 field units high. The bottom-left corner of the side panel shows `seed <N>` in a text 20 field units high, so that the longest seed (20 digits) stays inside the panel. The time left is `ceil((3600 − frames simulated) / 20)` seconds, so it starts at `3:00` and ends at `0:00`.
- FR-18: (removed; replaced by the status cards of FR-30 to FR-36)
- FR-19: A banner in the middle of the field, in a text 96 field units high, shows the player's outcome:

  | Situation | Banner |
  |---|---|
  | Match running, player's robot alive | none |
  | Player's robot destroyed (match running or ended) | `GAME OVER` |
  | Match ended with `win 1` | `YOU WIN` |
  | Match ended with a win of another robot | `GAME OVER` |
  | Match ended with a draw that includes robot 1 | `DRAW` |
  | Match ended with a draw that does not include robot 1 | `GAME OVER` |
  | Match ended with no survivors | `GAME OVER` |
- FR-21: The layers are drawn in this order, bottom to top: floor, obstacles, view circles (FR-37), the side panel with its cards and the text of FR-17, the banner of FR-19, health packs (FR-63), boost flames (FR-41), robots, shields (FR-50), muzzle flashes (FR-39), strikes (FR-51), explosions, bullets, impacts (FR-40), the question and the button of FR-65. So the banner hides no robot, effect or bullet. The cards and the text of FR-17 are in the side panel and never cover the field.
- FR-22: Sprites are PNG files in `assets/`. They are built into the binary, so the game runs from any directory. They are scaled with smoothing (a linear filter), so no single pixels are visible. For that, each picture is also kept in three smaller levels made when the game starts: level 1 has half the width and height of the file (level 0), level 2 a quarter and level 3 an eighth. One pixel of a level is the average of the 2 × 2 pixels of the level before, where a pixel counts with the weight of its opacity; its opacity is the plain average. A sprite is drawn from the highest level whose picture is still at least as wide, in pixels, as the sprite is on screen, and from level 0 when no level is.
- FR-23: Each text is drawn with a dark shadow, one pixel down and right, so that it can be read on the floor.
- FR-20: After the player's robot is destroyed, the match keeps running and stays on screen until the Code editor opens (FR-27, FR-66, FR-67).
- FR-65: While a banner of FR-19 is shown, the question `Back to Code Edit?` and a button `OK (<n>)` are shown below it, both centered horizontally in the field: the question in a text 48 field units high with its center 120 field units below the middle of the field, the button (FR-45) with a text 42 field units high and its center 230 field units below the middle of the field. They are drawn above every layer of FR-21. `<n>` is the number of seconds left: `30 − floor(t)`, where `t` is the time in seconds since the banner first appeared in this match. The time runs on whether the match is still running or has ended.
- FR-66: Clicking the button `OK (<n>)`, or pressing Enter while it is shown, opens the Code editor at once.
- FR-67: When `t` reaches 30, the Code editor opens. The Code editor then is as after Escape (FR-27).

### Screens
- FR-24: The window shows one of three screens: the Welcome Page, the Code editor or the Match. It starts with the Welcome Page.
- FR-25: The Welcome Page shows the picture `welcome.png` (1920 × 1440) as its background, drawn with one scale factor at the largest size that fits in the window, centered. Over the picture are the title `LuaBots`, centered in its upper third, and a button `Start Game`, centered horizontally at three quarters of the picture's height.
- FR-26: Clicking `Start Game`, or pressing Enter on the Welcome Page, opens the Code editor.
- FR-27: Pressing Escape during a match, running or ended, opens the Code editor. Pressing Escape on the Welcome Page or in the Code editor ends the command. Closing the window ends the command on every screen. The exit code is 0.
- FR-28: (removed; the Code editor screen is specified in [Code editor](../code-editor/requirement.md))
- FR-29: A match has the player's robot (ID 1, file name `player.lua`) and fifteen enemies (IDs 2 to 16) whose Lua code is built into the binary from `bots/`. The enemies use ten files: `hunter.lua` (ID 2), `patrol.lua` (ID 3), `sitting-duck.lua` (ID 4), `ace.lua` (ID 5), `combat.lua` (ID 6), `brawler.lua` (ID 7), `sniper.lua` (ID 8), `rocketeer.lua` (ID 9), `turtle.lua` (ID 10) and `skirmisher.lua` (ID 11), then the first five files again in the same order for IDs 12 to 16. The player's code is the code of the Code editor (Code editor FR-9). The template `bots/template.lua`, also built into the binary, is a robot that loads and runs a match without any error; its returned table names every output key of Battle FR-39, each with a comment that says what it does. Every match starts new: new Lua states, frame 0, the arena of FR-6.
- FR-52: The enemy files `hunter.lua`, `patrol.lua`, `ace.lua` and `combat.lua` use the missile, the strike and the shield of Battle FR-53 to FR-64: each fires missiles at an enemy in view, strikes when an enemy is in the reach and in front of it, and raises its shield against a cannon shell or a missile that comes at its front. `sitting-duck.lua` does nothing.
- FR-53: `brawler.lua` drives at the nearest enemy in view, with boost while that enemy is farther than 150, strikes when the enemy is in the reach and in front of it, and raises its shield against a cannon shell or a missile that comes at its front; it fires no cannon and no missile.
- FR-54: `sniper.lua` fires only the cannon, aimed ahead of the enemy's movement so that the shell and the enemy meet, and does not drive toward an enemy: it stands still while the nearest enemy in view is farther than 250 and drives away from it when it is nearer.
- FR-55: `rocketeer.lua` fires missiles at the nearest enemy in view and no cannon, and drives around that enemy: it turns so that the enemy stays at its side, toward it when the enemy is farther than 300 and away from it when the enemy is nearer than 200.
- FR-56: `turtle.lua` turns its hull toward the nearest enemy in view, raises its shield against a cannon shell or a missile that comes at its front, and in the other frames fires the cannon and the machine gun at that enemy. It does not drive.
- FR-57: `skirmisher.lua` drives with boost whenever boost is available, changes its turn direction every second, and fires only the machine gun at the nearest enemy in view.
- FR-58: Each of the five files of FR-53 to FR-57 moves at a throttle above 0 with a turn while no enemy is in view, except `turtle.lua` and `sniper.lua`, which turn on the spot; so every one of them looks for enemies instead of waiting.
- FR-59: A file that raises its shield (`hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua`, `brawler.lua`, `turtle.lua`) requests it only in a frame in which a cannon shell or a missile of another robot comes at its front: the bullet is within 150 of the robot, flies toward it on a line that passes within 40 of its center, and is within 60 degrees of the hull's direction. A machine gun bullet never makes it raise the shield, so the shield's time reserve and strength (Battle FR-69) are kept for the hits that cost the most HP.
- FR-60: Every enemy file except `sitting-duck.lua` and `sniper.lua` shoots at missiles: in a frame in which a missile of another robot is within 250 of the robot and flies toward it on a line that passes within 60 of its center, and the robot does not raise its shield in that frame, it aims its turret at that missile (the nearest one of several) and fires the machine gun when the turret points at it within 10 degrees. In such a frame it fires no cannon and no missile.
- FR-61: A file that fires missiles (`hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua`, `rocketeer.lua`) fires none in a frame in which an obstacle in view is nearer than 90 to the robot's center (the distance of Battle FR-45), so a missile that stops on that obstacle does not hurt the robot that fired it (Battle FR-65).
- FR-64: Every enemy file except `sitting-duck.lua` and `turtle.lua` goes for health packs: in a frame in which its HP is at most 70 and a health pack is in view (`input.packs`, Battle FR-40), it turns its hull toward the nearest pack in view and requests throttle 100. In such a frame this rule decides `turn` and `throttle` in place of FR-52 to FR-58; the turret and the weapons are used as in any other frame.

### Status cards
- FR-30: Each robot has a status card. The cards are in two columns of eight in ID order: robots 1 to 8 in the left column and robots 9 to 16 in the right column, each column from top to bottom. A card is 248 field units wide and 156 high. The top-left corner of the card of robot `id` is at (8 + 256 × `floor((id − 1) / 8)`, 54 + 168 × `((id − 1) mod 8)`) from the side panel's top-left corner, in field units. Every text and bar of a card is inside the card. Cards are drawn with the scale of FR-9.
- FR-31: A card is a panel (FR-44) with a cut of 12 field units, filled dark with 60 % opacity. Its left edge has a stripe 6 field units wide, blue for robot 1 and red for every other robot.
- FR-32: The card of a living robot shows a title and six rows named `HP`, `MG` (machine gun), `CN` (cannon), `MSL` (missile), `SHD` (shield) and `BST` (boost). The title is `#<id> <file name>`; the player's title ends with ` (you)`. Each row has its name, a bar and a value text.
- FR-33: The `HP` bar is filled to `hp / 100`. It is green when HP is above 50, yellow from 26 to 50 and red up to 25. The value text is `<hp>`.
- FR-34: A weapon row with ammunition left shows a white bar filled to `ammunition / magazine`, cut into as many segments as the magazine has shots (40, 5 or 4), and the value text `<ammunition>/<magazine>`. A weapon with no ammunition is reloading: its row shows one orange bar filled to `1 − wait / reload` (`wait` as in Battle FR-40, `reload` 200, 300 or 400 frames) and the value text `RELOAD <s>s`, where `<s>` is `wait / 20` with exactly one decimal.
- FR-35: The `BST` bar is filled to `reserve / 100` and is cyan; the value text is `<p>%`, where `<p>` is the reserve rounded down to an integer. While boost is unavailable (Battle FR-24) the bar is orange and the value text is `RECHARGE <p>%`.
- FR-62: The `SHD` row shows how much of the shield is left (Battle FR-69 to FR-71). While the shield is available, the bar is blue and filled to the smaller of `time reserve / 100` and `strength / 40`, and the value text is `<p>%`, where `<p>` is that fraction times 100, rounded down to an integer. While the shield reloads, the row shows one orange bar filled to `1 − wait / 200` (`wait` is `shield_wait` of Battle FR-40) and the value text `RELOAD <s>s`, where `<s>` is `wait / 20` with exactly one decimal.
- FR-36: The card of a destroyed robot is drawn with 40 % of its opacity and shows only the title and the word `DESTROYED`.

### Side panel
- FR-48: The side panel is filled with a dark colour and has a cyan line 2 pixels wide (the cyan of FR-44) along its right edge. The window outside the panel and the field is black.

### Look of texts and panels
- FR-43: The font of every text outside the edit area is Orbitron Bold, from `assets/Orbitron-Bold.ttf`, built into the binary: the title, the button labels, the status line of the Code editor, the texts of FR-17 and FR-19 and the card texts. The file `assets/Orbitron-OFL.txt` holds the licence of the font. The code in the edit area keeps the built-in font, in which every character has the same width.
- FR-44: A panel is a rectangle whose top-left and bottom-right corners are cut off by a straight line; the cut takes the same length `c` from both edges that meet in the corner. A panel has an outline 2 pixels wide in cyan (red 51, green 230, blue 242). The outline of a card has the opacity of the card (FR-36).
- FR-45: A button is a panel whose cut is half its text size. Its fill is dark blue, and a brighter blue while the mouse pointer is on it.
- FR-46: On the Code editor screen the code, the button labels and the status line are 42 field units high, multiplied by the scale of FR-9.
- FR-47: On the Code editor screen a cyan line 2 pixels high, as wide as the window, is drawn directly above the edit area and another directly below it.

### View circles
- FR-37: Each living robot has a circle of radius 400 (the view radius of Battle FR-44) around its center, filled with 8 % opacity and outlined 2 pixels wide with 50 % opacity, blue for robot 1 and red for every other robot. No part of a circle is visible outside the field. Obstacles do not cut it.

### Effects
- FR-38: The effects of FR-39 to FR-41 only show what happened in the match; they change nothing in it. After each simulated frame the battle engine tells the window what happened in that frame: which robot fired which weapon, at which point a bullet of which weapon stopped on a robot or an obstacle (Battle FR-30), at which point a missile exploded (Battle FR-65), which robots moved with boost (Battle FR-23), and which robots struck (Battle FR-62). A bullet that leaves the field gives no impact.
- FR-39: A muzzle flash is drawn for a shot during the 2 match frames after it was fired. It is the picture `flash.png` (square, pointing right), drawn 24 × 24 for the cannon and the missile and 12 × 12 for the machine gun and rotated to the turret's angle. Its center is on the line from the robot's center along the turret's angle, at distance 34 for the cannon and the missile and 28 for the machine gun, so it sits at the end of the barrel. It follows the robot and its turret while it is shown, and is not drawn for a destroyed robot.
- FR-40: An impact is drawn at the point where a bullet stopped, during the 4 match frames after that. It uses a row of four square pictures, `blast.png` (a fireball with a shock-wave ring that turns into smoke) for the cannon and `spark.png` (sparks and a puff of dust) for the machine gun: picture 0 in the first of the four frames, then 1, 2 and 3. It is drawn 48 × 48 for the cannon and 24 × 24 for the machine gun, centered on the point. A missile that stops on a robot uses the picture and the size of the cannon. An explosion of a missile (Battle FR-65) is drawn in the same way with `blast.png` at 120 × 120, centered on the explosion point, so it covers the blast radius of 60; a missile that stops on an obstacle shows only this explosion.
- FR-41: A boost flame is drawn behind each living robot that moved with boost in the last simulated frame. It uses `flame.png`, a row of two square pictures in which the flame points left: picture `frames simulated mod 2`, drawn 24 × 24 and rotated to the robot's angle. Its center is on the line from the robot's center against the robot's angle, at distance 36.
- FR-50: While the shield of a living robot is up (Battle FR-53, in the frame simulated last), `shield.png` (square, an arc of blue energy plates that covers the front 120 degrees, pointing right) is drawn 72 × 72 centered on the robot and rotated to the robot's angle.
- FR-63: Each health pack on the field (Battle FR-72 to FR-76) is drawn as `pack.png` (square, a white box with a green cross and a green glow) at 64 × 64 centered on the pack's position, without rotation.
- FR-51: A strike (Battle FR-62) is drawn during the 4 match frames after it, whether it hit a robot or not. It uses `slash.png`, a row of four square pictures (a bright crescent that sweeps across the front, pointing right), with the picture numbers of FR-40. It is drawn 96 × 96 and rotated to the robot's angle; its center is on the line from the robot's center along the robot's angle, at distance 40. It follows the robot while it is shown, and is not drawn for a destroyed robot.
- FR-42: When the match ends, the flashes and impacts still finish at the same speed (one step per 0.05 seconds), as the explosion of FR-16 does, and the boost flames disappear.

## Acceptance Criteria
ACs marked "manual" need a display and a person, so they have no integration test.
Where such an AC names a pure function, a unit test of that function covers it.

- AC-1: (removed)
- AC-2: (removed)
- AC-3: (removed)
- AC-4: (removed)
- AC-5: (removed)
- AC-6 (FR-4): When `luabots --seed abc`, then stdout is empty and the exit code is 2.
- AC-7 (FR-1, FR-5, FR-6, FR-8, manual): When `luabots --seed 1`, then a window titled `LuaBots` opens with the Welcome Page, stdout is `seed: 1`, and two matches of that run show the same arena.
- AC-8 (FR-9): The scale function gives scale 1 and, for the field's top-left corner, the window point (520, 0) for a 2440 × 1440 window, scale 0.5 and (260, 90) for a 1220 × 900 window, and scale 2 and (1290, 0) for a 5380 × 2880 window (unit test).
- AC-9 (FR-10, FR-17): The time-left function gives `3:00` for 0 frames simulated, `2:59` for 20, `0:01` for 3599 and `0:00` for 3600 (unit test). Manual: the clock on screen counts down one second per real second.
- AC-10 (FR-12, FR-13, FR-14, FR-15, FR-16, FR-22, FR-23, manual): During a match, the concrete ground, armour-plate and bunker obstacles, a blue and white walking robot for the player and dark grey and red walking robots for the enemies that turn with their angle, ID and HP bar, and shells with a glowing trail and thin tracer streaks, each pointing in its flight direction, are visible, with smooth edges and no visible pixels; a destroyed robot is replaced by a short explosion.
- AC-15 (FR-16): The explosion-picture function gives 0 for radius 24, 2 for radius 48, 4 for radius 67.2 and 4 for radius 72 (unit test).
- AC-14 (FR-14, FR-16, FR-21, manual): A robot at the top edge of the field shows its bar below it; a robot that moves over a text stays fully visible; the explosion of the last robot destroyed in a match disappears within a second.
- AC-11: (removed)
- AC-12 (FR-19, FR-20): The banner function gives the banner of each row of the FR-19 table (unit test). Manual: after the player's robot is destroyed, `GAME OVER` shows while the other robots keep fighting.
- AC-13 (FR-7, FR-11, FR-27, manual): Pressing Escape during a match and after its end opens the Code editor; pressing Escape there closes the window with exit code 0. A `print` call in a robot's code shows its line on the terminal.
- AC-16 (FR-1): When `luabots idle.lua`, then stdout is empty and the exit code is 2.
- AC-17 (FR-12): The hill function gives hill for an obstacle of 96 × 96 and of 160 × 120, and rock for 95 × 160, 160 × 95 and 40 × 40 (unit test).
- AC-18 (FR-33): The HP-color function gives green for 100 and 51, yellow for 50 and 26, red for 25 and 0 (unit test).
- AC-19 (FR-34): The weapon-row function gives fraction 0.6 and `24/40` for a machine gun with 24 shots, fraction 0.68 and `RELOAD 3.2s` for a machine gun with 0 shots and wait 64, fraction 0 and `RELOAD 15.0s` for a cannon with 0 shots and wait 300, fraction 1 and `5/5` for a full cannon, fraction 0.5 and `2/4` for a missile weapon with 2 shots, and fraction 0.5 and `RELOAD 10.0s` for a missile weapon with 0 shots and wait 200; it reports reloading only for the three rows without shots (unit test).
- AC-20 (FR-35): The boost-row function gives fraction 0.805 and `80%` for a reserve of 80.5 with boost available, and fraction 0.4 and `RECHARGE 40%` for a reserve of 40 with boost unavailable (unit test).
- AC-21 (FR-32): The title function gives `#1 player.lua (you)` for robot 1 and `#3 patrol.lua` for robot 3 (unit test).
- AC-25 (FR-39): The flash-center function gives (100, 334) for a cannon shot of a robot at (100, 300) whose turret angle is π/2, and (128, 300) for a machine-gun shot of the same robot with turret angle 0 (unit test, to 6 decimals).
- AC-26 (FR-40): The impact-picture function gives, for a bullet that stopped in frame 10, picture 0 when 11 frames are simulated, 1 for 12, 3 for 14, and none for 15 and for 10 (unit test).
- AC-39 (FR-15): The bullet-angle function gives 0 for the velocity (600, 0), π/2 for (0, 400), π for (−600, 0) and −π/2 for (0, −400), each to 6 decimals (unit test).
- AC-40 (FR-15, FR-40): The effect-size function gives, for the cannon, the machine gun and the missile, bullet sides 24, 12 and 24 and impact sides 48, 24 and 48 (unit test).
- AC-41 (FR-38): In a match with robot 1 at (100, 300) and robot 2 at (500, 300), both with angle 0 and no obstacles, where robot 1 always returns `melee = true` and robot 2 does nothing: after frame 0 the engine reports exactly one strike, of robot 1; after frame 1 no strike; after frame 40 exactly one strike, of robot 1 (unit test).
- AC-42 (FR-51): The strike-center function gives (140, 300) for a robot at (100, 300) with angle 0 and (100, 340) with angle π/2 (unit test, to 6 decimals).
- AC-43 (FR-39): The flash-center function gives, for a missile fired by a robot at (100, 300) with turret angle 0, the point (134, 300) (unit test, to 6 decimals).
- AC-44 (FR-29): The template's code contains each of the output keys `throttle`, `turn`, `aim`, `cannon`, `machine_gun`, `missile`, `melee`, `shield` and `boost` followed by ` = ` (unit test).
- AC-45 (FR-15, FR-21, FR-50, FR-51, FR-52, manual): During a match, missiles with an exhaust flame curve toward robots and end in a blast; a robot with its shield up has a blue arc in front of its hull that turns with it; a strike shows a bright crescent in front of the striking robot; the enemies made from `hunter.lua`, `patrol.lua`, `ace.lua` and `combat.lua` are seen to fire missiles, to strike and to raise shields.
- AC-46 (FR-53, FR-54, FR-55, FR-56, FR-57, FR-58): For each of `brawler.lua`, `sniper.lua`, `rocketeer.lua`, `turtle.lua` and `skirmisher.lua`, when `luabots-sim --seed 1 bots/<file> bots/hunter.lua bots/patrol.lua bots/sitting-duck.lua` (paths from the repository root), then the exit code is 0 and stderr is empty.
- AC-47 (FR-53, FR-54, FR-55, FR-56, FR-57, manual): During a match, the brawler is seen to rush an enemy and strike it, the sniper to stay away and fire single shells, the rocketeer to circle an enemy and fire missiles, the turtle to face an enemy with its shield up and fire between incoming bullets, and the skirmisher to dash in changing directions while it fires its machine gun.
- AC-48 (FR-38, FR-40): In a match with robot 1 at (100, 300) and robot 2 at (250, 300), both with angle 0, and one obstacle at (200, 250) of width 20 and height 100, where robot 1 fires a missile only in frame 0 and robot 2 does nothing: after frame 7 the engine reports no impact; after frame 8 it reports exactly one impact, of the missile, marked as an explosion, at (200, 300) to 6 decimals. The explosion-size function gives 120 (unit test).
- AC-49 (FR-40, manual): During a match, a missile that hits an obstacle, that is shot down or that has flown for 3 seconds ends in a blast about as wide as five robots, and robots inside it lose HP.
- AC-50 (FR-59): For each of `hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua`, `brawler.lua` and `turtle.lua` as robot 1 at (960, 720) with angle 0 and an enemy at (1260, 720) that faces it: when the enemy fires only its machine gun at the robot, the robot's shield is up in no frame of the first 60; when the enemy fires only its cannon in frame 0, the robot's shield is up in at least one frame and the robot has more than 80 HP after 60 frames, so the shell, which deals 20, was stopped (unit test).
- AC-51 (FR-60): For each of `hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua`, `brawler.lua`, `rocketeer.lua`, `turtle.lua` and `skirmisher.lua` as robot 1 with its turret pointing along +x, given an input with no enemy in view and one missile of robot 2 at 200 to the right of the robot and 60 below it that flies straight at the robot's center: the command has `machine_gun` not set or `false` in the first frame, an `aim` that turns the turret toward the missile, and no `cannon` and no `missile`; when the same input is given again with the turret already pointing at the missile, the command has `machine_gun = true` (unit test).
- AC-52 (FR-61): For each of `hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua` and `rocketeer.lua` as robot 1 at (960, 720) with angle 0 and an idle enemy at (1260, 720): with an obstacle whose nearest point is 60 from the robot's center, the robot fires no missile in the first 60 frames; without an obstacle it fires at least one (unit test).
- AC-53 (FR-59, FR-60, FR-61): When `luabots-sim --seed <n>` is run with the 16 files of AC-22 for each seed `<n>` from 1 to 5, then the exit code is 0 and stderr is empty.
- AC-54 (FR-62): The shield-row function gives fraction 1 and `100%` for a time reserve of 100 and a strength of 40; fraction 0.5 and `50%` for 50 and 40; fraction 0.25 and `25%` for 80 and 10; fraction 0.995 and `99%` for 99.5 and 40; none of these is orange. For a shield that reloads with wait 150 it gives fraction 0.25, `RELOAD 7.5s` and orange (unit test).
- AC-55 (FR-64): For each of `hunter.lua`, `patrol.lua`, `ace.lua`, `combat.lua`, `brawler.lua`, `sniper.lua`, `rocketeer.lua` and `skirmisher.lua` as robot 1 at (960, 720) with angle 0 and 50 HP, an idle enemy at (100, 100) and a health pack that lies at (960, 520) from the first frame on: robot 1 has 80 HP after at most 150 frames (unit test).
- AC-56 (FR-21, FR-63, FR-64, manual): During a match, a white box with a green cross appears on the field every 10 seconds, at most three at a time; robots drive over it and bullets fly over it; when a robot touches it, the box disappears and the `HP` bar of that robot's card grows; damaged enemies are seen to turn toward a box near them and drive to it.
- AC-57 (FR-65, FR-67): The countdown function gives 30 for `t` = 0 and 0.99, 29 for 1, 1 for 29.99, and nothing (the Code editor opens) for 30 and 31.5 (unit test).
- AC-58 (FR-20, FR-65, FR-66, FR-67, manual): When the player's robot is destroyed, `Back to Code Edit?` and a button `OK (30)` appear below `GAME OVER` while the other robots keep fighting, and the number counts down once per second; clicking the button opens the Code editor at once, and so does Enter; without any input the Code editor opens when the count has run out. The same happens below `YOU WIN` and `DRAW` after a match that the player's robot survives. A new match after that starts without the question until its own banner appears.
- AC-27 (FR-41): The flame-center function gives (64, 300) for a robot at (100, 300) with angle 0 and (100, 264) with angle π/2 (unit test, to 6 decimals).
- AC-28 (FR-38): In a match with robot 1 at (100, 300) and robot 2 at (500, 300), both with angle 0 and no obstacles, where robot 1 fires its cannon only in frame 0 and robot 2 always returns throttle 0 and `boost = true`: after frame 0 the engine reports exactly one shot (robot 1, cannon) and no impact; after frame 1 no shot and no impact; after frame 18 exactly one impact, of the cannon, at (476, 300) to 6 decimals. Robot 2 never counts as moving with boost, because it does not move. With robot 1 returning throttle 100 and `boost = true`, the engine reports robot 1 as moving with boost after frame 0 (unit test).
- AC-29 (FR-13, FR-21, FR-39, FR-40, FR-41, FR-42, manual): During a match, the hunter's turret turns toward its target while its hull points elsewhere; every shot shows a flash at the end of the barrel, large for the cannon and small for the machine gun; a cannon shell that hits a robot or an obstacle shows a short blast with a ring and smoke there, and a machine gun round shows sparks and dust; a boosting robot has a flickering flame behind it.
- AC-30 (FR-44): The panel-outline function gives, for a panel with its top-left corner at (0, 0), width 100, height 40 and cut 10, the six points (10, 0), (100, 0), (100, 30), (90, 40), (0, 40) and (0, 10) in this order (unit test).
- AC-31 (FR-17, FR-30, FR-31, FR-43, FR-44, FR-45, FR-46, FR-47, manual): In the game, the title, the buttons, the status line, the clock, the seed line, the banner and the cards are in the Orbitron font and the code is not; buttons and cards have two cut corners and a cyan outline; a button gets brighter under the mouse pointer; the Code editor has a cyan line above and below the edit area; in a 2440 × 1440 window the code is 42 pixels high.
- AC-32 (FR-22): The level function gives level 0 for a picture 256 pixels wide drawn 300 pixels wide, 0 for 200, 1 for 128, 2 for 48, 3 for 32 and 3 for 10 (unit test).
- AC-33 (FR-22): Halving a picture of 2 × 2 pixels with the red, green, blue, opacity values (255, 0, 0, 255), (0, 0, 0, 0), (0, 0, 255, 255) and (0, 0, 0, 0) gives one pixel (128, 0, 128, 128), each value rounded to the nearest integer. Halving a 4 × 2 picture gives a 2 × 1 picture. Halving a picture whose four pixels all have opacity 0 gives (0, 0, 0, 0) (unit test).
- AC-35 (FR-49): The walk-picture function gives picture 0 for a walked distance of 0, 0 for 5.9, 1 for 6, 7 for 47.9, 0 for 48 and 2 for 60 (unit test).
- AC-36 (FR-49, manual): During a match, the legs of a moving robot step forward in turn, faster while it boosts, and the legs of a robot that stands still do not move.
- AC-34 (FR-9, FR-17, FR-30, FR-48, manual): During a match the clock, the sixteen status cards and, at the bottom, the seed line are in a dark panel left of the field, also when the game was started without `--seed`, and no part of them covers the field; a robot at the field's left edge is fully visible.
- AC-22 (FR-29): When `luabots-sim --seed 1` is run with these 16 files from `bots/` in this order (paths from the repository root): `template.lua`, `hunter.lua`, `patrol.lua`, `sitting-duck.lua`, `ace.lua`, `combat.lua`, `brawler.lua`, `sniper.lua`, `rocketeer.lua`, `turtle.lua`, `skirmisher.lua`, `hunter.lua`, `patrol.lua`, `sitting-duck.lua`, `ace.lua`, `combat.lua`, then the exit code is 0 and stderr is empty. The built-in code of the template and of the ten enemy files loads without error (unit test).
- AC-23 (FR-24, FR-25, FR-26, FR-27, manual): The game starts with the Welcome Page; `Start Game` opens the Code editor screen; `Play` starts a match; Escape in the match opens the Code editor again; a second `Play` starts a new match from frame 0.
- AC-24 (FR-21, FR-30, FR-31, FR-32, FR-36, FR-37, manual): During a match, sixteen status cards are in the side panel in two columns of eight, every text of a card is inside its card, each card of a living robot has the six rows `HP`, `MG`, `CN`, `MSL`, `SHD` and `BST`, the `SHD` bar goes down while a robot holds its shield up or the shield stops a hit and turns into an orange reload bar when it is used up, and their bars change with shots, reloads and boost use; a destroyed robot's card is dim and says `DESTROYED`; every living robot has a view circle in its color.
- AC-37 (FR-30): The card-position function gives (8, 54) for robot 1, (8, 222) for robot 2, (8, 1230) for robot 8, (264, 54) for robot 9 and (264, 1230) for robot 16 (unit test).
- AC-38 (FR-29): The built-in robots are 16. Their file names in ID order are `player.lua`, `hunter.lua`, `patrol.lua`, `sitting-duck.lua`, `ace.lua`, `combat.lua`, `brawler.lua`, `sniper.lua`, `rocketeer.lua`, `turtle.lua`, `skirmisher.lua`, `hunter.lua`, `patrol.lua`, `sitting-duck.lua`, `ace.lua`, `combat.lua` (unit test).

## Out of Scope
- Any change to the match rules of Battle.
- A layout file option.
- Sound.
- Bullet trails and smoke that are not part of the pictures of FR-15 and FR-40, track marks, screen shake and any other effect not named in FR-39 to FR-41.
- Pausing or changing the speed of a match.
- Choosing the enemies or their number.
- Showing `print` output inside the window.
- Online play, user accounts and rankings.
