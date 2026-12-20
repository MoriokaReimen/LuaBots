-- =========================================================
-- HOW TO PROGRAM YOUR ROBOT
-- =========================================================
-- Scroll with the mouse wheel. Press Docs again to close.
-- The code on the left stays yours; this text is read-only.
--
-- CONTENTS
--    1. Your first robot
--    2. The buttons of this screen
--    3. Lua in five minutes
--    4. Frames, update and memory
--    5. The field and its angles
--    6. What update returns
--    7. What update receives: input
--    8. Moving and boost
--    9. The turret and aiming
--   10. Cannon, machine gun and missile
--   11. The strike
--   12. The shield
--   13. Health packs
--   14. Recipes
--   15. Finding mistakes
--   16. Lua libraries and limits
--   17. How a match ends
--   18. A complete robot

-- =========================================================
-- 1. YOUR FIRST ROBOT
-- =========================================================
-- A robot is a Lua program with one function: update. The
-- game calls it 20 times per second. It returns a table
-- that says what the robot does next. This is a whole
-- robot:
--
--     function update(input)
--       return { throttle = 50, turn = 20 }
--     end
--
-- It drives in a circle at half speed. Type it on the left
-- in place of the code there and press Play. Your robot is
-- the blue one. Press Escape to come back here.
--
-- A robot that fights looks at `input`, which tells what
-- the robot sees. This one turns its gun to an enemy and
-- shoots:
--
--     function update(input)
--       local me = input.self
--       local enemy = input.enemies[1]
--       if not enemy then
--         return { throttle = 100, turn = 10 }
--       end
--       local dx = enemy.x - me.x
--       local dy = enemy.y - me.y
--       return {
--         aim = math.deg(math.atan(dy, dx)),
--         machine_gun = true,
--       }
--     end
--
-- No enemy in view: drive in a wide circle and search.
-- An enemy in view: stand still, aim at it and fire.
--
-- Change one thing at a time and press Play again. The rest
-- of this guide explains every part.

-- =========================================================
-- 2. THE BUTTONS OF THIS SCREEN
-- =========================================================
--   Build  Checks the code without starting a match. The
--          line at the bottom shows `build ok` or the first
--          mistake, mostly with its line number.
--   Save   Writes the code to its file: player.lua, or the
--          file that you loaded last.
--   Load   Opens a file in place of the code. It does not
--          ask first, so save your code before.
--   Play   Does what Build does, then starts a match with
--          your code. It does not save the code.
--   Docs   Shows and hides this guide.
--
-- The game opens player.lua by itself when it starts. The
-- web version keeps the code that you saved last in your
-- browser and opens that. Files can work differently there.
--
-- Keys: Ctrl+C, Ctrl+X and Ctrl+V copy, cut and paste,
-- Ctrl+A selects all, Ctrl+Z and Ctrl+Y undo and redo.
-- One second after you stop typing, the code is formatted.

-- =========================================================
-- 3. LUA IN FIVE MINUTES
-- =========================================================
-- Two dashes start a comment. Lua ignores it up to the end
-- of the line. All of this guide up to section 18 is one.
--
-- VARIABLES hold values. `local` keeps a variable inside
-- its function or block. `nil` means "no value".
--
--     local speed = 80
--     local name = "Rusty"
--     local ready = true
--
-- CONDITIONS. Equal is ==, not equal is ~=. Combine tests
-- with `and`, `or` and `not`. nil and false count as false,
-- everything else as true, even 0.
--
--     if me.hp < 30 and not me.shield then
--       speed = 100
--     elseif me.hp < 60 then
--       speed = 70
--     else
--       speed = 40
--     end
--
-- TABLES hold everything else. A table can have named
-- values, or a list of values numbered from 1.
--
--     local point = { x = 100, y = 200 }
--     point.x = point.x + 50
--     local list = { "a", "b", "c" }
--     local first = list[1]
--     local count = #list
--
-- LOOPS. `ipairs` walks through a list in order.
--
--     for index, enemy in ipairs(input.enemies) do
--       print(index, enemy.hp)
--     end
--     for i = 1, 10 do
--       print(i)
--     end
--
-- FUNCTIONS give a name to a piece of work. Write a local
-- function above the place that uses it.
--
--     local function double(n)
--       return n * 2
--     end
--
-- NUMBERS: + - * / as usual, // divides and rounds down,
-- % is the remainder, ^ is the power (n ^ 2 is n * n).

