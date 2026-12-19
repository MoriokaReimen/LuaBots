-- Drives to random points to search; drives toward the nearest enemy in view, aims the turret at it and fires cannon, machine gun and missile when the turret points at it.
-- Strikes an enemy in reach and raises the shield against a shell or missile that comes at its front.
-- Globals keep their values between frames.
-- The `turn` value that points `me` at (x, y); the game limits it to -100..100
local function turn_to(me, x, y)
  local diff = math.atan(y - me.y, x - me.x) - me.angle
  diff = (diff + math.pi) % (2 * math.pi) - math.pi -- into -pi..pi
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

-- Driving, aiming and firing
local function act(input)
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
    machine_gun = aimed,
    missile = aimed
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
