function update(input)
  if input.frame == 0 then
    coroutine.wrap(function() while true do end end)()
  end
  return {}
end
