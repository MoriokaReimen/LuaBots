function update(input)
  local now = tostring(input.self.shield) .. " " .. tostring(input.enemies[1].shield)
  if input.frame == 0 then seen = now end
  if input.frame == 2 then error(seen .. " " .. now, 0) end
  return { shield = input.frame == 1 }
end
