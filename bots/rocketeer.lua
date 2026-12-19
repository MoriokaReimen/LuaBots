-- Fires missiles at the nearest enemy in view and no cannon, and circles it with the enemy at its side:
-- closer when the enemy is farther than 300, away when it is nearer than 200. Drives in a wide circle to search.
-- The nearest enemy in view and its distance; nil when no enemy is in view
local function nearest(me, enemies)
  local target, best = nil, math.huge
  for _, e in ipairs(enemies) do
    local d = math.sqrt((e.x - me.x) ^ 2 + (e.y - me.y) ^ 2)
    if d < best then target, best = e, d end
  end
  return target, best
end

-- The `turn` value that points the hull at the field direction `angle` (radians); the game limits it to -100..100
local function turn_toward(me, angle)
  local diff = (angle - me.angle + math.pi) % (2 * math.pi) - math.pi -- into -pi..pi
  return diff / (math.pi / 20) * 100
end

-- Whether the robot did not move in the previous frame: a wall, an obstacle or a robot blocks it
local function stuck(input)
  return input.frame > 0 and input.self.vx == 0 and input.self.vy == 0
end

function update(input)
  local me = input.self
  local target, dist = nearest(me, input.enemies)
  -- Search: a wide circle; turn hard when blocked
  if not target then return { throttle = 100, turn = stuck(input) and 100 or -15 } end

  local to_enemy = math.atan(target.y - me.y, target.x - me.x)
  -- The enemy stays on the left: 90 degrees off the hull, 45 to close in, 135 to back off
  local side = math.pi / 2
  if dist > 300 then side = math.pi / 4 elseif dist < 200 then side = 3 * math.pi / 4 end
  return {
    throttle = 100,
    turn = turn_toward(me, to_enemy + side),
    aim = math.deg(to_enemy),
    missile = true
  }
end
