-- screens.lua — 경기 밖의 화면: 대결 (상대 고르기) · 결과 · 일시정지. 선수는 경기와 같은 3D 몸.
local V = require("view")
local B = require("body")
local A = require("ai")
local W = require("words")
local C, CF = B.clips, B.fps
local floor, min, max, pi = math.floor, math.min, math.max, math.pi

local M = {}
local WHITE, INK, LINE = { font = "galmuri11", c = 0 }, { font = "galmuri11", c = 1 }, { font = "galmuri11", c = 1, outline = 0 }
local BIG = { font = "galmuri11", scale = 2, c = 0 }
local function mid(s, x, y, st) text(x - text_width(s, st) // 2, y, s, st) end
local T = {}
local function quad(x0, y0, x1, y1, x2, y2, x3, y3, c)
  T[1], T[2], T[3], T[4], T[5], T[6], T[7], T[8] = x0, y0, x1, y1, x2, y2, x3, y3
  poly(T, c, true)
end

-- 선수 하나를 화면 X 에 세운다 (잠깐 다른 카메라로). pose: "ready" 공 들고 · "guard" 막는 자세 · "win" 두 팔 들고 뛰기 · "sad" 고개 숙임
local ACT = { { L = {}, x = 0, y = 0, z = 0 }, { L = {}, x = 0, y = 0, z = 0 } }
local CAM, ONE = {}, {}
local KEEP = { "yaw", "pitch", "zoom", "tx", "ty", "tz", "ox", "oy" }
local function actor(i, X, Y, zoom, th, pose, t, kit, size)
  local p = ACT[i]
  p.th, p.kit, p.size, p.z = th, kit, size, 0
  if p.body then p.body[9] = kit end
  local L = p.L
  local x, y, z
  if pose == "guard" then
    B.pose(C.back, t * 9, true, L) B.guard_arms(L, t * 0.6)
  elseif pose == "win" then
    local u = t * 1.7 % 1
    B.pose(C.contest, 13, false, L)
    p.z = 0.25 * 4 * u * (1 - u) - min(L[15], L[27]) * 0.01 + 0.03 -- 클립이 떠 있는 만큼 내리고 통통 뛴다
  else
    B.pose(C.idle, t * CF, true, L)
    if pose == "sad" then B.lean(L, 0.18) else x, y, z = B.ball(C.idle, t * CF, true) end
  end
  for k = 1, #KEEP do CAM[k] = V[KEEP[k]] end
  V.yaw, V.pitch, V.zoom, V.tx, V.ty, V.tz, V.ox, V.oy = 0, 0.12, zoom, 0, 0, 0, X, Y
  V.begin()
  V.shadow(0, 0, 0.42, gray(8))
  ONE[1] = B.body(p)
  local n = 1
  if x then
    local m, c, s = 0.01 * size, math.cos(th), math.sin(th)
    ONE[2], n = B.ball_body((c * x - s * y) * m, (s * x + c * y) * m, max(0.12, z * m)), 2
  end
  V.bodies(ONE, n)
  for k = 1, #KEEP do V[KEEP[k]] = CAM[k] end
end

-- ── 대결 ── n = 1대1 · 2대2, stage = 고른 상대, open = 만난 상대까지, t = 이 화면의 초, tp = 상대를 바꾼 뒤 초
function M.versus(n, stage, open, goal, t, tp)
  local R = A.RIVALS[stage]
  local k = 1 - (1 - min(1, t / 0.3)) ^ 2
  cls()
  quad(230 - 30 + 400 * (1 - k), 0, 400, 0, 400, 300, 170 - 30 + 400 * (1 - k), 300, gray(4))
  quad(226 - 30 + 400 * (1 - k), 0, 236 - 30 + 400 * (1 - k), 0, 176 - 30 + 400 * (1 - k), 300, 166 - 30 + 400 * (1 - k), 300, 1)
  actor(1, floor(86 - 200 * (1 - k)), 232, 88, pi / 2 - 0.75, "ready", t, 0, 1)
  local q = 1 - (1 - min(1, tp / 0.22)) ^ 2
  actor(2, floor(314 + 220 * (1 - min(k, q))), 232, 88, pi / 2 + 0.75, "guard", t, R.kit, R.size)
  W.draw("VS", 196, 92, t - 0.2, nil, 0)
  rect(0, 0, 400, 24, 1, true)
  for i = 1, 2 do -- 위 · 아래로 고른다
    local x = i == 1 and 128 or 204
    if n == i then rect(x, 3, 68, 18, 0, true) end
    mid(i == 1 and "1대1" or "2대2", x + 34, 5, n == i and INK or WHITE)
  end
  text(108, 5, "▲", WHITE) text(282, 5, "▼", WHITE)
  text(8, 30, "나", LINE)
  text(392 - text_width(stage .. " / " .. #A.RIVALS, LINE), 30, stage .. " / " .. #A.RIVALS, LINE)
  quad(0, 246, 400, 238, 400, 300, 0, 300, 1)
  W.draw(R.name, 272, 188, tp, nil, 0)
  mid(R.tip, 200, 258, WHITE)
  if t % 1 < 0.7 then mid("A: 시작", 200, 279, WHITE) end
  text(10, 279, goal .. "점 먼저", WHITE)
  if open > 1 then text(390 - text_width("◀ ▶ 상대", WHITE), 279, "◀ ▶ 상대", WHITE) end
end

-- ── 결과 ── r = { won, last (마지막 상대를 이김), mine, his, name, line (기록), hint }
function M.result(r, t)
  local R = A.R
  cls()
  if r.won then
    for i = 0, 11 do -- 뒤에서 도는 햇살
      local a = i / 12 * 2 * pi + t * 0.25
      quad(200, 150, 200 + math.cos(a) * 420, 150 + math.sin(a) * 420, 200 + math.cos(a + 0.26) * 420, 150 + math.sin(a + 0.26) * 420, 200, 150, gray(3))
    end
    actor(2, 346, 226, 60, pi / 2 + 0.5, "sad", t, R.kit, R.size)
    actor(1, 200, 222, 76, pi / 2 - 0.3, "win", t, 0, 1)
  else
    rect(0, 0, 400, 300, gray(5), true)
    actor(1, 54, 226, 60, pi / 2 - 0.5, "sad", t, 0, 1)
    actor(2, 200, 222, 76, pi / 2 + 0.3, "win", t, R.kit, R.size)
  end
  W.draw(r.won and (r.last and "모두 이겼다!" or "이겼다!") or "졌다", 200, 160, t, nil, r.won and 1 or 2)
  quad(0, 240, 400, 232, 400, 300, 0, 300, 1)
  mid("나 " .. r.mine .. " : " .. r.his .. " " .. r.name, 200, 237, BIG)
  mid(r.line, 200, 264, WHITE)
  if t > 0.5 and t % 1 < 0.7 then mid(r.hint, 200, 281, WHITE) end
end

-- ── 일시정지 ── 경기 화면 위에. sel = 고른 줄, t = 열린 뒤 초, ts = 줄을 바꾼 뒤 초
M.ITEMS = { "계속", "처음부터", "상대 고르기", "카메라" }
local SUB = { "경기로 돌아가기", "지금 상대와 다시", "대결 화면으로", "각도 · 크기를 처음대로" }
function M.pause(sel, t, ts, score)
  for y = 25, 299, 3 do rect(0, y, 400, 2, 1, true) end -- 경기를 어둡게 (세 줄에 한 줄만 남긴다)
  local k = 1 - (1 - min(1, t / 0.16)) ^ 2
  local o = floor(-420 * (1 - k))
  quad(o, 24, o + 300, 24, o + 214, 300, o, 300, 0)
  quad(o + 300, 24, o + 312, 24, o + 226, 300, o + 214, 300, 1)
  quad(o + 316, 24, o + 322, 24, o + 236, 300, o + 230, 300, 0)
  text(o + 14, 32, "일시정지", { font = "galmuri11", scale = 2, c = 1 })
  text(o + 124, 40, score, INK)
  local y = 64
  for i = 1, #M.ITEMS do
    local d = floor(-300 * (1 - min(1, max(0, t - i * 0.03) / 0.16)) ^ 2)
    if i == sel then
      quad(o + d, y + 8, o + d + 372, y + 2, o + d + 360, y + 68, o + d, y + 74, 1)
      W.draw(M.ITEMS[i], o + d + 132 + (i == 3 and 24 or i == 1 and -40 or 0), y + 6, ts, nil, 0)
      y = y + 80
    else
      text(o + d + 22, y + 8, M.ITEMS[i], { font = "galmuri11", scale = 2, c = 1 })
      y = y + 38
    end
  end
  text(o + 22, 274, SUB[sel], INK)
end

return M
