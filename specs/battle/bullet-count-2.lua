seen = {}
function update(input)
  seen[#seen + 1] = #input.bullets
  if input.frame == 2 then error(table.concat(seen, " "), 0) end
  return {}
end