-- =========================================================
-- 4. FRAMES, UPDATE AND MEMORY
-- =========================================================
-- A match runs in frames of 0.05 seconds:
--
--   20 frames = 1 second     frames = seconds * 20
--
-- The code outside of functions runs once, before the
-- match. Then, in every frame:
--
--   1. The game calls update(input) of every robot. All
--      robots see the field as it was at the frame's start.
--   2. Every robot turns, turns its turret and then moves.
--      Health packs are picked up.
--   3. Every robot fires and strikes.
--   4. All bullets fly on and hit.
--   5. All damage counts at once. Robots with 0 HP (hit
--      points) are destroyed.
--
-- MEMORY. `input` is a new table in every frame, and a
-- local variable inside update is gone when update returns.
-- To remember something, use a global variable, or a local
-- one that stands outside of update. Both keep their
-- values:
--
--     calls = 0
--
--     function update(input)
--       calls = calls + 1
--       if calls <= 40 then
--         return { throttle = 100 }
--       end
--       return { turn = 100 }
--     end
--
-- This one drives straight for 2 seconds, then spins.
-- Every match starts with fresh memory.

-- =========================================================
-- 5. THE FIELD AND ITS ANGLES
-- =========================================================
-- The field is 1920 wide and 1440 high. The point (0, 0) is
-- the TOP LEFT corner. x grows to the right, y grows DOWN.
--
--     (0, 0) ---------> x            270
--       |                             |
--       |                       180 --+-- 0
--       |                             |
--       v y                           90
--
-- Angle 0 points right, and angles grow clockwise: 90
-- degrees is down, 180 is left, 270 is up.
--
-- THE TRAP: there are two units for angles.
--
--   angle    the direction of the hull     RADIANS
--   turret   the direction of the turret   DEGREES
--   aim      your order to the turret      DEGREES
--
-- The hull is the body with the legs. Radians are what the
-- math functions of Lua use: a full turn is 2 * math.pi,
-- about 6.28. Convert with:
--
--     local degrees = math.deg(me.angle)
--     local radians = math.rad(me.turret)
--
-- `angle` is from 0 up to 2 * math.pi, `turret` from 0 up
-- to 360. The direction from you to a point is math.atan
-- with TWO values, y first. It gives radians:
--
--     local dx = enemy.x - me.x
--     local dy = enemy.y - me.y
--     local direction = math.atan(dy, dx)
--     local distance = math.sqrt(dx * dx + dy * dy)
--
-- WHAT IS ON THE FIELD. x and y of a robot are its center;
-- a robot is a circle with radius 24. There are 5 to 10
-- obstacles: rectangles with sides of 40 to 160. They are
-- at least 48 away from each other and from the edges, so
-- you always fit through. Obstacles stop robots and
-- bullets, never break, and do not hide anything from your
-- view.

-- =========================================================
-- 6. WHAT UPDATE RETURNS
-- =========================================================
-- A table with any of these keys. All of them are optional.
--
--   key          values         default   what it does
--   throttle     0 to 100       0         speed forward
--   turn         -100 to 100    0         turns the hull,
--                                         + is clockwise
--   aim          degrees        hull      turns the turret
--   cannon       true or false  false     fires a shell
--   machine_gun  true or false  false     fires a bullet
--   missile      true or false  false     fires a missile
--   melee        true or false  false     strikes
--   shield       true or false  false     raises the shield
--   boost        true or false  false     speed times 3
--
-- A key counts for one frame only. Return it again in every
-- frame in which you want it.
--
-- * Larger and smaller numbers are cut to the range, so
--   `turn = 500` is the same as `turn = 100`.
-- * `aim` takes any number: 450 and -270 both mean 90.
--   Without `aim` the turret turns to where the hull
--   points.
-- * Only `true` switches something on. 1 or "true" does
--   not.
-- * Text is not a number: `throttle = "50"` counts as 0.
-- * Asking for something that is not ready does nothing, so
--   `cannon = true` in every frame is fine.

