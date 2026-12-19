-- Weaves across the field with boost whenever it is available, changing its turn direction every second,
-- and fires only the machine gun at the nearest enemy in view.
-- The nearest enemy in view and its distance; nil when no enemy is in view
local function nearest(me, enemies)
  local target, best = nil, math.huge
  for _, e in ipairs(enemies) do
    local d = math.sqrt((e.x - me.x) ^ 2 + (e.y - me.y) ^ 2)
    if d < best then target, best = e, d end
  end
  return target, best
end

function update(input)
  local me = input.self
  -- Uneven left and right, so the weave bends and does not stay pinned to a wall
  local out = { throttle = 100, boost = true, turn = input.frame // 20 % 2 == 0 and 60 or -40 }
  local target = nearest(me, input.enemies)
  if target then
    out.aim = math.deg(math.atan(target.y - me.y, target.x - me.x))
    out.machine_gun = true
  end
  return out
end
