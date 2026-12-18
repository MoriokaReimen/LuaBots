function update(input)
  if input.frame == 0 then
    coroutine.wrap(function()
      local s = string.rep("x", 64 * 1024 * 1024)
    end)()
  end
  return {}
end