-- =========================================================
-- 7. WHAT UPDATE RECEIVES: INPUT
-- =========================================================
-- You see everything within 400 of your center: robots by
-- their center, obstacles by their nearest point. Changing
-- `input` has no effect on the match.
--
-- input
--   frame         number of this frame; the first is 0
--   field         field.width is 1920, field.height is 1440
--   view_radius   400
--   self          your robot
--   enemies       list of the other robots in view
--   obstacles     list of the obstacles in view
--   packs         list of the health packs in view
--   bullets       list of the bullets in view
--
-- input.self
--   id            number of your robot: 1 in this game
--   x, y          position of the center
--   vx, vy        speed in x and y, in units per second, as
--                 moved in the last frame
--   angle         direction of the hull in RADIANS
--   turret        direction of the turret in DEGREES
--   hp            hit points: 100 at the start, the most
--                 you can have
--   boost_left    boost reserve in frames, 0 to 100
--   cannon        cannon.ammo: shots left
--                 cannon.wait: frames until it can fire,
--                 0 when it is ready
--   machine_gun   machine_gun.ammo and machine_gun.wait
--   missile       missile.ammo and missile.wait
--   melee         melee.wait; a strike needs no ammo
--   shield        true when it was up in the last frame
--   shield_time   time reserve in frames, 0 to 100
--   shield_strength   damage it can still take, 0 to 40
--   shield_wait   frames until you can raise it, 0 when it
--                 is ready
--
-- each of input.enemies (lowest id first)
--   id, x, y, vx, vy, angle, turret, hp, shield
--                 the same as in input.self
--
-- each of input.obstacles
--   x, y          the top left corner, not the center
--   width, height
--
-- each of input.packs (oldest first)
--   x, y
--
-- each of input.bullets (oldest first)
--   x, y          position
--   vx, vy        speed in x and y, in units per second
--   type          "cannon", "machine_gun" or "missile"
--   owner         id of the robot that fired it. Your own
--                 bullets are in the list too; they never
--                 hit you.
--
-- The lists are empty when nothing is in view. Then
-- input.enemies[1] is nil: test that before you use it.

-- =========================================================
-- 8. MOVING AND BOOST
-- =========================================================
-- A robot first turns its hull, then moves the way the hull
-- points. It cannot drive backward.
--
--                  per frame       per second
--   throttle 100   5 units         100 units
--   turn 100       9 degrees       180 degrees
--                  (pi / 20)       (pi)
--   with boost     15 units        300 units
--
-- Half the value gives half the effect. A full turn at
-- `turn = 100` takes 2 seconds, and crossing the field from
-- left to right about 19 seconds.
--
-- Walls, obstacles and other robots stop you without
-- damage. You slide along them when you come at a slant.
--
-- BOOST. `boost = true` makes you 3 times as fast and uses
-- 1 of the reserve per frame. The reserve is 100 at the
-- start: 5 seconds. Each frame without boost gives back
-- 0.5, so 10 seconds fill it up. A full reserve takes you
-- 1500 units far.
--
-- When the reserve falls to 0, boost is off until it is
-- full again: 10 seconds. Stop a little earlier and you can
-- boost again at any time:
--
--     out.boost = me.boost_left > 20
--
-- Boost also uses the reserve when you stand still.

-- =========================================================
-- 9. THE TURRET AND AIMING
-- =========================================================
-- The turret carries the cannon, the machine gun and the
-- missiles. It turns on its own: you can drive one way and
-- shoot another. Turning the hull does not turn it, but
-- without `aim` it goes back to where the hull points.
--
-- It turns up to 18 degrees per frame, the shorter way:
-- half a turn takes 10 frames, half a second.
--
--     local dx = enemy.x - me.x
--     local dy = enemy.y - me.y
--     out.aim = math.deg(math.atan(dy, dx))
--
-- Forgetting math.deg is the most common mistake: the gun
-- then always points almost to the right.
--
-- Wait until the turret has arrived, or you waste shots.
-- The remainder (%) makes 359 and 1 only 2 degrees apart:
--
--     local off = (me.turret - out.aim + 180) % 360 - 180
--     out.cannon = math.abs(off) < 3
--
-- At a distance of 400 a robot is about 3 degrees wide to
-- each side of its center, so 3 is a good limit.

