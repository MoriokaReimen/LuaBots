-- Drives around, picks a new random direction every 2 seconds, and sprays the machine gun at anything in view.
local turn = 0

function update(input)
  if input.frame % 40 == 0 then turn = math.random(-60, 60) end
  local me = input.self
  -- Blocked by a wall or an obstacle: turn hard until free
  local stuck = input.frame > 0 and me.vx == 0 and me.vy == 0
  return {
    throttle = 80,
    turn = stuck and 100 or turn,
    boost = me.hp < 50,
    machine_gun = #input.enemies > 0,
    cannon = #input.enemies > 0
  }
end
