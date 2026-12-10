-- 실수 (곱 · 더하기 · sin)
local acc = 0.0
function update()
  local v, k = 0.0, 1.0001
  for i = 1, 2000 do v = v * k + 0.5 end
  for i = 1, 200 do acc = acc + math.sin(i * 0.01) end
end
