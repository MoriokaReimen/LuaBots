function update(input)
  if input.frame == 1 then
    local e = input.enemies[1]
    error(e and string.format("%d %.2f %.2f %.2f %.2f %.2f %d",
      e.id, e.x, e.y, e.vx, e.vy, e.angle, e.hp) or "none", 0)
  end
  return {}
end
