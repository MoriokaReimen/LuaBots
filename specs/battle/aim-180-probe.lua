function update(input)
  if input.frame == 1 then error(string.format("%.2f", input.self.turret), 0) end
  return { aim = 180 }
end
