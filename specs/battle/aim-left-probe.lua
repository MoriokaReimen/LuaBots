function update(input)
  if input.frame == 1 then first = input.self.turret end
  if input.frame == 5 then error(string.format("%.2f %.2f", first, input.self.turret), 0) end
  return { aim = -90 }
end
