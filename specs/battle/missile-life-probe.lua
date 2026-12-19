function update(input)
  if input.frame == 59 then seen = #input.bullets end
  if input.frame == 60 then error(seen .. " " .. #input.bullets, 0) end
  return { missile = input.frame == 0 }
end