-- =========================================================
-- 10. CANNON, MACHINE GUN AND MISSILE
-- =========================================================
--                   cannon    machine_gun  missile
--   damage          20        2            25
--   speed / second  400       600          240
--   speed / frame   20        30           12
--   next shot after 100       5            60 frames
--                   5 s       0.25 s       3 s
--   magazine        5         40           4 shots
--   reload          300       200          400 frames
--                   15 s      10 s         20 s
--
-- The last shot of a magazine starts the reload, which
-- fills the whole magazine. You cannot reload earlier. The
-- weapons do not wait for each other: fire all three at
-- once.
--
-- Shots start at your center and fly where the turret
-- points. They hit the first robot or obstacle in their
-- way. Shells and bullets fly up to the edge of the field.
--
-- THE MISSILE finds its own way. In each frame it turns up
-- to 6 degrees toward the nearest robot within 400 of it
-- that is not you. Nobody there: it flies straight on.
--
-- * A robot that it hits takes 25 damage, without a blast.
-- * It explodes after 60 frames (3 seconds) of flight, when
--   it meets an obstacle, and when it is shot down. The
--   blast does 10 damage to every robot within 60 of it.
--   THAT INCLUDES YOU: do not fire one at an obstacle that
--   is close to you.
-- * Shells, bullets and missiles of another robot can shoot
--   it down. It counts as a circle with radius 8. The
--   machine gun is the right weapon for that.

-- =========================================================
-- 11. THE STRIKE
-- =========================================================
-- `melee = true` strikes with the arms: 30 damage to EVERY
-- robot whose center is within 80 of yours and within 60
-- degrees of where your HULL points. The turret does not
-- matter. Neither shields nor obstacles stop it.
--
-- The next strike is ready 40 frames (2 seconds) later,
-- also when you hit nobody. So strike only in reach, and
-- turn the hull toward the enemy. Here `distance` is the
-- distance to the nearest enemy, as in recipe A:
--
--     out.melee = distance <= 80

-- =========================================================
-- 12. THE SHIELD
-- =========================================================
-- `shield = true` stops bullets, shells and missiles that
-- hit your FRONT: within 60 degrees of where the HULL
-- points. Hits from the side and from behind do full
-- damage. It does not stop strikes and the blast of
-- missiles.
--
-- While the shield is up you cannot fire, strike or boost.
--
-- It has two reserves:
--
--   shield_time      100   1 less per frame while it is up:
--                          5 seconds
--   shield_strength   40   less by the damage it stops: two
--                          cannon shells use it up
--
-- While it is down, each frame gives back 0.5 of the time
-- and 0.2 of the strength. When one of them falls to 0, the
-- shield reloads: you can raise it again 200 frames (10
-- seconds) later, and then both are full.
--
-- So raise it only when something dangerous is close.
-- Recipe G shows how.

-- =========================================================
-- 13. HEALTH PACKS
-- =========================================================
-- Every 200 frames (10 seconds) a pack appears at a random
-- place, the first one in frame 200. When 3 packs lie on
-- the field, no new one comes.
--
-- Drive to within 36 of it to pick it up. It gives 30 HP,
-- up to 100 in all. With 100 HP you still use it up. Packs
-- stay until someone takes them and stop no bullets.

