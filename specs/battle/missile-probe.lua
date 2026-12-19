function update(input)
  local m = input.self.missile
  if input.frame == 1 then
    local b = input.bullets[1]
    error(string.format("%d %d %d %.2f %.2f %.2f %.2f %s %d",
      m.ammo, m.wait, #input.bullets, b.x, b.y, b.vx, b.vy, b.type, b.owner), 0)
  end
  return { missile = input.frame == 0 }
end
