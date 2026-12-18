function update(input)
  if input.frame == 0 then error(string.format("%.4f", input.self.angle), 0) end
  return {}
end
