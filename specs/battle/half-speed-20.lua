function update(input)
  return { throttle = input.frame < 20 and 50 or 0 }
end
