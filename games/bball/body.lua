-- body.lua — 모션 캡처 클립 꺼내기 · 섞기, 선수 한 명 그리기.
-- 자세 L = 관절 19 개 × (x, y, z) 를 이어 놓은 표 (cm, 로컬: 엉덩이 경로가 원점, 앞 = +x, 왼쪽 = +y).
-- 몸 = 둥근 막대 21 개 (cam.shape). 선수 · 공을 한꺼번에 넘기면 깊이에 맞춰 그린다 (런타임 C)
-- 관절: 1 엉덩이 · 2 ~ 5 왼다리 · 6 ~ 9 오른다리 · 10 등 · 11 목 · 12 · 13 머리 · 14 ~ 16 왼팔 · 17 ~ 19 오른팔
local MAN = cam.shape({
  joints = 19,
  mix = {
    2, 3, 0.5,     6, 7, 0.5,                       -- 20 · 21 반바지 끝
    15, 16, 1.12,  15, 16, 1.4,                     -- 22 · 23 왼손 (손목 너머)
    18, 19, 1.12,  18, 19, 1.4,                     -- 24 · 25 오른손
    14, 17, 0.1,   17, 14, 0.1,                     -- 26 · 27 어깨 안쪽
    2, 6, 0.08,    6, 2, 0.08,    2, 6, 0.5,        -- 28 · 29 · 30 허리
    11, 10, 0.2,   12, 13, 0.5,                     -- 31 가슴 위 · 32 머리 가운데
  },
  parts = { -- 점 a, 점 b, 반 굵기 a · b (cm), 재질 (1 살 · 2 유니폼 · 3 신발 · 4 손)
    2, 3, 8, 6.5, 1,     3, 4, 6.2, 4.8, 1,    4, 5, 5, 4.5, 3,    2, 20, 10, 9.2, 2,
    6, 7, 8, 6.5, 1,     7, 8, 6.2, 4.8, 1,    8, 9, 5, 4.5, 3,    6, 21, 10, 9.2, 2,
    14, 15, 6, 4.8, 1,   15, 16, 4.6, 3.8, 1,  22, 23, 4.8, 4.6, 4,
    17, 18, 6, 4.8, 1,   18, 19, 4.6, 3.8, 1,  24, 25, 4.8, 4.6, 4,
    26, 28, 8.5, 9.5, 2, 27, 29, 8.5, 9.5, 2,  30, 10, 11, 12, 2,  10, 31, 12, 10, 2,
    26, 27, 7.5, 7.5, 2, 2, 6, 10, 10, 2,
    11, 12, 5, 5, 1,     32, 32, 12.5, 12.5, 1,
  },
  soft = { 4 }, edge = 0.09,
})
local BALL = cam.shape({ joints = 1, parts = { 1, 1, 12.5, 12.5, 1 }, seam = 1 })
local CL = require("clips") -- 몸보다 뒤에: cam.shape 가 잡는 막대 표가 기기의 빠른 메모리에 들게
local cos, sin, floor, sqrt, unpack = math.cos, math.sin, math.floor, math.sqrt, string.unpack

local B = { fps = CL.fps }

-- ── 클립 ── 한 프레임 = 글 114 바이트. string.unpack 한 번으로 표 하나 (모두 풀어 두면 250 KB 라 힙을 넘는다)
local function b64(str)
  local D = {}
  for i = 1, 64 do D[("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"):byte(i)] = i - 1 end
  local out, n = {}, 0
  local char, byte = string.char, string.byte
  for i = 1, #str, 4 do
    local p, q, r, t = byte(str, i, i + 3)
    local v = D[p] << 18 | D[q] << 12 | (D[r] or 0) << 6 | (D[t] or 0)
    n = n + 1
    out[n] = D[t] and char(v >> 16, v >> 8 & 255, v & 255) or D[r] and char(v >> 16, v >> 8 & 255) or char(v >> 16)
  end
  return table.concat(out)
end
local N3 = #CL.joints * 3
local FMT, SIZE = "<" .. ("i2"):rep(N3), N3 * 2

local C = {}
for name, c in pairs(CL) do
  if type(c) == "table" and c.pose then
    C[name] = { n = c.n, speed = c.speed, rel = c.rel, pose = b64(c.pose), ball = c.ball and b64(c.ball) }
  end
end
do -- 왼쪽 · 오른쪽을 뒤집은 옆걸음 (sideR)
  local at, swap = {}, {}
  for i, n in ipairs(CL.joints) do at[n] = i end
  for n, i in pairs(at) do
    local m = n:find("^Left") and n:gsub("^Left", "Right") or n:gsub("^Right", "Left")
    swap[i] = at[m]
  end
  local src, rows = C.side, {}
  for f = 0, src.n - 1 do
    local t, o = { unpack(FMT, src.pose, f * SIZE + 1) }, {}
    for j = 1, #CL.joints do
      local a, b = j * 3 - 2, swap[j] * 3 - 2
      o[b], o[b + 1], o[b + 2] = t[a], -t[a + 1], t[a + 2]
    end
    rows[f + 1] = string.pack(FMT, table.unpack(o))
  end
  C.sideR = { n = src.n, speed = src.speed, pose = table.concat(rows) }
