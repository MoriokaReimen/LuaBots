function update(input)
  local w = input.self.melee.wait
  if input.frame == 0 then seen = w end
  if input.frame == 1 then error(seen .. " " .. w, 0) end
  return { melee = input.frame == 0 }
end
