function update(input)
  return { throttle = input.frame < 120 and 10 or 0, boost = true }
end
