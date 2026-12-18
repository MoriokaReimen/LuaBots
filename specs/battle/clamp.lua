function update(input)
  if input.frame == 0 then return { throttle = 1e9, turn = -1000 } end
  return {}
end
