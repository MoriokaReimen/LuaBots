-- Ace: dodges bullets, missiles and strikes by simulating its own moves 14 frames ahead, keeps 300 away from its target
-- and fires only shots that are predicted to hit.
-- Raises the shield against a shell or missile that comes at its front, and shoots at missiles that come at it.
-- Dodging, leading shots and the choice of the move work the same in all bots with `simulate`; `plan` is what differs.
-- Variables outside functions keep their values between frames.
local PI = math.pi
local R = 24 -- robot radius
local DT = 0.05 -- seconds per frame
local HORIZON = 14 -- frames simulated ahead for every candidate move
local CONE = PI / 3 -- half width of the front that the strike and the shield cover
-- Weights of a candidate move: 1 HP of bullet damage counts CARE, a strike that hits us FEAR per HP, and one we land RAGE
local CARE, FEAR, RAGE = 2, 2.5, 0.6
local DAMAGE = { cannon = 20, machine_gun = 2, missile = 25 }
local WAYPOINTS = {
  { 280, 280 }, { 960, 300 }, { 1640, 280 }, { 1620, 720 }, { 1640, 1160 }, { 960, 1140 }, { 280, 1160 }, { 300, 720 },
  { 960, 720 },
}

local seen = {} -- [id] = what we know about an enemy
local packs = {} -- health packs seen and not known to be gone
local boost_locked = false
local waypoint, waypoint_since = nil, 0
local detour = { until_frame = 0 }
local progress = { frame = 0, dist = math.huge }
local last_hp = 100

