# LuaBots

A 2D game in which robots controlled by Lua scripts fight each other.

## Play

```sh
cargo run --release -- [--seed <N>] <your.lua> <enemy.lua>...
```

Give 2 to 8 Lua files. The first one controls your robot; the others are enemies.
Sample bots are in `bots/`:

```sh
cargo run --release -- bots/hunter.lua bots/patrol.lua bots/sitting-duck.lua
```

Press Escape to quit. The same `--seed` gives the same arena.

## Write a bot

A bot is a Lua file that defines `update(input)` and returns what the robot does in the next frame (0.05 seconds):

```lua
function update(input)
  return {
    cannon = true,      -- fire the cannon
    machine_gun = true, -- fire the machine gun
    throttle = 100,     -- forward speed, 0 to 100
    turn = 0,           -- -100 to 100, positive turns clockwise
    boost = true        -- triple speed while the boost reserve lasts
  }
end
```

`input` and every game rule are described in `specs/battle/requirement.md`; `bots/hunter.lua` is a working example.
