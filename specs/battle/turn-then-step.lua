function update(input)
  return {
    turn = input.frame < 10 and 100 or 0,
    throttle = input.frame == 10 and 100 or 0
  }
end
