function update(input)
  local s = input.self
  if input.frame == 5 then
    error(string.format("%d %d %d %d %d %d %d", s.cannon.ammo, s.cannon.wait,
      s.machine_gun.ammo, s.machine_gun.wait, s.missile.ammo, s.missile.wait, s.melee.wait), 0)
  end
  return { shield = true, cannon = true, machine_gun = true, missile = true, melee = true }
end
