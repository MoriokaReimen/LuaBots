-- Ace: dodges bullets by simulating its own moves a few frames ahead, circles its target with
-- stop-and-go driving, and fires only shots that are predicted to hit (lead aim, clear line of fire).
-- Also fires homing missiles at its target, strikes an enemy in reach and raises the shield against a
-- shell or missile that comes at its front.
-- Globals keep their values between frames.
local PI, TAU = math.pi, 2 * math.pi
local R = 24 -- robot radius
local DT = 0.05 -- seconds per frame
local HORIZON = 14 -- frames simulated ahead for every candidate move
local SPEED = { cannon = 20, machine_gun = 30 } -- bullet speed per frame
local DAMAGE = { cannon = 20, machine_gun = 2, missile = 25 }
-- Patrol points that together see the whole field (view radius 400)
local WAYPOINTS = {
  { 280, 280 }, { 960, 300 }, { 1640, 280 }, { 1620, 720 }, { 1640, 1160 }, { 960, 1140 }, { 280, 1160 }, { 300, 720 },
  { 960, 720 },
}

local seen = {} -- [id] = what we know about an enemy: x, y, angle, omega (turn per frame), frame
local mood = { throttle = 100, turn = 100, until_frame = 0 } -- random preference: makes the driving hard to predict
local boost_locked = false
local waypoint = nil
local waypoint_since = 0 -- frame in which we started for the current patrol point
local detour = { until_frame = 0 }
local progress = { frame = 0, dist = math.huge }

local function wrap(a) -- angle into -pi..pi
  return (a + PI) % TAU - PI
end

local function clamp(v, lo, hi)
  return v < lo and lo or (v > hi and hi or v)
end

-- Squared distance from the point (cx, cy) to the segment (px, py)-(qx, qy)
local function seg_d2(px, py, qx, qy, cx, cy)
  local dx, dy = qx - px, qy - py
  local l2 = dx * dx + dy * dy
  local t = l2 > 0 and clamp(((cx - px) * dx + (cy - py) * dy) / l2, 0, 1) or 0
  local ex, ey = px + dx * t - cx, py + dy * t - cy
  return ex * ex + ey * ey
end

-- Whether the segment (px, py)-(qx, qy) touches the obstacle `o`
local function seg_hits_rect(px, py, qx, qy, o)
  local t0, t1 = 0, 1
  local dx, dy = qx - px, qy - py
  local function clip(d, lo, hi, p)
    if d == 0 then return p >= lo and p <= hi end
    local a, b = (lo - p) / d, (hi - p) / d
    if a > b then a, b = b, a end
    if a > t0 then t0 = a end
    if b < t1 then t1 = b end
    return t0 <= t1
  end
  return clip(dx, o.x, o.x + o.width, px) and clip(dy, o.y, o.y + o.height, py)
end

-- Whether a robot centered on (x, y) would overlap an obstacle or another robot
local function blocked(x, y, obstacles, robots)
  for i = 1, #obstacles do
    local o = obstacles[i]
    local dx = x - clamp(x, o.x, o.x + o.width)
    local dy = y - clamp(y, o.y, o.y + o.height)
    if dx * dx + dy * dy < R * R then return true end
  end
  for i = 1, #robots do
    local dx, dy = x - robots[i].x, y - robots[i].y
    if dx * dx + dy * dy < 4 * R * R then return true end
  end
  return false
end

-- One frame of our own movement, as the game does it: turn, then x, then y
local function step(x, y, angle, turn, speed, world)
  angle = angle + turn / 100 * PI / 20
  local nx = clamp(x + math.cos(angle) * speed, R, world.width - R)
  if not blocked(nx, y, world.obstacles, world.enemies) then x = nx end
  local ny = clamp(y + math.sin(angle) * speed, R, world.height - R)
  if not blocked(x, ny, world.obstacles, world.enemies) then y = ny end
  return x, y, angle
end

-- Where the enemy `e` will be after `k` frames: on a circle when it is turning, else straight on
local function predict(e, k, world)
  local x, y
  local omega = e.omega or 0
  if math.abs(omega) < 0.01 then
    x, y = e.x + e.vx * DT * k, e.y + e.vy * DT * k
  else
    local speed = math.sqrt(e.vx * e.vx + e.vy * e.vy) * DT
    x, y = e.x, e.y
    for i = 1, k do
      local heading = e.angle + omega * i
      x, y = x + math.cos(heading) * speed, y + math.sin(heading) * speed
    end
  end
  return clamp(x, R, world.width - R), clamp(y, R, world.height - R)
end

-- Aim point and flight time (frames) of a bullet of `speed` fired from (px, py) at the enemy `e`
local function intercept(px, py, e, speed, world)
  for k = 1, 22 do
    local x, y = predict(e, k, world)
    local d = math.sqrt((x - px) ^ 2 + (y - py) ^ 2)
    if d <= speed * k + R / 2 then return x, y, k end
  end
  return nil
