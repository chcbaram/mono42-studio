-- 표 필드 · 함수 호출
local objs = {}
for i = 1, 64 do objs[i] = { x = i * 3, y = i * 5, vx = 1, vy = -1 } end
local function clamp(v, a, b) if v < a then return a elseif v > b then return b end return v end
function update()
  for r = 1, 8 do
    for i = 1, #objs do
      local o = objs[i]
      o.x = clamp(o.x + o.vx, 0, 399)
      o.y = clamp(o.y + o.vy, 0, 299)
      if o.x == 0 or o.x == 399 then o.vx = -o.vx end
      if o.y == 0 or o.y == 299 then o.vy = -o.vy end
    end
  end
end
