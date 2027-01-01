-- mini.lua — 미니 게임 셋: 3점슛 대회 · 자유투 · 덩크 대회. 움직임 · 슛은 경기 (main.lua) 의 것을 그대로 쓰고, 여기에는 규칙 · 점수 · 표시만.
-- main 이 부르는 곳: N.start → (프레임마다) N.press · N.input · N.tick · N.after, 슛 때 N.aim, 들어가면 N.made · 빗나가면 N.miss, 덩크 중 N.fly · N.slam, 그릴 때 N.world · N.hud
local V = require("view")
local B = require("body")
local D = require("hud")
local HX, HY, HZ, DT, PACE = V.HX, V.HY, V.HZ, V.DT, V.PACE
local floor, min, max, abs, pi, cos, sin, sqrt = math.floor, math.min, math.max, math.abs, math.pi, math.cos, math.sin, math.sqrt

local N = { best = {}, score = 0 }
-- medal: 동 · 은 · 금 점수
N.LIST = {
  { name = "3점슛 대회", tip = "60초 · 공 25개. 자리마다 마지막 공은 2점", unit = "점", medal = { 12, 18, 24 } },
  { name = "자유투", tip = "세 번 놓치면 끝. 넣을수록 어려워진다", unit = "개", medal = { 5, 10, 20 } },
  { name = "덩크 대회", tip = "세 번 뛴다. 공중에서 방향키로 묘기", unit = "점", medal = { 100, 125, 140 } },
}

-- 3점슛: 림에서 7.1 m 둘레의 다섯 자리
local SPOT = {}
for i = 1, 5 do
  local a = (i - 3) * 39 * pi / 180
  SPOT[i] = { HX - cos(a) * 7.1, HY + sin(a) * 7.1 }
end
local FT = { 8.3, 7.5 }                                        -- 자유투 자리
local TRICK, STEP = { spin = 5, mill = 5, leg = 6 }, 0.25      -- 묘기 점수 · 하나에 걸리는 시간 (게임 초)
local KEY = { left = "spin", right = "spin", up = "mill", down = "leg" }
local SAY = { spin = "한 바퀴!", mill = "풍차!", leg = "다리 사이!" }

local X -- main 의 함수: say · sfx · note
local g -- 지금 게임 1 ~ 3
function N.start(game, ctx)
  g, X = game, ctx
  N.g, N.score, N.ball, N.out, N.time, N.over, N.hint = g, 0, 1, 0, 60, false, 6
  N.narrow, N.shift, N.used, N.cards, N.wait = 1, 0, {}, nil, 0
  N.q, N.tr, N.did, N.rot, N.good, N.want = {}, nil, {}, 0, nil, false
  N.pop = 0
