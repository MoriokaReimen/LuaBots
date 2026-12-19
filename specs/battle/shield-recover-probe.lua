function update(input)
  local f = input.frame
  if f == 50 or f == 90 then print(string.format("%.1f", input.self.shield_time)) end
  return { shield = f < 50 }
end
