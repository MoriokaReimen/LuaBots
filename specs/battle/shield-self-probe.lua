function update(input)
  local s = input.self
  if input.frame == 0 then
    error(string.format("%.1f %.1f %d", s.shield_time, s.shield_strength, s.shield_wait), 0)
  end
  return {}
end
