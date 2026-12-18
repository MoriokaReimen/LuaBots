seen = {}
function update(input)
  seen[#seen + 1] = #input.bullets
  if input.frame == 5 then error(table.concat(seen, " "), 0) end
  return { cannon = input.frame == 0 }
end
