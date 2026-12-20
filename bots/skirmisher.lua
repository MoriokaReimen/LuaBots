-- Weaves across the field with boost whenever it is available, changing its turn direction every second,
-- strikes an enemy in reach, and fires only the machine gun: at the nearest enemy in view, or at a missile that comes at it.
-- The nearest enemy in view and its distance; nil when no enemy is in view
local function nearest(me, enemies)
  local target, best = nil, math.huge
  for _, e in ipairs(enemies) do
    local d = math.sqrt((e.x - me.x) ^ 2 + (e.y - me.y) ^ 2)
    if d < best then target, best = e, d end
  end
  return target, best
end

-- The nearest missile of another robot that comes at us: within 250, flying toward us on a path that
-- passes within 60 of our center; nil when there is none
local function incoming_missile(me, bullets)
  local nearest, best = nil, 250 ^ 2
  for _, b in ipairs(bullets) do
    local dx, dy = b.x - me.x, b.y - me.y
    local speed = math.sqrt(b.vx * b.vx + b.vy * b.vy)
    if b.owner ~= me.id and b.type == "missile" and dx * dx + dy * dy < best
      and dx * b.vx + dy * b.vy < 0 and math.abs(dx * b.vy - dy * b.vx) < 60 * speed then
      nearest, best = b, dx * dx + dy * dy
    end
  end
  return nearest
end

-- Shoots down a missile that comes at us: aims the turret at it and fires the machine gun, and nothing
-- else, once the turret points at it within 10 degrees. Not while the shield is up: it stops our guns.
local function shoot_missiles(me, bullets, out)
  local m = not out.shield and incoming_missile(me, bullets)
  if not m then return end
  out.aim = math.deg(math.atan(m.y - me.y, m.x - me.x))
  out.cannon, out.missile = false, false
  out.machine_gun = math.abs((me.turret - out.aim + 180) % 360 - 180) <= 10
end

-- Whether (x, y) is within 60 degrees of the hull's direction: the front, which the strike and the shield cover
local function in_front(me, x, y)
  local off = (math.atan(y - me.y, x - me.x) - me.angle + math.pi) % (2 * math.pi) - math.pi
  return math.abs(off) <= math.pi / 3
end

-- Whether an enemy will be in the reach of a strike after this frame's moves: within 80 and in front
local function in_reach(me, enemies)
  for _, e in ipairs(enemies) do
    local x, y = e.x + (e.vx - me.vx) * 0.05, e.y + (e.vy - me.vy) * 0.05
    if (x - me.x) ^ 2 + (y - me.y) ^ 2 <= 80 ^ 2 and in_front(me, x, y) then return true end
  end
  return false
end

-- The field direction (radians) in which a bullet of `speed` per second fired now meets `e`, if `e` keeps its
-- velocity, and its flight time in seconds: the time t solves |p + v t| = speed * t
local function lead(me, e, speed)
  local px, py = e.x - me.x, e.y - me.y
  local a = e.vx ^ 2 + e.vy ^ 2 - speed ^ 2
  local b = 2 * (px * e.vx + py * e.vy)
  local t = (-b - math.sqrt(b * b - 4 * a * (px * px + py * py))) / (2 * a)
  return math.atan(py + e.vy * t, px + e.vx * t), t
end

-- Aims ahead of `e` and fires the machine gun when the turret points there and the bullet arrives soon
local function shoot_gun(me, e, out)
  local aim, t = lead(me, e, 600)
  out.aim = math.deg(aim)
  out.machine_gun = t < 0.6 and math.abs((me.turret - out.aim + 180) % 360 - 180) < 25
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
  -- Uneven left and right, so the weave bends and does not stay pinned to a wall
  local out = { throttle = 100, boost = true, turn = input.frame // 20 % 2 == 0 and 60 or -40 }
  local target = nearest(me, input.enemies)
  if target then
    shoot_gun(me, target, out)
    out.melee = in_reach(me, input.enemies)
    -- The sign changes every second; how hard it turns decides where that second ends: about 200 from the enemy
    local sign, left, best = out.turn > 0 and 1 or -1, 20 - input.frame % 20, math.huge
    for _, hard in ipairs({ 15, 40, 70, 100 }) do
      local x, y, angle = me.x, me.y, me.angle
      for _ = 1, left do
        angle = angle + sign * hard * math.pi / 2000
        x, y = x + math.cos(angle) * 10, y + math.sin(angle) * 10
      end
      local miss = math.abs(math.sqrt((target.x - x) ^ 2 + (target.y - y) ^ 2) - 200)
        + 2 * math.max(0, 60 - x, 60 - y, x - input.field.width + 60, y - input.field.height + 60)
      if miss < best then best, out.turn = miss, sign * hard end
    end
  end
  shoot_missiles(me, input.bullets, out)
  return seek_pack(input, out)
end
