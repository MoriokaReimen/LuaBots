-- Never drives: turns its hull toward the nearest enemy in view and fires the cannon and the machine gun at it.
-- Keeps its shield up instead while a bullet of another robot is in view. Turns on the spot to search.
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

-- Whether a bullet of another robot is in view
local function under_fire(me, bullets)
  for _, b in ipairs(bullets) do
    if b.owner ~= me.id then return true end
  end
  return false
end

function update(input)
  local me = input.self
  local shield = under_fire(me, input.bullets)
  local target = nearest(me, input.enemies)
  if not target then return { turn = 50, shield = shield } end -- search on the spot

  local to_enemy = math.atan(target.y - me.y, target.x - me.x)
  -- The shield forbids attacking, so the guns fire only while it is down
  return {
    turn = turn_toward(me, to_enemy),
    aim = math.deg(to_enemy),
    shield = shield,
    cannon = not shield,
    machine_gun = not shield
  }
end
