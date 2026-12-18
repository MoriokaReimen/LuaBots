function update(input)
  local m = input.self.machine_gun
  if input.frame == 381 then seen = string.format("%d %d", m.ammo, m.wait) end
  if input.frame == 580 then error(string.format("%s %d %d", seen, m.ammo, m.wait), 0) end
  return { machine_gun = input.frame < 580 }
end
