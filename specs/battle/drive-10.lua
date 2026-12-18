function update(input)
  return { throttle = input.frame < 10 and 100 or 0 }
end
