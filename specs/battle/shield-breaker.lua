function update(input)
  local f = input.frame
  return { cannon = f == 0, missile = f == 0, machine_gun = f == 40 }
end
