function update(input)
  local s = input.self
  if input.frame == 0 then
    error(string.format("%d %.2f %.2f %.2f %.2f %.2f %d %.1f %d %d %d %d",
      s.id, s.x, s.y, s.vx, s.vy, s.angle, s.hp, s.boost_left,
      s.cannon.ammo, s.cannon.wait, s.machine_gun.ammo, s.machine_gun.wait), 0)
  end
  return {}
end
