function update(input)
  local s = input.self
  local f = input.frame
  if f == 100 or f == 101 or f == 299 or f == 300 then
    print(string.format("%d %s %.1f %.1f %d", f, tostring(s.shield), s.shield_time, s.shield_strength, s.shield_wait))
  end
  return { shield = true }
end
