# LuaBots

A 2D game in which robots controlled by Lua scripts fight each other.

## Play

```sh
cargo run --release -- [--seed <N>]
```

The game opens with a Welcome Page. `Start Game` opens the code editor, and `Play` starts a match:
your robot (blue) against fifteen robots that run the ten sample bots in `bots/` (red).
Press Escape in a match to go back to the editor; press Escape there to quit.
When you win, lose or draw, the game goes back to the editor after 30 seconds, or at once with `OK` or Enter.
The same `--seed` gives the same arena.

To run a match between any 2 to 16 Lua files without a window:

```sh
cargo run --release --bin luabots-sim -- bots/hunter.lua bots/patrol.lua bots/sitting-duck.lua
```

## Write a bot

A bot is a Lua file that defines `update(input)` and returns what the robot does in the next frame (0.05 seconds):

```lua
function update(input)
  return {
    aim = 0,            -- turret direction on the field in degrees: 0 is right, 90 is down
    cannon = true,      -- fire the cannon
    machine_gun = true, -- fire the machine gun
    missile = true,     -- fire a missile that turns toward the nearest enemy
    melee = true,       -- strike every enemy within 80 in front of the hull
    shield = false,     -- stop bullets that hit the front; no attack and no boost while it is up
    throttle = 100,     -- forward speed, 0 to 100
    turn = 0,           -- -100 to 100, positive turns clockwise
    boost = true        -- triple speed while the boost reserve lasts
  }
end
```

`input` and every game rule are described in `specs/battle/requirement.md`; `bots/hunter.lua` is a working example.
