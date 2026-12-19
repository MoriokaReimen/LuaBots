-- Drives to random points to search; drives toward the nearest enemy in view, aims the turret at it and fires when the turret points at it.
-- Globals keep their values between frames.
-- The `turn` value that points `me` at (x, y); the game limits it to -100..100
local function turn_to(me, x, y)
  local diff = math.atan(y - me.y, x - me.x) - me.angle
  diff = (diff + math.pi) % (2 * math.pi) - math.pi -- into -pi..pi
  return diff / (math.pi / 20) * 100
end

function update(input)
  local me = input.self
  local target, best = nil, math.huge
  for _, e in ipairs(input.enemies) do
    local d = (e.x - me.x) ^ 2 + (e.y - me.y) ^ 2
    if d < best then target, best = e, d end
  end
  -- Blocked on the way to an enemy (an obstacle is between us): go around for 3 seconds
  local stuck = last_x and (me.x - last_x) ^ 2 + (me.y - last_y) ^ 2 < 1
  last_x, last_y = me.x, me.y
  if stuck and target and best > 56 ^ 2 then detour, wait = 60, 0 end
  detour = (detour or 0) - 1

  if not target or detour > 0 then
    -- Search: head for a random point; pick a new one on arrival or after 10 seconds
    wait = (wait or 0) - 1
    if wait <= 0 or (goal_x - me.x) ^ 2 + (goal_y - me.y) ^ 2 < 100 ^ 2 then
      goal_x, goal_y, wait = math.random(100, input.field.width - 100), math.random(100, input.field.height - 100), 200
    end
    return { throttle = 100, turn = turn_to(me, goal_x, goal_y) }
  end

  local aim = math.deg(math.atan(target.y - me.y, target.x - me.x)) -- degrees, like input.self.turret
  local off = (me.turret - aim + 180) % 360 - 180 -- into -180..180
  local aimed = math.abs(off) < 3

  return {
    turn = turn_to(me, target.x, target.y),
    aim = aim,
    throttle = 50,
    cannon = aimed,
    machine_gun = aimed
  }
end