-- =========================================================
-- 14. RECIPES
-- =========================================================
-- In the recipes, `me` is input.self and `out` is the table
-- that update returns. Put the functions above update.
-- Start with this frame and fill in the middle:
--
--     function update(input)
--       local me = input.self
--       local out = { throttle = 100 }
--       return out
--     end
--
-- A. THE NEAREST ENEMY. It also finds the nearest pack:
-- give it input.packs. The result is nil when the list is
-- empty.
--
--     local function nearest(me, list)
--       local best, best_distance = nil, math.huge
--       for _, thing in ipairs(list) do
--         local dx, dy = thing.x - me.x, thing.y - me.y
--         local distance = math.sqrt(dx * dx + dy * dy)
--         if distance < best_distance then
--           best, best_distance = thing, distance
--         end
--       end
--       return best, best_distance
--     end
--
-- In update:
--
--     local enemy, distance = nearest(me, input.enemies)
--     if enemy then
--       out.machine_gun = distance < 300
--     end
--
-- B. TURN THE HULL TOWARD A POINT. The third line picks the
-- shorter way; the last one turns radians into `turn`.
--
--     local function turn_to(me, x, y)
--       local want = math.atan(y - me.y, x - me.x)
--       local diff = want - me.angle
--       diff = (diff + math.pi) % (2 * math.pi) - math.pi
--       return diff / (math.pi / 20) * 100
--     end
--
-- In update, to drive to the middle of the field:
--
--     out.turn = turn_to(me, 960, 720)
--
-- C. AIM AHEAD of an enemy that moves. A shell needs time
-- to arrive, so aim where the enemy will be by then. 400 is
-- the speed of the cannon; take 600 for the machine gun.
--
--     local time = distance / 400
--     local x = enemy.x + enemy.vx * time
--     local y = enemy.y + enemy.vy * time
--     out.aim = math.deg(math.atan(y - me.y, x - me.x))
--
-- D. DO SOMETHING FOR A WHILE. Remember the frame in which
-- it ends. This changes the direction every 2 seconds:
--
--     change_at = 0
--     way = 30
--
--     function update(input)
--       if input.frame >= change_at then
--         change_at = input.frame + 40
--         way = -way
--       end
--       return { throttle = 100, turn = way }
--     end
--
-- E. GO AROUND OBSTACLES. Look at the point 60 ahead of
-- you. When an obstacle is there, turn until the way is
-- free, then drive straight on for a second.
--
--     local function blocked(me, obstacles)
--       local x = me.x + math.cos(me.angle) * 60
--       local y = me.y + math.sin(me.angle) * 60
--       for _, o in ipairs(obstacles) do
--         local right = o.x + o.width
--         local bottom = o.y + o.height
--         local dx = x - math.max(o.x, math.min(x, right))
--         local dy = y - math.max(o.y, math.min(y, bottom))
--         if dx * dx + dy * dy < 30 * 30 then
--           return true
--         end
--       end
--       return false
--     end
--
--     detour = 0
--
-- In update, after the last line that sets out.turn:
--
--     if blocked(me, input.obstacles) then
--       out.turn = 100
--       detour = 20
--     elseif detour > 0 then
--       out.turn = 0
--       detour = detour - 1
--     end
--
-- F. FETCH A HEALTH PACK when you are hurt. Uses A and B.
--
--     local pack = nearest(me, input.packs)
--     if pack and me.hp <= 70 then
--       out.turn = turn_to(me, pack.x, pack.y)
--       out.throttle = 100
--     end
--
-- G. RAISE THE SHIELD against shells and missiles that are
-- close and come nearer. The sum dx * vx + dy * vy is below
-- 0 when a bullet comes nearer. The shield stops only what
-- hits the front; the robot of section 18 tests that too.
--
--     for _, b in ipairs(input.bullets) do
--       local dx, dy = b.x - me.x, b.y - me.y
--       local close = dx * dx + dy * dy < 120 * 120
--       local comes = dx * b.vx + dy * b.vy < 0
--       local strong = b.type ~= "machine_gun"
--       local foreign = b.owner ~= me.id
--       if close and comes and strong and foreign then
--         out.shield = true
--       end
--     end
--
-- H. SEARCH. Nobody in view? The field is much larger than
-- your view, so keep moving. Drive to random points:
--
--     goal_x, goal_y = 960, 720
--
-- In update, before the fighting:
--
--     local dx, dy = goal_x - me.x, goal_y - me.y
--     if dx * dx + dy * dy < 150 * 150 then
--       goal_x = math.random(100, 1820)
--       goal_y = math.random(100, 1340)
--     end
--     out.turn = turn_to(me, goal_x, goal_y)

