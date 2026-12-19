function update(input)
  if input.frame == 6 then error(string.format("%.2f", input.enemies[1].turret), 0) end
  return {}
end