-- The angle `a` in -pi..pi
local function wrap(a) return (a + PI) % (2 * PI) - PI end
local function clamp(v, lo, hi) return v < lo and lo or (v > hi and hi or v) end
local function dist(a, b) return math.sqrt((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2) end

-- Squared distance from the point (cx, cy) to the segment that starts at (px, py) and goes (dx, dy)
local function seg_d2(px, py, dx, dy, cx, cy)
  local l2 = dx * dx + dy * dy
  local t = l2 > 0 and ((cx - px) * dx + (cy - py) * dy) / l2 or 0
  if t < 0 then t = 0 elseif t > 1 then t = 1 end
  local ex, ey = px + dx * t - cx, py + dy * t - cy
  return ex * ex + ey * ey
end

-- Where on the segment (0 to 1) from (px, py) to (qx, qy) the obstacle `o` starts; nil when it is not touched
local function enters(px, py, qx, qy, o)
  local t0, t1 = 0, 1
  local dx, dy = qx - px, qy - py
  if dx == 0 then
    if px < o.x or px > o.x + o.width then return nil end
  else
    local a, b = (o.x - px) / dx, (o.x + o.width - px) / dx
    if a > b then a, b = b, a end
    t0, t1 = math.max(t0, a), math.min(t1, b)
  end
  if dy == 0 then
    if py < o.y or py > o.y + o.height then return nil end
  else
    local a, b = (o.y - py) / dy, (o.y + o.height - py) / dy
    if a > b then a, b = b, a end
    t0, t1 = math.max(t0, a), math.min(t1, b)
  end
  return t0 <= t1 and t0 or nil
end

-- Whether no obstacle is between (px, py) and (qx, qy)
local function clear_shot(px, py, qx, qy, obstacles)
  for i = 1, #obstacles do
    if enters(px, py, qx, qy, obstacles[i]) then return false end
  end
  return true
end

-- The distance from (x, y) to the obstacle `o`
local function obstacle_gap(x, y, o)
  return math.sqrt((x - clamp(x, o.x, o.x + o.width)) ^ 2 + (y - clamp(y, o.y, o.y + o.height)) ^ 2)
end

-- Whether a robot centered on (x, y) would overlap an obstacle, or an enemy after `k` frames
local function blocked(x, y, k, world)
  for i = 1, #world.near do
    local o = world.near[i]
    local dx = x - (x < o.x and o.x or (x > o.x2 and o.x2 or x))
    local dy = y - (y < o.y and o.y or (y > o.y2 and o.y2 or y))
    if dx * dx + dy * dy < R * R then return true end
  end
  for i = 1, #world.close do
    local p = world.close[i].path[k]
    local dx, dy = x - p.x, y - p.y
    if dx * dx + dy * dy < 4 * R * R then return true end
  end
  return false
end

-- Where the enemy `e` will be after 0 to `n` frames: on a circle when it is turning, else straight on
local function path_of(e, n, world)
  local path = { [0] = { x = e.x, y = e.y, angle = e.angle } }
  local x, y, step = e.x, e.y, math.sqrt(e.vx * e.vx + e.vy * e.vy) * DT
  local heading = step > 0 and math.atan(e.vy, e.vx) or e.angle
  for k = 1, n do
    local a = heading + e.omega * k
    x = clamp(x + math.cos(a) * step, R, world.width - R)
    y = clamp(y + math.sin(a) * step, R, world.height - R)
    path[k] = { x = x, y = y, angle = e.angle + e.omega * k }
  end
  return path
end

-- Remembers every enemy in view and works out what the game does not tell: how fast it turns and when its
-- strike is ready again
local function observe(input, world)
  local me, frame = input.self, input.frame
  local lost = last_hp - me.hp
  last_hp = me.hp
  for _, e in ipairs(input.enemies) do
    local old = seen[e.id] or { strike = 0, frame = -9 }
    e.omega = old.frame == frame - 1 and wrap(e.angle - old.angle) or 0
    e.strike = old.strike
    e.d = dist(e, me)
    if lost >= 30 and e.d < 100 and math.abs(wrap(math.atan(me.y - e.y, me.x - e.x) - e.angle)) < 1.4 then
      e.strike = frame + 39
    end
    seen[e.id] = { x = e.x, y = e.y, angle = e.angle, frame = frame, strike = e.strike }
    e.path = path_of(e, 30, world)
  end
  -- Packs
  for i = #packs, 1, -1 do
    if dist(packs[i], me) < input.view_radius - 20 or frame - packs[i].frame > 600 then table.remove(packs, i) end
  end
  for _, p in ipairs(input.packs) do
    local known = false
    for _, q in ipairs(packs) do
      if q.x == p.x and q.y == p.y then known, q.frame = true, frame end
    end
    if not known then packs[#packs + 1] = { x = p.x, y = p.y, frame = frame } end
  end
end

-- Bullets of other robots that can reach us within the horizon, with their step per frame
local function threats(input)
  local me, list = input.self, {}
  local reach = (R + 15 * HORIZON) ^ 2
  for _, b in ipairs(input.bullets) do
    if b.owner ~= me.id and #list < 30 then
      local vx, vy = b.vx * DT, b.vy * DT
      if b.type == "missile" or seg_d2(b.x, b.y, vx * HORIZON, vy * HORIZON, me.x, me.y) < reach then
        local life = HORIZON
        if b.type ~= "missile" then
          for _, o in ipairs(input.obstacles) do
            local t = enters(b.x, b.y, b.x + vx * HORIZON, b.y + vy * HORIZON, o)
            if t then life = math.min(life, math.ceil(t * HORIZON)) end
          end
        end
        list[#list + 1] = {
          x = b.x, y = b.y, vx = vx, vy = vy, damage = DAMAGE[b.type] or 2, life = life,
          heading = b.type == "missile" and math.atan(vy, vx) or nil,
        }
      end
    end
  end
  return list
end

-- Simulates `turn` for `n` frames and then `turn2`, at `speed` per frame. Returns the harm: damage from the
-- bullets and the strikes of enemies, less what our own strike deals; then the positions after the first
-- frame and at the end.
local function simulate(me, turn, turn2, n, speed, bullets, world)
  local x, y, angle = me.x, me.y, me.angle
  local x1, y1, a1
  local harm = 0
  local hit, struck, our_strike = {}, {}, false
  local mx, my, mh = {}, {}, {}
  local guard = me.shield_wait == 0 and speed <= 5
  for k = 1, HORIZON do
    angle = angle + (k <= n and turn or turn2) * PI / 2000
    if speed > 0 then
      local nx = clamp(x + math.cos(angle) * speed, R, world.width - R)
      if not blocked(nx, y, k, world) then x = nx end
      local ny = clamp(y + math.sin(angle) * speed, R, world.height - R)
      if not blocked(x, ny, k, world) then y = ny end
    end
    if k == 1 then x1, y1, a1 = x, y, angle end
    for i = 1, #bullets do
      local b = bullets[i]
      if not hit[i] and k <= b.life then
        local bx, by, vx, vy = b.x + b.vx * (k - 1), b.y + b.vy * (k - 1), b.vx, b.vy
        if b.heading then -- a missile turns toward us
          bx, by = mx[i] or b.x, my[i] or b.y
          local h = mh[i] or b.heading
          h = h + clamp(wrap(math.atan(y - by, x - bx) - h), -PI / 30, PI / 30)
          vx, vy = math.cos(h) * 12, math.sin(h) * 12
          mx[i], my[i], mh[i] = bx + vx, by + vy, h
        end
        if seg_d2(bx, by, vx, vy, x, y) < 729 then -- a robot's radius and a little more
          hit[i] = true
          local d = b.damage * (1 + 1 / k) -- sooner is worse: less time to change the plan
          if guard and math.abs(wrap(math.atan(by - y, bx - x) - angle)) < 1 then d = d * (b.damage > 2 and 0 or 0.4) end
          harm = harm + d * CARE
        end
      end
    end
    for i = 1, #world.close do
      local e = world.close[i]
      local p = e.path[k]
      local dx, dy = p.x - x, p.y - y
      if dx * dx + dy * dy <= 6400 then
        local dir = math.atan(dy, dx)
        if not struck[i] and world.frame + k > e.strike and math.abs(wrap(dir + PI - p.angle)) <= CONE + 0.2 then
          struck[i] = true
          harm = harm + 30 * FEAR * (1.3 - k / HORIZON)
        end
        if not our_strike and k > me.melee.wait and math.abs(wrap(dir - angle)) <= CONE then
          our_strike = true
          harm = harm - 30 * RAGE * (1.3 - k / HORIZON)
        end
      end
    end
  end
  return harm, x1, y1, a1, x, y, angle
end

-- Where to drive while nothing else is to be done
local function search_goal(input)
  local me, frame = input.self, input.frame
  if frame < detour.until_frame then return detour.x, detour.y end
  local gx, gy, newest = nil, nil, frame - 400
  for _, s in pairs(seen) do
    if dist(s, me) < 300 and s.frame < frame then
      s.frame = -999 -- we are there and it is not
    elseif s.frame > newest then
      gx, gy, newest = s.x, s.y, s.frame
    end
  end
  if not gx then
    if not waypoint then
      local best = math.huge
      for i, p in ipairs(WAYPOINTS) do
        local d = (p[1] - me.x) ^ 2 + (p[2] - me.y) ^ 2
        if d < best then waypoint, best = i, d end
      end
    end
    local p = WAYPOINTS[waypoint]
    if (p[1] - me.x) ^ 2 + (p[2] - me.y) ^ 2 < 60 ^ 2 or frame - waypoint_since > 400 then
      waypoint = waypoint % #WAYPOINTS + 1
      waypoint_since = frame
      p = WAYPOINTS[waypoint]
    end
    gx, gy = p[1], p[2]
  end
  return gx, gy
end

-- Leaves for a random place when 2 seconds brought us no nearer to the goal
local function unstick(input, gx, gy)
  local me, frame = input.self, input.frame
  local d = math.sqrt((gx - me.x) ^ 2 + (gy - me.y) ^ 2)
  if frame - progress.frame >= 40 then
    if d > progress.dist - 40 and frame - progress.frame < 45 then
      detour.x = clamp(me.x + math.random(-350, 350), 60, input.field.width - 60)
      detour.y = clamp(me.y + math.random(-350, 350), 60, input.field.height - 60)
      detour.until_frame = frame + 50
    end
    progress.frame, progress.dist = frame, d
  end
end

-- How bad the end position of a candidate move is, apart from harm
local function position_cost(x, y, angle, me, goal, world)
  local d = math.sqrt((goal.x - x) ^ 2 + (goal.y - y) ^ 2)
  local cost
  if goal.range then
    cost = math.abs(d - goal.range)
    local off = math.abs(wrap(math.atan(goal.y - y, goal.x - x) - angle))
    cost = cost + off * goal.face
  else
    cost = d
    cost = cost + math.abs(wrap(math.atan(goal.y - y, goal.x - x) - angle)) * 10
  end
  for _, e in ipairs(world.enemies) do
    if e ~= goal.target then
      local p = e.path[HORIZON]
      local gap = math.sqrt((p.x - x) ^ 2 + (p.y - y) ^ 2)
      if gap < 300 then cost = cost + (300 - gap) * 0.6 end -- keep away from everyone but the target
    end
  end
  local edge = math.min(x, y, world.width - x, world.height - y)
  if edge < 70 then cost = cost + (70 - edge) * 0.5 end
  return cost
end

local TURNS = { -100, -50, 0, 50, 100 }

-- The turn, throttle and boost with the lowest cost, and where they bring us in this frame
local function drive(input, goal, world)
  local me = input.self
  if me.boost_left <= 0.5 then boost_locked = true elseif me.boost_left >= 100 then boost_locked = false end
  local can_boost = not boost_locked and me.boost_left > 0.5
  local bullets = threats(input)
  local best = { cost = math.huge }
  for _, speed in ipairs({ 0, 5, 15 }) do
    if speed < 15 or can_boost then
      for _, turn in ipairs(TURNS) do
        for _, turn2 in ipairs({ turn, 0 }) do
          if turn2 == turn or turn ~= 0 then
            local harm, x1, y1, a1, x, y, a = simulate(me, turn, turn2, 5, speed, bullets, world)
            local cost = harm * 10 + position_cost(x, y, a, me, goal, world)
            if speed == 15 then cost = cost + goal.thrift * (2 - me.boost_left / 100) end
            if cost < best.cost then
              best = { cost = cost, turn = turn, throttle = speed > 0 and 100 or 0, boost = speed == 15, x = x1, y = y1, angle = a1 }
            end
          end
        end
      end
    end
  end
  return best
end

-- Aim point and flight time (frames) of a bullet of `speed` per frame fired from (px, py) at the enemy `e`
local function intercept(px, py, e, speed)
  for k = 1, 30 do
    local p = e.path[k]
    if math.sqrt((p.x - px) ^ 2 + (p.y - py) ^ 2) <= speed * k + R / 2 then return p.x, p.y, k end
  end
  return nil
end

-- Aims at `target` from where we are after this frame's move and fires what will probably hit
local function shoot(me, target, move, world, out)
  local d1 = math.sqrt((target.path[1].x - move.x) ^ 2 + (target.path[1].y - move.y) ^ 2)
  local still = target.vx == 0 and target.vy == 0
  local slow = target.vx ^ 2 + target.vy ^ 2 < 110 ^ 2
  local cannon = me.cannon.wait == 0 or me.machine_gun.wait > me.cannon.wait
  local x, y, k = intercept(move.x, move.y, target, cannon and 20 or 30)
  if not x then x, y, k = target.x, target.y, 99 end
  local aim = math.atan(y - move.y, x - move.x)
  out.aim = math.deg(aim)
  local turret = math.rad(me.turret)
  local after = turret + clamp(wrap(aim - turret), -PI / 10, PI / 10) -- the turret after this frame's turn
  local miss = math.abs(wrap(aim - after)) * math.sqrt((x - move.x) ^ 2 + (y - move.y) ^ 2)
  if miss < R * 0.8 and clear_shot(move.x, move.y, x, y, world.obstacles) then
    out.cannon = k <= (still and 20 or (slow and 12 or 7))
    out.machine_gun = k <= (still and 13 or 12)
  end
  -- a missile follows its target, so the direction needs to be only roughly right
  local safe = d1 < 110
  if not safe then
    safe = true
    for _, o in ipairs(world.obstacles) do
      if obstacle_gap(move.x, move.y, o) < 90 then safe = false end
    end
  end
  out.missile = safe and d1 <= 300 and math.abs(wrap(aim - after)) < 0.5
    and clear_shot(move.x, move.y, target.path[1].x, target.path[1].y, world.obstacles)
end

-- Whether an enemy is in the reach of a strike after this frame's move. A little generous: a wasted strike costs
-- less than a late one
local function strike(me, move, world)
  for _, e in ipairs(world.enemies) do
    local p = e.path[1]
    local dx, dy = p.x - move.x, p.y - move.y
    if dx * dx + dy * dy <= 84 ^ 2 and math.abs(wrap(math.atan(dy, dx) - move.angle)) <= CONE + 0.05 then return true end
  end
  return false
end

-- Whether (x, y) is within 60 degrees of the hull's direction: the front, which the strike and the shield cover
local function in_front(me, x, y)
  local off = (math.atan(y - me.y, x - me.x) - me.angle + math.pi) % (2 * math.pi) - math.pi
  return math.abs(off) <= math.pi / 3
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
    out.boost = math.abs(diff) < 0.5 -- the quicker we are there, the fewer hits we take on the way
  end
  return out
end

-- Decides what to fight and where to drive. Returns the goal and the target, which is nil when no enemy is in view.
-- goal.range: the distance to keep; nil: drive right there. goal.thrift: what boosting costs. goal.face: what
-- pointing the hull away from the goal costs.
local function plan(input)
  local me = input.self
  local target, best = nil, math.huge
  for _, e in ipairs(input.enemies) do
    local score = e.d + e.hp * 1.5
    if score < best then target, best = e, score end
  end
  local pack, near = nil, math.huge
  for _, p in ipairs(packs) do
    local d = dist(p, me)
    if d < near then pack, near = p, d end
  end
  if pack and me.hp < 100 and near < (100 - me.hp) * 8 and not (target and target.d < 90) then
    return { x = pack.x, y = pack.y, thrift = 30 }, target
  end
  if target then
    local range = 300
    local p = target.path[8] -- where it will be, not where it is
    return { x = p.x, y = p.y, range = range, face = 0, thrift = 5, target = target }, target
  end
  local x, y = search_goal(input)
  unstick(input, x, y)
  return { x = x, y = y, thrift = 60 }, nil
end

function update(input)
  local me = input.self
  local world = { width = input.field.width, height = input.field.height, obstacles = input.obstacles,
    enemies = input.enemies, near = {}, close = {}, frame = input.frame }
  observe(input, world)
  for _, o in ipairs(input.obstacles) do
    if obstacle_gap(me.x, me.y, o) < 240 then
      world.near[#world.near + 1] = { x = o.x, y = o.y, x2 = o.x + o.width, y2 = o.y + o.height }
    end
  end
  for _, e in ipairs(input.enemies) do
    if e.d < 330 then world.close[#world.close + 1] = e end
  end
  local goal, target = plan(input, world)
  local move = drive(input, goal, world)
  local out = { turn = move.turn, throttle = move.throttle, boost = move.boost }
  if target then shoot(me, target, move, world, out) end
  for _, o in ipairs(input.obstacles) do
    if obstacle_gap(me.x, me.y, o) < 90 then out.missile = false end
  end
  out.melee = strike(me, move, world)
  out.shield = threatened(me, input.bullets)
  shoot_missiles(me, input.bullets, out)
  return seek_pack(input, out)
end