-- =========================================================
-- 15. FINDING MISTAKES
-- =========================================================
-- BEFORE THE MATCH: Build shows a mistake in the writing,
-- such as a missing `end`, with its line number:
--
--   player.lua:12: ...
--
-- IN THE MATCH: when update fails, your robot does nothing
-- in that frame, and the match goes on. A robot that stands
-- still without a reason has most likely failed. The usual
-- reason is the use of nil, such as enemy.x with no enemy.
--
-- WATCH VALUES with print. It writes one line of text, for
-- example "robot 1: hp 80". Not in every frame, or you get
-- 20 lines per second:
--
--     if input.frame % 20 == 0 then
--       print("hp", me.hp, "turret", me.turret)
--     end
--
-- The lines appear in the terminal from which you started
-- the game, not in the window. The first failure of your
-- robot in each match is written there too. The web version
-- does not show them.
--
-- NO TERMINAL? Let the robot show what it thinks: raise the
-- shield or stop when a condition is true.
--
-- COMPARE. Every match has a new random arena. Start the
-- game with --seed and a number to get the same arena in
-- every match. A match shows its seed at the bottom left.

-- =========================================================
-- 16. LUA LIBRARIES AND LIMITS
-- =========================================================
-- Your code runs as Lua 5.4. You can use the basic
-- functions (print, type, tostring, tonumber, pairs,
-- ipairs, select, error, assert and so on) and these
-- libraries:
--
--   math   string   table   coroutine   utf8
--
-- Useful in math: abs, min, max, floor, sqrt, sin, cos,
-- atan, deg, rad, pi, huge and random.
--
--     local side = math.random(1, 2)
--     local chance = math.random()
--     local safe = math.max(0, math.min(100, speed))
--
-- NOT available, they are nil:
--
--   load   loadfile   dofile   require   collectgarbage
--   setmetatable   getmetatable   pcall   xpcall
--   io   os   package   debug
--
-- LIMITS
--   * 1,000,000 Lua instructions in one call of update.
--     That is a lot: only an endless loop gets there. Each
--     coroutine that you create counts as 1,000.
--   * 16 MiB (megabytes) of memory.
--
-- Past a limit update fails like with any other mistake:
-- `instruction limit exceeded` or `memory limit exceeded`.
-- The limits hold for the code outside of functions too;
-- there, Build shows the message.

-- =========================================================
-- 17. HOW A MATCH ENDS
-- =========================================================
-- You fight 15 robots, and each one fights all the others.
--
-- * The last robot alive wins.
-- * When the last ones are destroyed in the same frame,
--   nobody wins.
-- * After 3600 frames (3 minutes) the robot with the most
--   HP wins. When several have the same most HP, it is a
--   draw between them.
--
-- When it is over for you, the button OK or Enter brings
-- you back to this screen, or you wait 30 seconds. Escape
-- does so at any time.
--
-- So staying alive with many HP is worth as much as
-- hitting: fetch packs, keep moving, and leave fights that
-- you lose.

-- =========================================================
-- 18. A COMPLETE ROBOT
-- =========================================================
-- From here on this is real code, not a comment. It is made
-- of the recipes of section 14. This whole guide is the
-- file bots/guide.lua of LuaBots: make a copy of it and
-- Load the copy to play with this robot. Ideas to make it
-- better:
--
-- * Shoot down missiles with the machine gun.
-- * Choose the weakest enemy in place of the nearest.
-- * Keep away from enemies while the cannon reloads.
-- * Circle around an enemy to hit it from behind its
--   shield.

-- What the robot remembers between frames.
local goal = nil -- where to search, nil at the start
local detour = 0 -- frames left to drive past an obstacle

-- The distance between two things that have x and y.
local function distance(a, b)
  return math.sqrt((a.x - b.x) ^ 2 + (a.y - b.y) ^ 2)
end

-- The nearest thing of a list and its distance.
-- nil and math.huge when the list is empty.
local function nearest(me, list)
  local best, best_distance = nil, math.huge
  for _, thing in ipairs(list) do
    local d = distance(me, thing)
    if d < best_distance then
      best, best_distance = thing, d
    end
  end
  return best, best_distance
