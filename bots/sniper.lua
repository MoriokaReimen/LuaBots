-- Fires only the cannon, aimed ahead of the nearest enemy in view so that the shell and the enemy meet.
-- Stands still while that enemy is farther than 250, drives away from it when it is nearer, and turns on the spot to search.
local SHELL_SPEED = 400 -- of a cannon shell, per second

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

-- The field direction (radians) in which a shell fired now meets `e`, if `e` keeps its velocity, and its flight time t in seconds:
-- the time t solves |p + v t| = SHELL_SPEED * t. A robot is slower than a shell, so t exists.
local function lead(me, e)
  local px, py = e.x - me.x, e.y - me.y
  local a = e.vx ^ 2 + e.vy ^ 2 - SHELL_SPEED ^ 2
  local b = 2 * (px * e.vx + py * e.vy)
  local t = (-b - math.sqrt(b * b - 4 * a * (px * px + py * py))) / (2 * a)
  return math.atan(py + e.vy * t, px + e.vx * t), t
end

-- Goes for a health pack: while HP is at most 70 and a pack is in view, turns the hull toward the nearest
-- one at full throttle. The turret and the weapons in `out` stay as they are. Returns `out`.
local function seek_pack(input, out)
  local me, pack, best = input.self, nil, math.huge
  if me.hp > 70 then return out end
  for _, p in ipairs(input.packs) do
    local d = (p.x - me.x) ^ 2 + (p.y - me.y) ^ 2
    if d < best then pack, best = p, d end
  end
  if pack then
    local diff = (math.atan(pack.y - me.y, pack.x - me.x) - me.angle + math.pi) % (2 * math.pi) - math.pi
    out.turn, out.throttle = diff / (math.pi / 20) * 100, 100
  end
  return out
end

function update(input)
  local me = input.self
  local target, dist = nearest(me, input.enemies)
  if not target then return seek_pack(input, { turn = 50 }) end -- search on the spot

  local direction, t = lead(me, target)
  local aim = math.deg(direction) -- degrees, like input.self.turret
  -- Shells are few, so one is fired only when there is little time to dodge it
  local sure = t < 0.5 or (target.vx == 0 and target.vy == 0)
  local out = { aim = aim, cannon = sure and math.abs((me.turret - aim + 180) % 360 - 180) < 18 }
  -- Robots cannot drive backward: point the hull away from the enemy early, and drive off when it is near
  local away = math.atan(me.y - target.y, me.x - target.x)
  local straight = away
  -- Near the edge of the field, away from the enemy is a dead end: turn along the edge, to the side that leads away from the enemy
  local ahead_x, ahead_y = me.x + math.cos(away) * 120, me.y + math.sin(away) * 120
  if ahead_x < 24 or ahead_x > input.field.width - 24 then away = me.y >= target.y and math.pi / 2 or -math.pi / 2 end
  if ahead_y < 24 or ahead_y > input.field.height - 24 then away = me.x >= target.x and 0 or math.pi end
  out.turn = turn_toward(me, away)
  if dist < 250 then
    -- Not while the hull still turns past the enemy; -0.01: along the edge can be exactly 90 degrees off `straight`
    local clear = math.cos(away - me.angle) > 0 and math.cos(straight - me.angle) > -0.01
    out.throttle, out.boost = clear and 100 or 0, clear
  end
  return seek_pack(input, out)
end