end

local function clear_shot(px, py, qx, qy, obstacles)
  for i = 1, #obstacles do
    if seg_hits_rect(px, py, qx, qy, obstacles[i]) then return false end
  end
  return true
end

-- Remembers every enemy in view and measures how fast it turns
local function observe(input)
  for _, e in ipairs(input.enemies) do
    local old = seen[e.id]
    e.omega = old and old.frame == input.frame - 1 and wrap(e.angle - old.angle) or 0
    seen[e.id] = { x = e.x, y = e.y, angle = e.angle, frame = input.frame }
  end
end

-- The enemy to fight: near ones and weak ones first
local function pick_target(me, enemies)
  local target, best = nil, math.huge
  for _, e in ipairs(enemies) do
    local score = math.sqrt((e.x - me.x) ^ 2 + (e.y - me.y) ^ 2) + e.hp
    if score < best then target, best = e, score end
  end
  return target
end

-- Bullets of other robots that can reach us within the horizon, with their step per frame
local function threats(input)
  local me, list = input.self, {}
  local reach = (R + 15 * HORIZON) ^ 2
  for _, b in ipairs(input.bullets) do
    if b.owner ~= me.id and #list < 40 then
      local vx, vy = b.vx * DT, b.vy * DT
      if seg_d2(b.x, b.y, b.x + vx * HORIZON, b.y + vy * HORIZON, me.x, me.y) < reach then
        list[#list + 1] = { x = b.x, y = b.y, vx = vx, vy = vy, damage = DAMAGE[b.type] or 2 }
      end
    end
  end
  return list
end

-- Where to drive while no enemy is in view: the place an enemy was seen last, else the next patrol point
local function search_goal(input)
  local me, frame = input.self, input.frame
  if frame < detour.until_frame then return detour.x, detour.y end
  local gx, gy, newest = nil, nil, frame - 400
  for id, s in pairs(seen) do
    if (s.x - me.x) ^ 2 + (s.y - me.y) ^ 2 < 300 ^ 2 then
      seen[id] = nil -- we are there and it is not: forget it
    elseif s.frame > newest then
      gx, gy, newest = s.x, s.y, s.frame
    end
  end
  if not gx then
    if not waypoint then -- start with the nearest patrol point
      local best = math.huge
      for i, p in ipairs(WAYPOINTS) do
        local d = (p[1] - me.x) ^ 2 + (p[2] - me.y) ^ 2
        if d < best then waypoint, best = i, d end
      end
    end
    local p = WAYPOINTS[waypoint]
    -- Arrived, or it cannot be reached (an obstacle is on it): go on to the next one
    if (p[1] - me.x) ^ 2 + (p[2] - me.y) ^ 2 < 40 ^ 2 or frame - waypoint_since > 400 then
      waypoint = waypoint % #WAYPOINTS + 1
      waypoint_since = frame
      p = WAYPOINTS[waypoint]
    end
    gx, gy = p[1], p[2]
  end
  -- No progress for 2 seconds (an obstacle is in the way): drive somewhere else for a while
  local dist = math.sqrt((gx - me.x) ^ 2 + (gy - me.y) ^ 2)
  if frame - progress.frame >= 40 then
    if dist > progress.dist - 40 then
      detour.x = clamp(me.x + math.random(-350, 350), 60, input.field.width - 60)
      detour.y = clamp(me.y + math.random(-350, 350), 60, input.field.height - 60)
      detour.until_frame = frame + 50
    end
    progress.frame, progress.dist = frame, dist
  end
  return gx, gy
end

-- Simulates driving with (turn, speed) for the whole horizon. Returns the damage taken from
-- `bullets`, the position after the first frame and the position at the end.
local function simulate(me, turn, speed, bullets, world)
  local x, y, angle = me.x, me.y, me.angle
  local x1, y1
  local damage, hit = 0, {}
  local reach = (R + 3) ^ 2
  for k = 1, HORIZON do
    x, y, angle = step(x, y, angle, turn, speed, world)
    if k == 1 then x1, y1 = x, y end
    for i = 1, #bullets do
      local b = bullets[i]
      if not hit[i] then
        local bx, by = b.x + b.vx * (k - 1), b.y + b.vy * (k - 1)
        if seg_d2(bx, by, bx + b.vx, by + b.vy, x, y) < reach then
          hit[i] = true
          damage = damage + b.damage * (1 + 1 / k) -- sooner is worse: less time to change the plan
        end
      end
    end
  end
  return damage, x1, y1, x, y
end

-- How bad the end position (x, y) of a candidate move is, apart from bullets
local function position_cost(x, y, me, goal, world)
  local cost = 0
  local dist = math.sqrt((goal.x - x) ^ 2 + (goal.y - y) ^ 2)
  if goal.range then
    cost = math.abs(dist - goal.range) * 0.5
    -- Moving across the enemy's line of fire is what makes its shots miss
    local dx, dy = goal.x - me.x, goal.y - me.y
    local len = math.sqrt(dx * dx + dy * dy) + 1e-9
    cost = cost - math.abs((x - me.x) * dy - (y - me.y) * dx) / len * 0.3
  else
    cost = dist
  end
  for _, e in ipairs(world.enemies) do -- keep away from every enemy, not only the target
    local d = math.sqrt((e.x - x) ^ 2 + (e.y - y) ^ 2)
    if d < 150 then cost = cost + (150 - d) * 0.6 end
  end
  local edge = math.min(x, y, world.width - x, world.height - y)
  if edge < 70 then cost = cost + (70 - edge) * 0.5 end
  return cost
end

-- Picks the turn, throttle and boost with the lowest cost
local function drive(input, goal, world)
  local me = input.self
  if input.frame >= mood.until_frame then
    mood.throttle = math.random() < 0.7 and 100 or 0
    mood.turn = math.random(-1, 1) * 100
    mood.until_frame = input.frame + math.random(8, 24)
  end
  if me.boost_left <= 1 then boost_locked = true elseif me.boost_left >= 100 then boost_locked = false end
  local bullets = threats(input)
  local best = { cost = math.huge }
  for _, turn in ipairs({ -100, -50, 0, 50, 100 }) do
    for _, speed in ipairs({ 0, 5, 15 }) do
      local boost = speed == 15
      if not boost or (not boost_locked and me.boost_left > 6) then
        local damage, x1, y1, x, y = simulate(me, turn, speed, bullets, world)
        local cost = damage * 100 + position_cost(x, y, me, goal, world)
        if boost then cost = cost + (goal.range and 25 or 60) end -- keep the reserve for dodging
        if goal.range then -- the mood only matters while someone can shoot at us
          if (speed > 0) ~= (mood.throttle > 0) then cost = cost + 10 end
          if turn * mood.turn < 0 then cost = cost + 6 end
        end
        if cost < best.cost then
          best = { cost = cost, turn = turn, throttle = speed > 0 and 100 or 0, boost = boost, x = x1, y = y1 }
        end
      end
    end
  end
  return best
end

-- Aims the turret at `target` from (px, py), our position after this frame's move, and decides
-- which weapon fires. Returns the keys `aim`, `cannon` and `machine_gun`.
local function shoot(me, target, px, py, world)
  local cannon_first = me.cannon.wait <= me.machine_gun.wait
  local weapon = cannon_first and "cannon" or "machine_gun"
  local x, y, k = intercept(px, py, target, SPEED[weapon], world)
  if not x then return { aim = math.deg(math.atan(target.y - py, target.x - px)) } end
  local aim = math.deg(math.atan(y - py, x - px))
  local out = { aim = aim }
  local off = math.abs((me.turret - aim + 180) % 360 - 180)
  local still = target.vx == 0 and target.vy == 0
  -- A far cannon shot at a moving target is too easy to dodge, and the next one is 5 seconds away
  local in_range = still or k <= (weapon == "cannon" and 15 or 14)
  if me[weapon].wait == 0 and off <= 17.5 and in_range and clear_shot(px, py, x, y, world.obstacles) then
    out[weapon] = true
  end
  return out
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

-- Driving, aiming and firing cannon and machine gun
local function act(input)
  local me = input.self
  local world = {
    width = input.field.width,
    height = input.field.height,
    obstacles = input.obstacles,
    enemies = input.enemies,
  }
  observe(input)
  local target = pick_target(me, input.enemies)
  local goal
  if target then
    -- Nothing to shoot with for a while: stay farther away, where bullets are easier to dodge
    local reloading = me.cannon.wait > 40 and me.machine_gun.wait > 40
    goal = { x = target.x, y = target.y, range = reloading and 340 or 230 }
    progress.frame, progress.dist = input.frame, math.huge
  else
    local x, y = search_goal(input)
    goal = { x = x, y = y }
  end
  local move = drive(input, goal, world)
  local out = target and shoot(me, target, move.x, move.y, world) or {}
  out.turn, out.throttle, out.boost = move.turn, move.throttle, move.boost
  return out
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
  out.missile = #input.enemies > 0 -- the turret already aims at the target, and the missile homes
  out.melee = in_reach(me, input.enemies)
  out.shield = threatened(me, input.bullets)
  shoot_missiles(me, input.bullets, out)
  if obstacle_near(me, input.obstacles) then out.missile = false end
  return seek_pack(input, out)
end
