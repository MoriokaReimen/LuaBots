function update(input)
  if input.frame == 0 then
    local co = coroutine.wrap(function() coroutine.yield(1) coroutine.yield(2) end)
    error((co() + co()) .. " " .. utf8.len("\u{3042}\u{3044}"), 0)
  end
  return {}
end
