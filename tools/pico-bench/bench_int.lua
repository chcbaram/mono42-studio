-- 정수 · 배열만
local grid = {}
for i = 1, 32 * 32 do grid[i] = i % 7 end
function update()
  local s = 0
  for r = 1, 4 do
    for y = 0, 31 do
      local row = y * 32
      for x = 1, 32 do s = s + grid[row + x] * (x // 3) end
    end
  end
end