end
for k in pairs(CL) do CL[k] = nil end -- base64 글은 버린다 (require 가 표를 기억하므로 안을 비운다)
B.clips = C

-- 프레임 i 의 표. 마지막 두 장은 기억해 둔다 (다음 프레임에 대개 다시 쓴다).
-- 표를 돌려 쓰며 한 칸씩 채우는 것은 기기에서 더 느렸다 (평균 21.7 → 22.5 ms): 새 표를 한 번에 만드는 쪽이 낫다
local function frame_of(c, i)
  if c.ib == i then return c.tb end
  if c.ia == i then return c.ta end
  local t = { unpack(FMT, c.pose, i * SIZE + 1) }
  c.ia, c.ta, c.ib, c.tb = c.ib, c.tb, i, t
  return t
end
local function split(c, f, loop) -- 소수 프레임 → 앞 · 뒤 프레임과 비율
  local n = c.n
  if loop then
    f = f % n
    local i = floor(f)
    return i, (i + 1) % n, f - i
  end
  if f < 0 then f = 0 elseif f > n - 1 then f = n - 1 end
  local i = floor(f)
  return i, i + 1 < n and i + 1 or i, f - i
end
B.rough = false -- 참이면 프레임 사이를 잇지 않고 가까운 장을 그대로 (2대2 에서 공과 먼 두 선수)
function B.pose(c, f, loop, out)
  local i, j, u = split(c, f, loop)
  if B.rough then return table.move(frame_of(c, u < 0.5 and i or j), 1, N3, 1, out) end
  local p, q = frame_of(c, i), frame_of(c, j)
  for k = 1, N3 do
    local a = p[k]
    out[k] = a + (q[k] - a) * u
  end
  return out
end
function B.ball(c, f, loop)
  local i, j, u = split(c, f, loop)
  local x, y, z = unpack("<i2i2i2", c.ball, i * 6 + 1)
  local a, b, d = unpack("<i2i2i2", c.ball, j * 6 + 1)
  return x + (a - x) * u, y + (b - y) * u, z + (d - z) * u
end
function B.mix(p, q, w, out) -- p · (1 − w) + q · w
  for k = 1, N3 do
    local a = p[k]
    out[k] = a + (q[k] - a) * w
  end
  return out
end
function B.copy(p)
  return table.move(p, 1, N3, 1, {})
end

function B.lean(L, a) -- 높은 곳일수록 앞 (+) · 뒤 (−) 로 기울인다
  if a > 0.01 or a < -0.01 then
    for k = 1, N3, 3 do L[k] = L[k] + L[k + 2] * a end
  end
  return L
end

-- 오른손을 앞으로 k cm (달리며 공을 앞으로 밀 때)
function B.push(L, k) L[52], L[55] = L[52] + k * 0.5, L[55] + k end
-- 뺏으려고 몸을 내민다 (k 0 ~ 1): 숙이고 · 낮추고 · 오른발을 내딛는다. 발 (4 5 8 9 번) 은 바닥에
function B.lunge(L, k)
  for i = 1, N3, 3 do
    L[i] = L[i] + L[i + 2] * 0.34 * k
    if i ~= 10 and i ~= 13 and i ~= 22 and i ~= 25 then L[i + 2] = L[i + 2] - 15 * k end
  end
  L[19], L[22], L[25] = L[19] + 18 * k, L[22] + 36 * k, L[25] + 36 * k
end
-- 뺏기: 오른팔을 공 쪽으로 낮게 뻗는다 (k 0 ~ 1)
function B.swipe(L, k)
  local x, y, z = L[49] + 24, L[50] + 2, L[51] - 16
  L[52], L[53], L[54] = L[52] + (x - L[52]) * k, L[53] + (y - L[53]) * k, L[54] + (z - L[54]) * k
  L[55], L[56], L[57] = L[55] + (x + 26 - L[55]) * k, L[56] + (y + 4 - L[56]) * k, L[57] + (z - 8 - L[57]) * k
end

local function arm(L, k, i, x, y, z, u, v, w) -- 팔 하나 (어깨 표 자리 i) 를 팔꿈치 · 손목이 어깨에서 (x, y, z) · 거기서 (u, v, w) 인 자세로 k 만큼
  x, y, z = L[i] + x, L[i + 1] + y, L[i + 2] + z
  L[i + 3], L[i + 4], L[i + 5] = L[i + 3] + (x - L[i + 3]) * k, L[i + 4] + (y - L[i + 4]) * k, L[i + 5] + (z - L[i + 5]) * k
  L[i + 6], L[i + 7], L[i + 8] = L[i + 6] + (x + u - L[i + 6]) * k, L[i + 7] + (y + v - L[i + 7]) * k, L[i + 8] + (z + w - L[i + 8]) * k
