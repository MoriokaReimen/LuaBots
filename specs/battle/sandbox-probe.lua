function update(input)
  if input.frame == 0 then
    error(table.concat({
      tostring(io), tostring(os), tostring(require), tostring(package),
      tostring(debug), tostring(coroutine), tostring(utf8),
      tostring(load), tostring(loadfile), tostring(dofile),
      tostring(print), tostring(collectgarbage),
      type(math), type(string), type(table)
    }, " "), 0)
  end
  return {}
end
