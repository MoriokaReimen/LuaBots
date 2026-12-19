function update(input)
  if input.frame == 10 then error(string.format("%.2f %.2f", input.self.angle, input.self.turret), 0) end
  return { turn = input.frame < 10 and 100 or 0, aim = 0 / 0 }
end
