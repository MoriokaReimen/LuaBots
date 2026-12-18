function update(input)
  if input.frame == 3 then
    error(string.format("%d %.0f %.0f %.0f",
      input.frame, input.field.width, input.field.height, input.view_radius), 0)
  end
  return {}
end
