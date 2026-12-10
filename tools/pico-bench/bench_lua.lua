-- 순수 Lua 계산 (그리기 없음): 게임 로직에 흔한 것 — 수 계산 · 표 읽기/쓰기 · 함수 호출 · 문자열.
local N = 400
local objs = {}
for i = 1, 64 do objs[i] = { x = i * 3, y = i * 5, vx = 1, vy = -1, hp = 10 } end
local function clamp(v, a, b) if v < a then return a elseif v > b then return b end return v end
local grid = {}
for i = 1, 32 * 32 do grid[i] = i % 7 end
local acc = 0

function update()
  -- 1) 물체 움직임 + 충돌 (표 필드)
  for r = 1, 4 do
    for i = 1, #objs do
      local o = objs[i]
      o.x = clamp(o.x + o.vx, 0, 399)
      o.y = clamp(o.y + o.vy, 0, 299)
      if o.x == 0 or o.x == 399 then o.vx = -o.vx end
      if o.y == 0 or o.y == 299 then o.vy = -o.vy end
    end
  end
  -- 2) 격자 훑기 (배열 · 정수 계산)
  local s = 0
  for y = 0, 31 do
    local row = y * 32
    for x = 1, 32 do s = s + grid[row + x] * (x // 3) end
  end
  -- 3) 실수 계산
  for i = 1, N do acc = acc + math.sin(i * 0.01) * 0.5 end
  -- 4) 문자열 조금
  local t = "S" .. tostring(s % 1000)
  acc = acc + #t
end

function draw() end
