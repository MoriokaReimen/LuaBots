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

function update(input)
  local me = input.self
  local out = act(input)
  out.melee = in_reach(me, input.enemies)
  out.shield = threatened(me, input.bullets)
  return out
end
