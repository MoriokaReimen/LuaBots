function update(input)
  if input.frame == 0 then
    local co = coroutine.create(function() while true do end end)
    coroutine.resume(co)
    while true do end
  end
  return {}
end
