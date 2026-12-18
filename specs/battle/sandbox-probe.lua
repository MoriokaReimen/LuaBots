function update(input)
  if input.frame == 0 then
    error(table.concat({
      type(io), type(os), type(require), type(package),
      type(debug), type(coroutine), type(utf8),
      type(load), type(loadfile), type(dofile),
      type(print), type(collectgarbage),
      type(setmetatable), type(getmetatable),
      type(pcall), type(xpcall),
      type(math), type(string), type(table)
    }, " "), 0)
  end
  return {}
end
