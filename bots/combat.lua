-- Strong combat bot based on the starter script.
-- Also fires homing missiles at an enemy in view, strikes an enemy in reach and raises the shield
-- against a shell or missile that comes at its front.
-- Globals keep their values between frames.

local BULLET_SPEED = 420 -- Tune to match your game's projectile speed (units/sec)
local DT = 1 / 20 -- Fallback frame delta if input.dt is absent

local enemy_history = {} -- [id] = { x, y, vx, vy, seen_frame }
local frame_count = 0

local detour_frames = 0
local detour_sign = 1
local stuck_streak = 0
local strafe_dir = 1
local strafe_timer = 0

local function clamp(val, lo, hi)
	if val < lo then
		return lo
	end
	if val > hi then
		return hi
	end
	return val
end

local function normalize_angle(a)
	return (a + math.pi) % (2 * math.pi) - math.pi
end

-- Returns turn command in -100..100 for a desired world angle
local function turn_toward_angle(me, desired_angle)
	local diff = normalize_angle(desired_angle - me.angle)
	return clamp(diff / (math.pi / 20) * 100, -100, 100)
end

local function turn_to(me, x, y)
	return turn_toward_angle(me, math.atan(y - me.y, x - me.x))
end

-- Estimate enemy velocities from consecutive frames
local function update_enemies(enemies, dt)
	frame_count = frame_count + 1
	local active_ids = {}

	for i, e in ipairs(enemies) do
		local id = e.id or i
		active_ids[id] = true

		local prev = enemy_history[id]
		local vx, vy = e.vx or 0, e.vy or 0

		if not e.vx and prev and (frame_count - prev.seen_frame) <= 3 then
			local span = math.max(1, frame_count - prev.seen_frame) * dt
			local raw_vx = (e.x - prev.x) / span
			local raw_vy = (e.y - prev.y) / span
			-- Smooth velocity to reduce jitter
			vx = (prev.vx or raw_vx) * 0.5 + raw_vx * 0.5
			vy = (prev.vy or raw_vy) * 0.5 + raw_vy * 0.5
		end

		enemy_history[id] = {
			x = e.x,
			y = e.y,
			vx = vx,
			vy = vy,
			seen_frame = frame_count,
		}
		e._id = id
		e._vx = vx
		e._vy = vy
	end

	for id, rec in pairs(enemy_history) do
		if not active_ids[id] and (frame_count - rec.seen_frame) > 40 then
			enemy_history[id] = nil
		end
	end
end

-- Iterative lead-aim point
local function predict_aim_point(me, e)
	local tx, ty = e.x, e.y
	local vx, vy = e._vx or 0, e._vy or 0

	for _ = 1, 3 do
		local dist = math.sqrt((tx - me.x) ^ 2 + (ty - me.y) ^ 2)
		local t = dist / math.max(1, BULLET_SPEED)
		tx = e.x + vx * t
		ty = e.y + vy * t
	end

	return tx, ty
end

-- Score targets: prefer closer, already-aligned, and lower-HP enemies
local function pick_target(me, enemies)
	local best_enemy = nil
	local best_score = math.huge

	for _, e in ipairs(enemies) do
		local dx, dy = e.x - me.x, e.y - me.y
		local dist = math.sqrt(dx * dx + dy * dy)
		local angle_diff = math.abs(normalize_angle(math.atan(dy, dx) - me.angle))
		local hp_factor = (e.hp or 100) / 100

		local score = dist * (0.65 + 0.35 * hp_factor) + angle_diff * 140
		if score < best_score then
			best_score = score
			best_enemy = e
		end
	end

	return best_enemy, best_score
end

local function pick_search_goal(me, field)
	local margin = 120
	local w = (field and field.width) or 1000
	local h = (field and field.height) or 1000
	local gx = math.random(margin, math.max(margin + 1, w - margin))
	local gy = math.random(margin, math.max(margin + 1, h - margin))
	return gx, gy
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
	local dt = input.dt or DT
	local enemies = input.enemies or {}

	update_enemies(enemies, dt)

	-- Detect getting stuck against walls or obstacles
	local moved_sq = last_x and ((me.x - last_x) ^ 2 + (me.y - last_y) ^ 2) or math.huge
	last_x, last_y = me.x, me.y

	if moved_sq < 1.2 then
		stuck_streak = stuck_streak + 1
	else
		stuck_streak = math.max(0, stuck_streak - 1)
	end

	local target = pick_target(me, enemies)

	if stuck_streak >= 4 and detour_frames <= 0 then
		detour_frames = 35
		detour_sign = -detour_sign
		stuck_streak = 0
		goal_x, goal_y = pick_search_goal(me, input.field)
		wait = 120
	end

	if detour_frames > 0 then
		detour_frames = detour_frames - 1
		local wall_push_x = (input.field and input.field.width or 1000) * 0.5
		local wall_push_y = (input.field and input.field.height or 1000) * 0.5
		local base_turn = turn_to(me, wall_push_x, wall_push_y)
		return {
			throttle = 100,
			turn = clamp(base_turn + detour_sign * 45, -100, 100),
			cannon = false,
			machine_gun = false,
		}
	end

	-- Search mode when no enemy is visible
	if not target then
		wait = (wait or 0) - 1
		if not goal_x or wait <= 0 or (goal_x - me.x) ^ 2 + (goal_y - me.y) ^ 2 < 110 ^ 2 then
			goal_x, goal_y = pick_search_goal(me, input.field)
			wait = 180
		end
		return {
			throttle = 100,
			turn = turn_to(me, goal_x, goal_y),
			cannon = false,
			machine_gun = false,
		}
	end

	-- Combat mode: lead-aim + distance-aware strafing
	local aim_x, aim_y = predict_aim_point(me, target)
	local aim_angle = math.atan(aim_y - me.y, aim_x - me.x)
	local aim_diff = normalize_angle(aim_angle - me.angle)
	local turn = clamp(aim_diff / (math.pi / 20) * 100, -100, 100)

	local dist = math.sqrt((target.x - me.x) ^ 2 + (target.y - me.y) ^ 2)

	strafe_timer = strafe_timer - 1
	if strafe_timer <= 0 then
		strafe_dir = -strafe_dir
		strafe_timer = math.random(18, 40)
	end

	-- Keep a healthy engagement band (avoid hugging obstacles or sitting still)
	local throttle = 65
	if dist < 140 then
		throttle = -40
	elseif dist > 380 then
		throttle = 100
	else
		-- Slight lateral bias when reasonably aligned
		if math.abs(aim_diff) < 0.35 then
			turn = clamp(turn + strafe_dir * 18, -100, 100)
		end
	end

	-- Tighter tolerance at long range, slightly looser up close
	local aim_tolerance = clamp(0.09 * (260 / math.max(120, dist)), 0.04, 0.14)
	local aimed = math.abs(aim_diff) <= aim_tolerance

	return {
		turn = turn,
		throttle = throttle,
		cannon = aimed,
		machine_gun = aimed or (math.abs(aim_diff) <= aim_tolerance * 1.6 and dist < 320),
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
	out.missile = #input.enemies > 0 -- the missile homes, so no aiming is needed
	out.melee = in_reach(me, input.enemies)
	out.shield = threatened(me, input.bullets)
	shoot_missiles(me, input.bullets, out)
	if obstacle_near(me, input.obstacles) then out.missile = false end
	return seek_pack(input, out)
end
