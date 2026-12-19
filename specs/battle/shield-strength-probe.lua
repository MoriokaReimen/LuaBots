function update(input)
  local f = input.frame
  if f == 20 or f == 70 then print(string.format("%.1f", input.self.shield_strength)) end
  return { shield = f < 20 }
end
