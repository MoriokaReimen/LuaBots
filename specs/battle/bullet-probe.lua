function update(input)
  if input.frame == 1 then
    local b = input.bullets[1]
    error(string.format("%d %.2f %.2f %.2f %.2f %s %d",
      #input.bullets, b.x, b.y, b.vx, b.vy, b.type, b.owner), 0)
  end
  return { cannon = input.frame == 0 }
end
