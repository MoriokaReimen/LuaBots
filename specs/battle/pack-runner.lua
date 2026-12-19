function update(input)
  local hp = input.self.hp
  if input.frame == 213 then print(hp) end
  return { throttle = (input.frame >= 200 and hp < 90) and 100 or 0 }
end
