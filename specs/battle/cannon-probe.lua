function update(input)
  local c = input.self.cannon
  if input.frame == 1 then error(string.format("%d %d", c.ammo, c.wait), 0) end
  return { cannon = input.frame == 0 }
end