end
function B.raise(L, k) arm(L, k, 40, 6, 8, 27, 4, -2, 27) end -- 왼손 들기 (비었다!)
function B.reach(L, k) -- 두 손을 가슴 앞으로 (패스 · 받기)
  arm(L, k, 40, 17, 3, -19, 22, -11, 9)
  arm(L, k, 49, 17, -3, -19, 22, 11, 9)
end

-- 공중 자세 (캡처에 없어서 얹는다). 방향 셋씩 (팔꿈치 · 손목 / 무릎 · 발목, 앞 · 왼쪽 · 위) 을 팔다리 길이에 맞춰 늘인다
local function limb(L, k, i, r1, r2, t)
  local x, y, z, u, v, w = t[1], t[2], t[3], t[4], t[5], t[6]
  local a, b = r1 / sqrt(x * x + y * y + z * z), r2 / sqrt(u * u + v * v + w * w)
  arm(L, k, i, x * a, y * a, z * a, u * b, v * b, w * b)
end
local function foot(L, i, x, z) L[i], L[i + 1], L[i + 2] = L[i - 3] + x, L[i - 2], L[i - 1] + z end
local RUP, RDN = { 3, -0.5, -2, -0.6, 0, -4 }, { -0.6, 0, -4, -2.6, 0, -3 } -- 든 무릎 (오른쪽) · 뒤로 접은 다리 (왼쪽)
local WIDE = { -2.4, 0.6, -3, -3.4, 0.4, -1.2 }                          -- 필살 덩크: 왼다리를 뒤로 크게
local BAL = { 1, 2.6, -1, 2, -0.4, 1.4 }                                 -- 균형 잡는 왼팔
local LAY = { 1.4, -0.4, 3, 0.9, 0, 3 }                                  -- 레이업: 오른손을 위 앞으로
local COCK, SLAM = { -0.6, -1, 3, -1.8, 0.4, 2.6 }, { 1.6, -0.4, 3, 2, 0.3, 2.2 } -- 덩크: 뒤로 젖혔다 · 내리꽂는다
local HANG = { 0.3, -0.2, 3, 0.5, 0, 3 }
function B.fly(L, k, big) -- 다리와 왼팔
  limb(L, k, 16, 43, 41, RUP) limb(L, k, 4, 43, 41, big and WIDE or RDN) limb(L, k, 40, 29, 27, BAL)
  foot(L, 25, 13, -7) foot(L, 13, 2, -14)
end
function B.hand(L, k, name) limb(L, k, 49, 29, 27, name == "lay" and LAY or name == "cock" and COCK or name == "slam" and SLAM or HANG) end
function B.swing(L, k, dir) limb(L, k, 49, 29, 27, dir) end -- 오른팔을 아무 방향으로 (덩크 대회의 묘기)
function B.palm(L) return L[55] + (L[55] - L[52]) * 0.3 + 3, L[56] + (L[56] - L[53]) * 0.3, L[57] + (L[57] - L[54]) * 0.3 + 9 end -- 오른손 위 공 자리

-- 수비 팔: 왼팔은 위로, 오른팔은 옆으로 (캡처에 수비 자세가 없어서 얹는다)
local function unit(x, y, z, r)
  local l = r / sqrt(x * x + y * y + z * z)
  return x * l, y * l, z * l
end
local UX, UY, UZ = unit(0.45, 0.25, 0.85, 29)
local VX, VY, VZ = unit(0.25, 0.1, 0.96, 27)
local WX, WY, WZ = unit(0.6, -0.55, 0.35, 27)
function B.guard_arms(L, t)
  L[43], L[44], L[45] = L[40] + UX, L[41] + UY, L[42] + UZ
  L[46], L[47], L[48] = L[43] + VX, L[44] + VY, L[45] + VZ
  local x, y, z = unit(0.35, -0.9, -0.1 + sin(t * 6) * 0.12, 29)
  L[52], L[53], L[54] = L[49] + x, L[50] + y, L[51] + z
  L[55], L[56], L[57] = L[52] + WX, L[53] + WY, L[54] + WZ
  for k = 3, N3, 3 do -- 무릎을 낮춘 자세: 발 (4 5 8 9 번) 말고 7 cm 아래로
    if k ~= 12 and k ~= 15 and k ~= 24 and k ~= 27 then L[k] = L[k] - 7 end
  end
end

-- ── 그리기 ──
local ZERO, HAND = { 0, 0, 0 }, gray(8)

-- 그릴 목록에 넣을 표 (선수마다 하나를 두고 다시 쓴다)
function B.body(p)
  local o = p.body
  if not o then o = { MAN, p.L, 0, 0, 0, 0, 0, 0, p.kit, 1, HAND } p.body = o end
  o[2], o[3], o[4], o[5], o[6], o[7] = p.L, p.x, p.y, p.z + (p.hop or 0), p.th, 0.01 * p.size
  return o
end
local ball = { BALL, ZERO, 0, 0, 0, 0, 0.01, 0 }
function B.ball_body(x, y, z, c) -- c: 색 (없으면 흰 공)
  ball[3], ball[4], ball[5], ball[9] = x, y, z, c or 0
  return ball
end

return B
