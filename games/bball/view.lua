-- view.lua — 카메라 (3D → 화면), 코트 선, 골대. 단위 m, 코트는 x 0 ~ 14 (골대 쪽 +x) · y 0 ~ 15, 위 = +z.
-- 숫자는 전달 시안 (cap.js 의 camProj · capCourt · capHoop) 그대로, 3D 계산은 런타임 cam (C).
local line, circ, poly, gray = line, circ, poly, gray
local cos, sin, floor, sqrt, pi = math.cos, math.sin, math.floor, math.sqrt, math.pi

local V = {
  yaw = 0.3, pitch = 0.38, zoom = 54, -- 카메라 각도 (라디안) · 크기 (1 m = zoom px, 가운데 거리에서)
  tx = 9, ty = 7, tz = 1.4,           -- 바라보는 점
  ox = 200, oy = 168,                 -- 그 점의 화면 자리 (HUD 24 px 만큼 아래)
  dist = 16, near = 2.5,              -- 카메라 거리 · 이보다 가까우면 자른다 (m)
}
local HX, HY, HZ = 12.75, 7.5, 3.05
V.HX, V.HY, V.HZ = HX, HY, HZ
V.PACE = 1.15                        -- 게임 시간이 흐르는 빠르기 (1 = 실제)
V.DT = V.PACE / fps()                -- 한 프레임의 게임 초

local v = cam.new(V) -- 3D → 화면은 런타임 (C)
local c, s, sp, cp = 1, 0, 0, 1
function V.begin() -- 프레임마다 한 번, 카메라가 정해진 뒤
  v:set(V)
  c, s, cp, sp = cos(V.yaw), sin(V.yaw), cos(V.pitch), sin(V.pitch)
end
-- 한 점 → 화면 x, y, 깊이 (클수록 멀다), 1 m 의 px
function V.proj(x, y, z) return v:point(x, y, z) end
function V.line(...) v:line(...) end
function V.bodies(list, n) v:shapes(list, n) end -- 선수 · 공을 깊이에 맞춰 한 번에
-- 먼지 한 덩이
function V.puff(x, y, z, r)
  local X, Y, _, k = v:point(x, y, z)
  r = floor(r * k + 0.5)
  if r > 0 then circ(X, Y, r, 0, true) circ(X, Y, r, 1) end
end