end

-- How far the hull must turn to point at (x, y): radians
-- from -pi to pi, positive is clockwise.
local function hull_error(me, x, y)
  local diff = math.atan(y - me.y, x - me.x) - me.angle
  return (diff + math.pi) % (2 * math.pi) - math.pi
end

-- Whether a thing is within 60 degrees of the hull's
-- direction, where the strike and the shield work.
local function in_front(me, thing)
  local off = hull_error(me, thing.x, thing.y)
  return math.abs(off) <= math.pi / 3
end

-- Whether an obstacle is nearer than `reach` to (x, y).
local function obstacle_near(obstacles, x, y, reach)
  for _, o in ipairs(obstacles) do
    -- The point of the rectangle that is nearest to (x, y).
    local corner = {
      x = math.max(o.x, math.min(x, o.x + o.width)),
      y = math.max(o.y, math.min(y, o.y + o.height)),
    }
    if distance({ x = x, y = y }, corner) < reach then
      return true
    end
  end
  return false
end

-- Where to drive: to a pack when hurt, else to the nearest
-- enemy, else to a random point.
local function choose_place(input)
  local me = input.self
  local pack = nearest(me, input.packs)
  if pack and me.hp <= 70 then
    return pack
  end
  local enemy = nearest(me, input.enemies)
  if enemy then
    return enemy
  end
  -- A new goal on arrival, or after 10 seconds.
  local old = goal and input.frame >= goal.last
  if not goal or old or distance(me, goal) < 150 then
    goal = {
      x = math.random(100, input.field.width - 100),
      y = math.random(100, input.field.height - 100),
      last = input.frame + 200,
    }
  end
  return goal
end

-- Sets throttle, turn and boost.
local function drive(input, out)
  local me = input.self
  local place = choose_place(input)
  out.throttle = 100
  local diff = hull_error(me, place.x, place.y)
  out.turn = diff / (math.pi / 20) * 100
  -- Be fast while nobody is in view, and keep a reserve.
  out.boost = #input.enemies == 0 and me.boost_left > 20

  -- An obstacle ahead: turn away, then pass it.
  local x = me.x + math.cos(me.angle) * 60
  local y = me.y + math.sin(me.angle) * 60
  if obstacle_near(input.obstacles, x, y, 30) then
    out.turn = 100
    detour = 20
  elseif detour > 0 then
    out.turn = 0
    detour = detour - 1
  end
end

-- Sets aim and the weapons.
local function fight(input, out)
  local me = input.self
  local enemy, enemy_distance = nearest(me, input.enemies)
  if not enemy then
    return
  end
  -- Aim where the enemy will be when a shell arrives.
  local time = enemy_distance / 400
  local dx = enemy.x + enemy.vx * time - me.x
  local dy = enemy.y + enemy.vy * time - me.y
  out.aim = math.deg(math.atan(dy, dx))

  -- Fire when the turret points there.
  local off = (me.turret - out.aim + 180) % 360 - 180
  local aimed = math.abs(off) < 3
  out.cannon = aimed
  out.machine_gun = aimed
  -- Not close to an obstacle: the blast would hurt us.
  local rocks = input.obstacles
  local near = obstacle_near(rocks, me.x, me.y, 90)
  out.missile = aimed and not near
  out.melee = enemy_distance <= 80 and in_front(me, enemy)
end

-- Raises the shield against a shell or missile that is
-- near, comes closer and is in front. It may still miss.
local function defend(input, out)
  local me = input.self
  for _, b in ipairs(input.bullets) do
    local strong = b.type ~= "machine_gun"
    local foreign = b.owner ~= me.id
    local dx, dy = b.x - me.x, b.y - me.y
    local comes = dx * b.vx + dy * b.vy < 0
    local close = distance(me, b) < 120 and in_front(me, b)
    if strong and foreign and comes and close then
      out.shield = true
    end
  end
end

-- The game calls this in every frame.
function update(input)
  local out = {}
  drive(input, out)
  fight(input, out)
  defend(input, out)
  return out
end
