function update(input)
  if input.frame == 20 then error(string.format("%.1f", input.self.boost_left), 0) end
  return { boost = input.frame < 10 }
end
