-- Drives around, picks a new random direction every 2 seconds, and sprays the machine gun, the cannon and missiles at anything in view.
-- Strikes an enemy in reach and raises the shield against a shell or missile that comes at its front.
local turn = 0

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
-- raised only while this holds, and never for machine gun bullets.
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

-- Whether an obstacle is nearer than 90: a missile that stops on it explodes, and the blast would hurt us
local function obstacle_near(me, obstacles)
  for _, o in ipairs(obstacles) do
    local dx = me.x - math.max(o.x, math.min(me.x, o.x + o.width))
    local dy = me.y - math.max(o.y, math.min(me.y, o.y + o.height))
    if dx * dx + dy * dy < 90 ^ 2 then return true end
  end
  return false
end

-- Driving and firing
local function act(input)
  if input.frame % 40 == 0 then turn = math.random(-60, 60) end
  local me = input.self
  -- Blocked by a wall or an obstacle: turn hard until free
  local stuck = input.frame > 0 and me.vx == 0 and me.vy == 0
  return {
    throttle = 80,
    turn = stuck and 100 or turn,
    boost = me.hp < 50,
    machine_gun = #input.enemies > 0,
    cannon = #input.enemies > 0,
    missile = #input.enemies > 0
  }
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
  local out = act(input)
  out.melee = in_reach(me, input.enemies)
  out.shield = threatened(me, input.bullets)
  shoot_missiles(me, input.bullets, out)
  if obstacle_near(me, input.obstacles) then out.missile = false end
  return seek_pack(input, out)
end
