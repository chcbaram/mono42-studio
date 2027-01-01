-- screens.lua — 경기 밖의 화면: 대결 (상대 고르기) · 결과 · 일시정지. 선수는 경기와 같은 3D 몸.
local V = require("view")
local B = require("body")
local A = require("ai")
local W = require("words")
local D = require("hud")
local C, CF = B.clips, B.fps
local floor, min, max, pi = math.floor, math.min, math.max, math.pi

local M = {}
local WHITE, INK, LINE = { font = "galmuri11", c = 0 }, { font = "galmuri11", c = 1 }, { font = "galmuri11", c = 1, outline = 0 }
local BIG = { font = "galmuri11", scale = 2, c = 0 }
local mid = D.label -- (글, x, 가운데 높이, 글꼴, 맞춤)
local BIG1 = { font = "galmuri11", scale = 2, c = 1 }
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
    if pose == "sad" then B.lean(L, 0.18)
    elseif pose == "shoot" then B.pose(C.shot, 29 + math.sin(t * 2) * 1.5, false, L) p.z = 0.25 x, y, z = B.ball(C.shot, 29 + math.sin(t * 2) * 1.5, false)
    elseif pose == "dunk" then
      B.pose(C.shot, 31, false, L) B.lean(L, 0.1) B.fly(L, 1, true) B.hand(L, 1, "cock")
      p.z = 0.45 + math.sin(t * 2) * 0.06
      x, y, z = B.palm(L)
      z = z + p.z * 100
    else x, y, z = B.ball(C.idle, t * CF, true) end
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

-- 위의 탭: 왼쪽 · 오른쪽으로 고른다
local TAB = { "1대1", "2대2", "미니 게임" }
local function tabs(n)
  rect(0, 0, 400, 24, 1, true)
  for i = 1, 3 do
    local x = 84 + (i - 1) * 78
    if n == i then rect(x, 3, 74, 18, 0, true) end
    mid(TAB[i], x + 37, 12, n == i and INK or WHITE)
  end
  mid("◀", 62, 12, WHITE, -1) mid("▶", 326, 12, WHITE, -1)
end

