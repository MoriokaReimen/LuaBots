function update(input)
  if input.frame == 199 then seen = #input.bullets end
  if input.frame == 200 then error(seen .. " " .. #input.bullets, 0) end
  return { missile = input.frame == 0 }
end
