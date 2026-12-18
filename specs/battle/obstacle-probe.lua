function update(input)
  if input.frame == 0 then
    local o = input.obstacles[1]
    error(string.format("%d %.0f %.0f %.0f %.0f",
      #input.obstacles, o.x, o.y, o.width, o.height), 0)
  end
  return {}
end