-- ── 대결 ── n = 1대1 · 2대2, stage = 고른 상대, beat = 이긴 상대 (비트), t = 이 화면의 초, tp = 상대를 바꾼 뒤 초
function M.versus(n, stage, beat, goal, t, tp)
  local R = A.RIVALS[stage]
  local k = 1 - (1 - min(1, t / 0.3)) ^ 2
  cls()
  quad(230 - 30 + 400 * (1 - k), 0, 400, 0, 400, 300, 170 - 30 + 400 * (1 - k), 300, gray(4))
  quad(226 - 30 + 400 * (1 - k), 0, 236 - 30 + 400 * (1 - k), 0, 176 - 30 + 400 * (1 - k), 300, 166 - 30 + 400 * (1 - k), 300, 1)
  actor(1, floor(86 - 200 * (1 - k)), 232, 88, pi / 2 - 0.75, "ready", t, 0, 1)
  local q = 1 - (1 - min(1, tp / 0.22)) ^ 2
  actor(2, floor(314 + 220 * (1 - min(k, q))), 232, 88, pi / 2 + 0.75, "guard", t, R.kit, R.size)
  W.draw("VS", 196, 92, t - 0.2, nil, 0)
  tabs(n)
  text(8, 30, "나", LINE)
  for i = 1, #A.RIVALS do -- 상대마다 한 칸: 검정 = 이긴 상대, 큰 칸 = 지금
    local x, s = 393 - (#A.RIVALS - i + 1) * 13, i == stage and 2 or 0
    rect(x - s, 33 - s, 9 + s * 2, 9 + s * 2, 0, true)
    rect(x - s, 33 - s, 9 + s * 2, 9 + s * 2, 1, beat >> i & 1 == 1)
  end
  if beat >> stage & 1 == 1 then text(392 - text_width("이긴 상대", LINE), 48, "이긴 상대", LINE) end
  quad(0, 246, 400, 238, 400, 300, 0, 300, 1)
  W.draw(R.name, 272, 188, tp, nil, 0)
  mid(R.tip, 200, 262, WHITE)
  if t % 1 < 0.7 then mid("A: 시작", 200, 284, WHITE) end
  mid(goal .. "점 먼저", 10, 284, WHITE, -1)
  mid("▲ ▼ 상대", 390, 284, WHITE, 1)
end

-- ── 미니 게임 고르기 ── N = mini.lua, sel = 고른 게임
local POSE = { "shoot", "ready", "dunk" }
function M.mini_pick(N, sel, t, tp)
  cls()
  local k = 1 - (1 - min(1, t / 0.3)) ^ 2
  quad(400 - 190 * k, 0, 400, 0, 400, 300, 400 - 250 * k, 300, gray(4))
  quad(396 - 190 * k, 0, 406 - 190 * k, 0, 346 - 190 * k, 300, 336 - 190 * k, 300, 1)
  local q = 1 - (1 - min(1, tp / 0.22)) ^ 2
  tabs(3)
  local y = 36
  for i = 1, #N.LIST do
    local R = N.LIST[i]
    if i == sel then
      quad(0, y + 8, 284, y + 2, 272, y + 68, 0, y + 74, 1)
      W.draw(R.name, 136, y + 6, tp, nil, 0)
      y = y + 80
    else
      mid(R.name, 20, y + 20, BIG1, -1)
      y = y + 38
    end
  end
  actor(2, floor(330 + 160 * (1 - min(k, q))), 232, sel == 2 and 84 or 68, pi / 2 + (sel == 3 and 0.9 or 0.6), POSE[sel], t, 0, 1)
  quad(0, 246, 400, 238, 400, 300, 0, 300, 1)
  mid(N.LIST[sel].tip, 200, 262, WHITE)
  if t % 1 < 0.7 then mid("A: 시작", 200, 284, WHITE) end
  local b = N.best[sel] or 0
  mid(b > 0 and "최고 " .. b .. N.LIST[sel].unit or "기록 없음", 10, 284, WHITE, -1)
  mid("▲ ▼ 고르기", 390, 284, WHITE, 1)
end

-- 미니 게임 결과: 점수 · 메달 (동 · 은 · 금) · 최고 기록
local NAME = { "동", "은", "금" }
function M.mini_result(N, i, t)
  local R, v = N.LIST[i], N.score
  local m = N.medal(i, v)
  cls()
  if m > 0 or N.new then
    for j = 0, 11 do
      local a = j / 12 * 2 * pi + t * 0.25
      quad(120, 150, 120 + math.cos(a) * 480, 150 + math.sin(a) * 480, 120 + math.cos(a + 0.26) * 480, 150 + math.sin(a + 0.26) * 480, 120, 150, gray(3))
    end
  else rect(0, 0, 400, 300, gray(5), true) end
  actor(1, 120, 226, 80, pi / 2 + 0.3, (m > 0 or N.new) and "win" or "sad", t, 0, 1)
  for j = 1, 3 do -- 메달 셋: 받은 것은 크게
    local x, y = 232 + (j - 1) * 58, 104
    local on = j == m
    local r = on and 25 or 17
    quad(x - 11, 44, x - 1, 44, x + 7, y - r + 4, x - 5, y - r + 4, on and 1 or gray(8)) quad(x + 11, 44, x + 1, 44, x - 7, y - r + 4, x + 5, y - r + 4, on and 1 or gray(8))
    circ(x, y, r, on and 1 or 0, true) circ(x, y, r, 1) if on then circ(x, y, r - 4, 0) end
    local s = NAME[j]
    mid(s, x, y, on and BIG or INK)
    mid(R.medal[j] .. R.unit, x, y + 38, LINE)
  end
  W.draw(N.new and "신기록!" or R.name, 272, 160, t, nil, N.new and 1 or 0)
  quad(0, 240, 400, 232, 400, 300, 0, 300, 1)
  local x = 200 - D.width(v) // 2
  D.num(v, x, 232, false, max(0, 1 - t / 0.4))
  mid(R.unit, x + D.width(v) + 6, 249, WHITE, -1) mid(R.name, x - 10, 249, WHITE, 1)
  mid("최고 " .. N.best[i] .. R.unit, 200, 273, WHITE)
  if t > 0.5 and t % 1 < 0.7 then mid("A: 한 번 더    B: 고르기", 200, 289, WHITE) end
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
  rect(197, 242, 5, 5, 0, true) rect(197, 252, 5, 5, 0, true)
  D.num(r.mine, 186, 232, true, max(0, 1 - t / 0.4))
  D.num(r.his, 212, 232, false, max(0, 1 - t / 0.4))
  mid("나", 176 - D.width(r.mine), 249, WHITE, 1)
  mid(r.name, 222 + D.width(r.his), 249, WHITE, -1)
  mid(r.line, 200, 273, WHITE)
  if t > 0.5 and t % 1 < 0.7 then mid(r.hint, 200, 289, WHITE) end
end

-- ── 일시정지 ── 경기 화면 위에. sel = 고른 줄, t = 열린 뒤 초, ts = 줄을 바꾼 뒤 초
M.ITEMS = { "계속", "처음부터", "상대 고르기", "카메라" }
local SUB = { "경기로 돌아가기", "처음부터 다시 하기", "고르는 화면으로", "각도 · 크기를 처음대로" }
function M.pause(sel, t, ts, score)
  for y = 0, 299, 3 do rect(0, y, 400, 2, 1, true) end -- 경기를 어둡게 (세 줄에 한 줄만 남긴다)
  local k = 1 - (1 - min(1, t / 0.16)) ^ 2
  local o = floor(-420 * (1 - k))
  quad(o, 0, o + 307, 0, o + 214, 300, o, 300, 0)
  quad(o + 307, 0, o + 319, 0, o + 226, 300, o + 214, 300, 1)
  quad(o + 323, 0, o + 329, 0, o + 236, 300, o + 230, 300, 0)
  mid("일시정지", o + 14, 30, BIG1, -1)
  mid(score, o + 124, 33, INK, -1)
  local y = 56
  for i = 1, #M.ITEMS do
    local d = floor(-300 * (1 - min(1, max(0, t - i * 0.03) / 0.16)) ^ 2)
    if i == sel then
      quad(o + d, y + 8, o + d + 372, y + 2, o + d + 360, y + 68, o + d, y + 74, 1)
      W.draw(M.ITEMS[i], o + d + 132 + (i == 3 and 24 or i == 1 and -40 or 0), y + 6, ts, nil, 0)
      y = y + 80
    else
      mid(M.ITEMS[i], o + d + 22, y + 20, BIG1, -1)
      y = y + 38
    end
  end
  mid(SUB[sel], o + 22, 283, INK, -1)
end

return M
