seen = {}
function update(input)
  if input.frame >= 1 then seen[#seen + 1] = string.format("%.2f", input.self.turret) end
  if input.frame == 6 then error(table.concat(seen, " "), 0) end
  return { aim = 90 }
end