-- ── 코트 선 ── 이어진 선 여러 개 { x, y, 0, … } 와 둘레 원 (화면 밖이면 통째로 건너뛴다)
local PATH = {}
local function path(t)
  local p = {}
  local x0, y0, x1, y1 = 99, 99, -99, -99
  for i = 1, #t, 2 do
    local x, y = t[i], t[i + 1]
    p[#p + 1], p[#p + 2], p[#p + 3] = x, y, 0
    x0, x1, y0, y1 = math.min(x0, x), math.max(x1, x), math.min(y0, y), math.max(y1, y)
  end
  PATH[#PATH + 1] = { p = p, cx = (x0 + x1) / 2, cy = (y0 + y1) / 2, r = sqrt((x1 - x0) ^ 2 + (y1 - y0) ^ 2) / 2 }
end
local function arc(t, cx, cy, r, a0, a1, n)
  for i = 0, n do
    local a = a0 + (a1 - a0) * i / n
    t[#t + 1], t[#t + 2] = cx + cos(a) * r, cy + sin(a) * r
  end
  return t
end
path({ 0, 0, 14, 0, 14, 15, 0, 15, 0, 0 })             -- 바깥 줄
path({ 14, 5.05, 8.2, 5.05, 8.2, 9.95, 14, 9.95 })     -- 페인트 존
path(arc({}, 8.2, 7.5, 1.8, 0, pi * 2, 20))            -- 자유투 원
do
  local a = math.acos((HY - 0.9) / 6.75)
  local t = arc({ 14, 14.1 }, HX, HY, 6.75, pi / 2 + a, pi * 1.5 - a, 22)
  t[#t + 1], t[#t + 2] = 14, 0.9
  path(t)                                              -- 3점 줄
end
path(arc({}, 0, 7.5, 1.8, -pi / 2, pi / 2, 8))         -- 가운데 원
path(arc({}, HX, HY, 1.25, pi / 2, pi * 1.5, 9))       -- 골대 밑 반원

function V.court()
  for i = 1, #PATH do
    local p = PATH[i]
    local X, Y, _, k = v:point(p.cx, p.cy, 0)
    local r = p.r * k * 1.2
    if p.r > 5 or k == 0 or X + r > 0 and X - r < 400 and Y - r < 300 and Y + r > 0 then v:path(p.p) end
  end
end

-- 림 마디의 카메라 각도로 돌린 cos · sin (각도가 바뀔 때만)
local NR = 12
local RA, RB = {}, {}
local turned
local function turn()
  turned = V.yaw
  for i = 1, NR + 1 do
    local a = (i - 1) / NR * 2 * pi
    RA[i], RB[i] = c * cos(a) + s * sin(a), s * cos(a) - c * sin(a)
  end
end

-- ── 그림자 ── 바닥의 납작한 원: 둥근 끝의 굵은 선 하나 (꼭짓점 열 개를 Lua 로 계산하면 2대2 에서 1 ms 쯤 든다)
local SH = {}
function V.shadow(x, y, r, col)
  local X, Y, _, k = v:point(x, y, 0)
  local rx, ry = r * k, r * k * sp
  if ry < 1.2 then ry = 1.2 end
  local e = rx - ry
  if e < 0 then e = 0 end
  SH[1], SH[2], SH[3], SH[4], SH[5], SH[6] = X - e, Y, ry, X + e, Y, ry
  stroke(SH, col)
end

-- ── 골대 ── 기둥 · 백보드 · 림 뒤쪽 / 림 앞쪽 (공이 그 사이로 지나간다)
local BX = 13.35
local BB = { BX, 6.6, 2.9, BX, 8.4, 2.9, BX, 8.4, 3.95, BX, 6.6, 3.95, BX, 6.6, 2.9 }   -- 백보드
local IB = { BX, 7.2, 3.05, BX, 7.8, 3.05, BX, 7.8, 3.5, BX, 7.2, 3.5, BX, 7.2, 3.05 }  -- 안쪽 네모
local PO = {}
function V.pole()
  local x0, y0, _, k0 = v:point(14.9, 7.5, 0)
  local x1, y1, _, k1 = v:point(14.9, 7.5, 3.5)
  if k0 == 0 or k1 == 0 or x0 < -60 and x1 < -60 or x0 > 460 and x1 > 460 then return end
  local x2, y2 = v:point(13.5, 7.5, 3.5)
  PO[1], PO[2], PO[3], PO[4], PO[5], PO[6] = x0, y0, 0.07 * k0 + 0.5, x1, y1, 0.06 * k1 + 0.5
  PO[7], PO[8], PO[9] = x2, y2, 0.05 * k1 + 0.5
  stroke(PO)
end
-- solid: 앞에서 볼 때만 흰 판. 골대 뒤에서 보면 유리처럼 테두리만 (선수가 가려지지 않게)
function V.board(solid)
  if solid then v:poly(BB, 0, true) end
  v:path(BB)
  v:path(IB)
end

-- 그물이 가만히 있을 때: 반쪽마다 이어진 3D 선 넷 (림 두 줄 · 그물 끝 · 그물 세로줄을 한 붓으로). 보는 각도의 칸이 바뀔 때만 다시 만든다
local HALF, at = {}, nil
local function halves()
  local i0 = floor(-V.yaw / (2 * pi) * NR + 0.5) % NR -- 가까운 쪽 반이 시작하는 마디
  if i0 == at then return end
  at = i0
  for f = 0, 1 do
    local a, b, e, n, up = {}, {}, {}, {}, true
    for i = 0, NR // 2 do
      local w = (i0 + i - f * NR // 2) / NR * 2 * pi
      local x, y = cos(w), -sin(w)
      for _, q in ipairs { { a, 0.23, 0 }, { b, 0.23, 0.02 }, { e, 0.13, 0.42 } } do
        local t = q[1]
        t[#t + 1], t[#t + 2], t[#t + 3] = HX + x * q[2], HY + y * q[2], HZ - q[3]
      end
      for k = 1, 2 do
        local top = (k == 1) == up
        local r = top and 0.23 or 0.13
        n[#n + 1], n[#n + 2], n[#n + 3] = HX + x * r, HY + y * r, HZ - (top and 0 or 0.42)
      end
      up = not up
    end
    HALF[f] = { a, b, e, n }
  end
end
-- front = false: 먼 쪽 반, true: 가까운 쪽 반. sw = 그물 출렁임 (1 → 0)
function V.rim(front, sw)
  if sw <= 0 then
    halves()
    if not front then v:line(13.35, HY, HZ, HX + 0.23, HY, HZ) end -- 백보드와 잇는 쇠
    local t = HALF[front and 0 or 1]
    v:path(t[1]) v:path(t[2]) v:path(t[3]) v:path(t[4])
    return
  end
  if turned ~= V.yaw then turn() end
  local X, Y, _, k = v:point(HX, HY, HZ)
  if k == 0 or X < -20 or X > 420 or Y > 320 then return end
  local wob = sw > 0 and sin(sw * 30) * 0.05 * sw * k or 0
  local r, n, drop = 0.23 * k, 0.13 * k, 0.42 * cp * k
  if not front then -- 백보드와 잇는 쇠
    local bx, by = v:point(13.35, HY, HZ)
    line(bx, by, X + RA[1] * r, Y - RB[1] * sp * r)
  end
  local X1, Y1, NX, NY = X + 0.5, Y + 0.5, X + wob + 0.5, Y + drop + 0.5
  local rs, ns = r * sp, n * sp
  for i = 1, NR do
    local b0, b1 = RB[i], RB[i + 1] -- 먼 쪽이면 +
    if (b0 + b1 < 0) == front then
      local a0, a1 = RA[i], RA[i + 1]
      local x0, y0, x1, y1 = X1 + a0 * r, Y1 - b0 * rs, X1 + a1 * r, Y1 - b1 * rs
      local u0, v0, u1, v1 = NX + a0 * n, NY - b0 * ns, NX + a1 * n, NY - b1 * ns
      line(x0, y0, u0, v0) -- 그물 세로줄
      line(u0, v0, u1, v1) -- 그물 끝
      line(x0, y0, x1, y1)
      line(x0, y0 + 1, x1, y1 + 1)
    end
  end
end

return V