end
local function spot() return SPOT[(N.ball - 1) // 5 + 1] end
function N.money() return g == 1 and N.ball % 5 == 0 end
function N.place() -- 서는 자리
  if g == 1 then return spot()[1], spot()[2] elseif g == 2 then return FT[1], FT[2] end
  return 5, HY + (rnd() - 0.5) * 4
end

-- 공 거치대 (3점슛): 선수 옆, 카메라에서 먼 쪽
local function rack()
  local s = spot()
  local dx, dy = (HY - s[2]) / 7.1, (s[1] - HX) / 7.1
  if dy * cos(V.yaw) - dx * sin(V.yaw) < 0 then dx, dy = -dx, -dy end
  return s[1] + dx * 0.9, s[2] + dy * 0.9, dx, dy
end

-- 내 버튼을 게임에 맞게 고친다
function N.input(I, h, b)
  if g == 1 then -- 다음 자리로는 저절로 뛰어간다. 닿기 전에 누른 A 는 기억했다가 쏜다
    local s = spot()
    local dx, dy = s[1] - h.x, s[2] - h.y
    local l = sqrt(dx * dx + dy * dy)
    if l > 0.5 and not h.act then
      I.mx, I.my, I.ml, I.run = dx / l, dy / l, 1, l > 1
      I.a, I.ap = false, false
    else
      I.ml, I.run = 0, false
      if not h.act then h.x, h.y = h.x + dx * min(1, 9 * DT), h.y + dy * min(1, 9 * DT) end
    end
  elseif g == 2 then I.ml, I.run = 0, false
  elseif b.mode ~= "hand" or N.cards then I.ml, I.run = 0, false end
  if b.mode ~= "hand" then I.ap, I.a = false, false end
  h.wind, h.tired = 1, false
end

-- 슛의 맞는 순간 · 너그러움
function N.aim(best, wide)
  if g == 2 then return best + N.shift, wide * N.narrow end
  if g == 1 then wide = wide * 0.72 end
  return best, wide
end

-- 덩크를 시작할 수 있나. 아니면 까닭
function N.can_dunk(dist, vr)
  if dist > 6.5 then return false, "너무 멀다" end
  if vr < 2 or dist < 1.3 then return false, "골대로 달리며!" end
  N.dist, N.q, N.tr, N.did, N.rot, N.good, N.easy = dist, {}, nil, {}, 0, nil, false
  return true
end
function N.press(h) -- 느린 화면에서 건너뛰는 프레임에도 버튼은 받는다
  if g ~= 3 or not h.up then return end
  for k, t in pairs(KEY) do if btnp(k) and #N.q < 3 then N.q[#N.q + 1] = t end end
end
local DIR = { 0, 0, 0, 0, 0, 0 }
-- 날아가는 동안 (u = 0 ~ 1, t = 뜬 뒤 초): 묘기를 차례로. 돌려주는 것: 더 돌 각도, 오른팔 방향 (없으면 보통 자세)
function N.fly(h, t, u)
  if not N.good and not N.fail then
    if not N.tr and #N.q > 0 then N.tr, N.tu = table.remove(N.q, 1), 0 X.sfx("whoosh") end
    if not btn("a") and not N.easy then -- 뗐다: 꽂는다
      if t < 0.16 then N.easy = true                                  -- 톡 눌러 뛰었다: 보통 덩크
      elseif N.tr or u < 0.7 then N.fail = N.tr and "묘기 중에 뗐다" or "너무 일찍 뗐다"
      else N.good = u > 0.88 and 5 or u > 0.78 and 3 or 1 end
    end
    if N.easy and u > 0.9 and not N.tr then N.good = 1 end
  end
  local turn, dir = N.rot, nil
  if N.tr then
    N.tu = min(1, N.tu + DT / STEP)
    local q = N.tu
    if N.tr == "spin" then turn = turn + 2 * pi * q * q * (3 - 2 * q)
    elseif N.tr == "mill" then
      local a = 1.9 - 2 * pi * q -- 뒤 위에서 앞으로 크게 한 바퀴
      DIR[1], DIR[2], DIR[3], DIR[4], DIR[5], DIR[6] = cos(a), -0.35, sin(a), cos(a), 0, sin(a)
      dir = DIR
    else -- 든 무릎 밑으로 내렸다 올린다
      local s = sin(pi * q)
      DIR[1], DIR[2], DIR[3], DIR[4], DIR[5], DIR[6] = 0.3 + s, -0.5 + s * 0.3, 3 - 5.4 * s, 0.3 + s, s, 3 - 5.6 * s
      dir = DIR
    end
    if q >= 1 then
      N.did[#N.did + 1] = N.tr
      X.note(h, SAY[N.tr]) X.sfx("perfect")
      N.tr = nil
    end
  end
  return turn, dir
end
-- 림에 닿았다 → 들어갔나. 심판 다섯의 점수도 매긴다
function N.slam()
  local ok = not N.fail and not N.tr
  local key, p = "", 0
  if ok then
    local seen = {}
    p = 28 + min(6, max(0, N.dist - 2) * 1.5) + (N.good or 0)
    for i = 1, #N.did do
      local t = N.did[i]
      p = p + TRICK[t] * (seen[t] and 0.5 or 1)
      seen[t] = (seen[t] or 0) + 1
    end
    key = (seen.spin or 0) .. (seen.mill or 0) .. (seen.leg or 0) -- 차례가 달라도 같은 묘기다
    p = p + rnd(3) - 1 -- 심판의 기분
    for i = 1, #N.used do if N.used[i] == key then p = p - 6 N.again = true break end end
    p = max(25, min(50, floor(p + 0.5)))
  end
  N.used[#N.used + 1] = ok and key or "x"
  local c = {}
  local first = rnd(5)
  for i = 1, 5 do c[i] = p // 5 + ((i + first) % 5 < p % 5 and 1 or 0) end -- 나머지는 이어진 심판들에게 하나씩
  c.sum, c.t, c.why = p, 0, not ok and (N.fail or "묘기가 안 끝났다") or N.again and "같은 묘기는 감점" or nil
  N.cards, N.fail, N.again = c, nil, nil
  N.score, N.pop = N.score + p, 0.35
  return ok
end

function N.made(h)
  if g == 1 then
    local p = N.money() and 2 or 1
    N.score, N.pop = N.score + p, 0.35
    X.note(h, "+" .. p) X.sfx("score")
  elseif g == 2 then
    N.score, N.pop = N.score + 1, 0.35
    N.narrow = max(0.3, N.narrow * 0.94)
    X.say(N.score .. "점!", 0.8, 1) X.sfx("score")
  end
end
function N.miss(h)
  if g == 2 then N.out = N.out + 1 X.say("아깝다!", 0.8, 2) end
  X.sfx("rim")
end

function N.tick(h, b)
  N.hint = max(0, N.hint - DT)
  if N.cards then N.cards.t = N.cards.t + DT end
  if g == 1 and N.time > 0 then
    local was = math.ceil(N.time)
    N.time = max(0, N.time - DT / PACE)
    if N.time == 0 then X.sfx("buzzer") elseif math.ceil(N.time) < was and N.time <= 5 then X.sfx("tick") end
  end
  if g == 1 and N.time == 0 and b.mode == "hand" and not h.act then return "over" end
end
-- 공 하나가 끝난 뒤 t 초: 다음 공을 쥐여 준다. "over" = 끝, "reset" = 처음 자리에서 다시
function N.after(t, h, b)
  if g == 1 then
    if t < 0.25 or h.act then return end
    if N.ball == 25 or N.time == 0 then return t > 0.8 and "over" or nil end
    N.ball = N.ball + 1
    b.x, b.y = rack()
    b.z = 0.9
  elseif g == 2 then
    if t < 0.5 or h.act then return end
    if N.out >= 3 then return t > 1.2 and "over" or nil end
    N.shift = (rnd() - 0.5) * 0.18 -- 맞는 순간이 공마다 조금씩 다르다
    b.x, b.y, b.z = h.x + 0.4, h.y - 1, 0.9
  else
    if t < 3 then return end
    N.cards = nil
    if #N.used == 3 then return "over" end
    N.ball = N.ball + 1
    return "reset"
  end
  b.mode, b.vx, b.vy, b.vz, b.t, b.ct = "hand", 0, 0, 0, 0, 0.22
  h.prev, h.bt, h.idle = B.copy(h.L), 0, 0
  return "ball"
end

-- ── 그리기 ──
function N.world() -- 거치대와 남은 공 (몸보다 먼저)
  if g ~= 1 or N.over then return end
  local x, y, dx, dy = rack()
  local n = 5 - (N.ball - 1) % 5 - 1
  local X0, Y0 = V.proj(x - dx * 0.12, y - dy * 0.12, 0.72)
  local X1, Y1 = V.proj(x + dx * 1.1, y + dy * 1.1, 0.72)
  local X2, Y2 = V.proj(x, y, 0)
  local X3, Y3 = V.proj(x + dx, y + dy, 0)
  line(X0, Y0, X1, Y1) line(X0, Y0 + 1, X1, Y1 + 1)
  line(X0, Y0, X2, Y2) line(X1, Y1, X3, Y3)
  for i = n, 1, -1 do
    local U, W, _, k = V.proj(x + dx * (i - 1) * 0.3, y + dy * (i - 1) * 0.3, 0.86)
    local r = floor(0.13 * k + 0.5)
    circ(U, W, r, i == n and gray(8) or 0, true) circ(U, W, r, 1) -- 회색 = 2점 공 (마지막)
  end
end

local GUIDE = {
  "[A] 누르고 있다 떼기: 쏘기 · 회색 공은 2점",
  "[A] 누르고 있다 떼기 · 맞는 자리가 공마다 다르다",
  "[B] 달리며 [A] 누르고 있다가 림 앞에서 떼기",
}
function N.hud(S, h)
  D.plate(-8, 164, 4, 24, false)
  D.label(N.LIST[g].name, 10, 16, D.INK, -1)
  D.num(N.score, 160, -1, true, N.pop > 0 and N.pop / 0.35)
  N.pop = max(0, N.pop - DT)
  D.plate(232, 404, 4, 24, true)
  local best = N.best[g] or 0
  D.label("최고", 390, 16, D.WHITE, 1)
  if best > 0 then D.num(best, 240, -1) else D.label("기록 없음", 250, 16, D.WHITE, -1) end
  if g == 1 then D.clock(math.ceil(N.time), N.time <= 5 and N.time * 4 % 2 < 1)
  else -- 자유투: 놓친 수 · 덩크: 몇 번째
    D.clock("", false)
    for i = 1, 3 do
      local x, y, on = 186 + (i - 1) * 14, 17, g == 2 and i <= N.out or g == 3 and i < N.ball
      if g == 2 and on then for k = 0, 1 do line(x - 4 + k, y - 4, x + 4 + k, y + 4, 0) line(x - 4 + k, y + 4, x + 4 + k, y - 4, 0) end
      else circ(x, y, 4, 0, on) if g == 3 and i == N.ball and frame() % 12 < 7 then circ(x, y, 2, 0, true) end end
    end
  end
  if g == 1 then -- 이 자리의 공 다섯
    for i = 1, 5 do
      local left = i >= (N.ball - 1) % 5 + 1
      circ(i * 15, 42, 5, 0, true)
      if left then circ(i * 15, 42, 5, i == 5 and gray(8) or 1, true) end
      circ(i * 15, 42, 5, 1)
    end
    D.tag("자리 " .. (N.ball - 1) // 5 + 1 .. "/5", 116, 34, true)
  end
  local c = N.cards
  if c then -- 심판 점수판: 하나씩 뒤집힌다
    local n = 0
    for i = 1, 5 do
      local u = min(1, max(0, c.t - 0.35 - i * 0.16) / 0.1)
      local x, y = 62 + (i - 1) * 56, 222
      if u > 0 then
        local w = max(2, floor(44 * u))
        rect(x + 22 - w // 2, y, w, 48, 0, true) rect(x + 22 - w // 2, y, w, 48, 1) rect(x + 23 - w // 2, y + 1, max(1, w - 2), 46, 1)
        if u >= 1 then D.num(c[i], x + 22 - D.width(c[i]) // 2, y + 7) n = n + 1 end
      end
    end
    if n == 5 then
      D.plate(334, 398, 226, 42, true)
      D.num(c.sum, 366 - D.width(c.sum) // 2, 229, false, max(0, 1 - (c.t - 1.25) / 0.35))
      if c.why then D.tag(c.why, 200, 278) end
    end
  elseif g == 3 and (h.up or N.hint <= 0) then D.tip("공중에서  ◀ ▶ 한 바퀴 · ▲ 풍차 · ▼ 다리 사이")
  elseif N.hint > 0 then D.tip(GUIDE[g]) end
end

function N.medal(i, v) -- 0 = 없음 · 1 동 · 2 은 · 3 금
  local m, n = N.LIST[i].medal, 0
  for k = 1, 3 do if v >= m[k] then n = k end end
  return n
end
return N
