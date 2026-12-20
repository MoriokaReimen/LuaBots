-- Rushes the nearest enemy in view, with boost while it is farther than 150, and strikes it; fires no cannon and no missile.
-- Fires the machine gun at the enemy on the way, or at a missile that comes at it.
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

-- Whether an enemy will be in the reach of a strike after this frame's moves: within 80 and in front
local function in_reach(me, enemies)
  for _, e in ipairs(enemies) do
    local x, y = e.x + (e.vx - me.vx) * 0.05, e.y + (e.vy - me.vy) * 0.05
    if (x - me.x) ^ 2 + (y - me.y) ^ 2 <= 80 ^ 2 and in_front(me, x, y) then return true end
  end
  return false
end

-- Whether a cannon shell or a missile of another robot comes at our front: within 150, flying toward us
-- on a path that passes within 40 of our center. The shield stops our own attacks and boost, so it is
-- raised only while this holds.
local function threatened(me, bullets)
  if me.shield_wait > 0 then return false end -- reloading: a request would do nothing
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

-- Whether the robot did not move in the previous frame: a wall, an obstacle or a robot blocks it
local function stuck(input)
  return input.frame > 0 and input.self.vx == 0 and input.self.vy == 0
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
  local target, dist = nearest(me, input.enemies)
  -- Search: a wide circle; turn hard when blocked
  local out = { throttle = 100, turn = stuck(input) and 100 or 15 }
  if target then
    out.turn = turn_toward(me, (lead(me, target, 420))) -- cut the corner of a moving enemy
    shoot_gun(me, target, out)
    out.boost = dist > 150
    out.melee = in_reach(me, input.enemies)
  end
  out.shield = threatened(me, input.bullets)
  shoot_missiles(me, input.bullets, out)
  return seek_pack(input, out)
end
