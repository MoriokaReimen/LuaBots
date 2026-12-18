-- Circles to search; turns toward the nearest enemy in view and fires when it is dead ahead.
function update(input)
  local me = input.self
  local target, best = nil, math.huge
  for _, e in ipairs(input.enemies) do
    local d = (e.x - me.x) ^ 2 + (e.y - me.y) ^ 2
    if d < best then target, best = e, d end
  end
  if not target then return { throttle = 100, turn = 10 } end

  -- Angle difference to the enemy, brought into -pi..pi
  local diff = math.atan(target.y - me.y, target.x - me.x) - me.angle
  diff = (diff + math.pi) % (2 * math.pi) - math.pi
  local aimed = math.abs(diff) < 0.05

  return {
    turn = diff / (math.pi / 20) * 100, -- the game limits it to -100..100
    throttle = 50,
    cannon = aimed,
    machine_gun = aimed
  }
end
