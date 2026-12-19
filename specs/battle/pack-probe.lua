function update(input)
  local f = input.frame
  if f == 199 or f == 200 or f == 400 or f == 600 or f == 800 then
    local n = #input.packs
    local last = input.packs[n]
    print(last and string.format("%d %d %.0f %.0f", f, n, last.x, last.y) or string.format("%d %d", f, n))
  end
  return {}
end
