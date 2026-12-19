function update(input)
  local s = input.self
  if input.frame == 20 then error(string.format("%.2f %.1f", s.x, s.boost_left), 0) end
  return { shield = true, boost = true, throttle = 100 }
end
