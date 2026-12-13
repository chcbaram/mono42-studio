-- iso:draw 측정: CUBE 비슷한 방 (10×10, 높이 0 ~ 3, 바깥 벽 3 층 · 창) 을 매 프레임 전부 그린다.
-- ISO_ROT 가 참이면 프레임마다 돌리고, 아니면 서 있는 방. 기기 시간 ↔ 시뮬레이터 어림 (그리기 일) 을 맞대어 계수를 잡는다.
local N, S = 10, 24
local w = iso.new(-1, -1, -1, N + 2, N + 2, 5)
w:style(1, { top = 0, right = gray(8), left = gray(4) })
w:style(2, { top = 0, right = gray(8), left = gray(4), inset = { 0.2, 1 } })
w:style(3, { top = false, right = gray(4), left = gray(4), edges = "all", solid = false })
w:style(4, { top = 0, right = gray(4), left = gray(4), edges = "all", solid = false })
w:style(5, { top = false, right = gray(4), left = gray(4), edges = "all", solid = false, window = { 0.3, 0.7, 0.25, 0.75, 1 } })
w:style(6, { top = gray(12), right = false, left = false, h = 0.4, edges = "none", solid = false, bias = -0.5 })
for x = 0, N - 1 do
  for y = 0, N - 1 do
    local h = (x * 3 + y * 5) % 7
    h = h > 3 and 0 or h
    if (x + y) % 9 == 4 then w:set(x, y, -1, 6) end
    for z = 0, h - 1 do w:set(x, y, z, (z == h - 1 and (x + y) % 5 == 0) and 2 or 1) end
  end
end
for i = -1, N do
  for z = 0, 2 do
    local id = z == 2 and 4 or (z == 1 and i % 2 == 0) and 5 or 3
    w:set(-1, i, z, id); w:set(i, -1, z, id)
  end
end
local V, t = { cs = 1, sn = 0, cx = N / 2, cy = N / 2, ox = 200, oy = 30, s = S }, 0
function update() t = t + 1 end
function draw()
  cls()
  if ISO_ROT then local a = t * 0.04; V.cs, V.sn = math.cos(a), math.sin(a) end
  w:draw(V)
end
