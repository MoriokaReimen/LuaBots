-- Rushes the nearest enemy in view, with boost while it is farther than 150, and strikes it; fires no cannon and no missile.
-- Raises the shield against a shell or missile that comes at its front. Drives in a wide circle to search.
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

-- Whether (x, y) is within 60 degrees of the hull's direction: the front, which the strike and the shield cover
local function in_front(me, x, y)
  local off = (math.atan(y - me.y, x - me.x) - me.angle + math.pi) % (2 * math.pi) - math.pi
  return math.abs(off) <= math.pi / 3
end

-- Whether an enemy is in the reach of a strike: within 80 and in front
local function in_reach(me, enemies)
  for _, e in ipairs(enemies) do
    if (e.x - me.x) ^ 2 + (e.y - me.y) ^ 2 <= 80 ^ 2 and in_front(me, e.x, e.y) then return true end
  end
  return false
end

-- Whether a cannon shell or a missile of another robot comes at our front: within 150, flying toward us
-- on a path that passes within 40 of our center. The shield stops our own attacks and boost, so it is
-- raised only while this holds.
local function threatened(me, bullets)
  for _, b in ipairs(bullets) do
    local dx, dy = b.x - me.x, b.y - me.y
    local speed = math.sqrt(b.vx * b.vx + b.vy * b.vy)
    if b.owner ~= me.id and b.type ~= "machine_gun" and dx * dx + dy * dy < 150 ^ 2
      and dx * b.vx + dy * b.vy < 0 and math.abs(dx * b.vy - dy * b.vx) < 40 * speed
      and in_front(me, b.x, b.y) then
      return true
    end
  end
  return false
end

-- Whether the robot did not move in the previous frame: a wall, an obstacle or a robot blocks it
local function stuck(input)
  return input.frame > 0 and input.self.vx == 0 and input.self.vy == 0
end

function update(input)
  local me = input.self
  local target, dist = nearest(me, input.enemies)
  -- Search: a wide circle; turn hard when blocked
  if not target then return { throttle = 100, turn = stuck(input) and 100 or 15 } end
  return {
    throttle = 100,
    turn = turn_toward(me, math.atan(target.y - me.y, target.x - me.x)),
    boost = dist > 150,
    melee = in_reach(me, input.enemies),
    shield = threatened(me, input.bullets)
  }
end
