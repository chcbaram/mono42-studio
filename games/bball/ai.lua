-- ai.lua — 상대와 우리 편의 판단.
-- 공격: 사람의 버튼과 같은 입력 표 K (방향 · 달리기 · A) 를 채운다: 슛 타이밍 · 꺾기 · 속임수 규칙이 사람과 같다.
local V = require("view")
local HX, HY = V.HX, V.HY
local sqrt, max, min, abs = math.sqrt, math.max, math.min, math.abs
local DT = V.DT

local A = {}
-- 상대 여덟, 쉬운 차례로. size 몸 크기 · kit 유니폼 (1 = 검정) · spd 빠르기 배 · bite 속임수에 처음 걸릴 확률 · blk 블록 배
-- err 떼는 때의 실수 (초) · far 4.5 m 밖에서 비었을 때 쏠 확률 (0.3 초마다) · hold 바깥에서 재는 시간 (초)
-- iq 머리 0 ~ 1: 가는 길을 미리 읽고 · 내 버릇 (속임수 · 돌파 · 먼 슛) 을 기억하고 · 공을 뺏으러 손을 뻗는다 (A.gap · A.bite · A.grab)
-- ease 봐주기 (아래 A.ease 의 바탕) · grab 뺏으러 손을 뻗을 마음 (없으면 iq)
-- fury 기세가 차는 배 (0 = 필살기 없음)
-- dunk 길이 비었을 때 덩크하러 뛸 마음 (초마다)
-- reb 리바운드: 공이 튄 뒤 움직이기까지 (초, 작을수록 잘 잡는다) · cut 패스 길에 있을 때 가로챌 확률 · give 2대2 에서 막혔을 때 패스할 확률 (0.3 초마다)
A.RIVALS = {
  { name = "꼬마", tip = "작고 느리다. 처음이면 여기부터", ease = 1, fury = 0, iq = 0, size = 0.8, kit = gray(3), spd = 0.76, bite = 0.95, blk = 0.2, err = 0.4, far = 0.1, hold = 4, dunk = 0, reb = 0.9, cut = 0.1, give = 0.2 },
  { name = "동네 친구", tip = "느리고 잘 속는다", ease = 0.9, fury = 0, iq = 0, size = 0.96, kit = gray(5), spd = 0.84, bite = 0.9, blk = 0.5, err = 0.32, far = 0.15, hold = 3, dunk = 0, reb = 0.6, cut = 0.25, give = 0.25 },
  { name = "골목대장", tip = "쉬지 않고 파고든다", ease = 0.85, fury = 0.2, iq = 0.3, size = 1, kit = gray(9), spd = 1, bite = 0.8, blk = 0.8, err = 0.26, far = 0.1, hold = 0.8, dunk = 2.5, reb = 0.45, cut = 0.35, give = 0.15 },
  { name = "번개", tip = "빠르고 공을 잘 뺏는다", ease = 0.8, grab = 0.9, fury = 0.25, iq = 0.35, size = 0.93, kit = gray(7), spd = 1.08, bite = 0.9, blk = 0.6, err = 0.28, far = 0.1, hold = 0.5, dunk = 1.5, reb = 0.35, cut = 0.6, give = 0.3 },
  { name = "3점 슈터", tip = "비워 두면 멀리서 쏜다", ease = 0.7, fury = 0.3, iq = 0.5, size = 1, kit = gray(12), spd = 0.96, bite = 0.65, blk = 0.9, err = 0.15, far = 0.9, hold = 2.5, dunk = 1, reb = 0.35, cut = 0.35, give = 0.45 },
  { name = "키다리", tip = "블록이 높다. 속이고 쏘자", ease = 0.65, fury = 0.25, iq = 0.7, size = 1.1, kit = 1, spd = 0.96, bite = 0.6, blk = 1.7, err = 0.17, far = 0.2, hold = 2, dunk = 3, reb = 0.2, cut = 0.5, give = 0.4 },
  { name = "덩크왕", tip = "길을 내주면 덩크한다", ease = 0.5, fury = 0.5, iq = 0.6, size = 1.06, kit = gray(14), spd = 1.02, bite = 0.6, blk = 1.2, err = 0.24, far = 0.05, hold = 0.6, dunk = 10, reb = 0.25, cut = 0.4, give = 0.2 },
  { name = "전설", tip = "약점이 없다", ease = 0.25, fury = 0.6, iq = 1, size = 1.03, kit = 1, spd = 1.08, bite = 0.35, blk = 1.5, err = 0.09, far = 0.4, hold = 1.5, dunk = 5, reb = 0.12, cut = 0.55, give = 0.6 },
}
-- 우리 편 둘 (내가 움직이지 않을 때만 쓰는 값)
A.MATES = {
  { iq = 0.5, size = 1, kit = 0, spd = 1, bite = 0.6, blk = 0.9, err = 0.2, far = 0.3, hold = 1, reb = 0.35, cut = 0.4, give = 0 },
  { iq = 0.5, size = 1.05, kit = 0, spd = 0.96, bite = 0.6, blk = 0.9, err = 0.2, far = 0.3, hold = 1, reb = 0.35, cut = 0.4, give = 0 },
}
-- 상대 i 와 그 팀: 둘째는 성격이 같고 몸이 조금 작다
A.TEAM = {}
-- 봐주기 0 ~ 2 (main 의 reset 이 공격마다 정한다: 상대의 바탕 + 이어서 진 판 + 지금 뒤진 점수). 클수록
-- 내 슛 구간이 넓고 · 상대는 느리고 늦게 막고 · 덜 넣고 · 덜 뺏고 · 리바운드에 늦다. 상대 팀에만
A.ease = 0
function A.pick(i)
  A.R = A.RIVALS[i]
  local t = {}
  for k, v in pairs(A.R) do t[k] = v end
  t.size = t.size * 0.95
  A.TEAM[1], A.TEAM[2] = A.R, t
  return A.R
end

-- ── 수비의 머리 ── 한 경기 동안 사람 공격의 버릇을 센다
local mem = { near = 0, far = 0, fake = 0 }
A.mem = mem
function A.forget() mem.near, mem.far, mem.fake = 0, 0, 0 end
-- 공 가진 h 를 막는 q 가 설 자리: 얼마나 떨어져 (m), 몇 초 앞을 내다보고. 돌파가 잦으면 물러서고 먼 슛이 잦으면 붙는다
function A.gap(q, h)
  local iq = q.R.iq
  local gx, gy = HX - h.x, HY - h.y
  local l = max(0.1, sqrt(gx * gx + gy * gy))
  local n = mem.near + mem.far
  local g = 1.4 + (h.team == 0 and n > 2 and iq * (mem.near / n - 0.5) * 0.9 or 0)
  if (h.vx * gx + h.vy * gy) / l > 3.5 then g = g + 0.6 * iq end -- 달려든다: 길목으로
  if q.team == 1 then g = g + 0.35 * A.ease end
  return min(g, l * 0.6), 0.25 * iq
end
function A.bite(q, h) -- 슛 동작에 바로 뛸 확률. 속임수를 자주 쓰면 덜 속는다
  return max(0.1, q.R.bite * (1 - q.R.iq * min(0.75, mem.fake * 0.12)) - 0.2 * h.fakes)
end
function A.grab(q, sep, low) -- 지금 손을 뻗을까 (공이 낮을 때 더)
  return sep < 1.5 and rnd() < (q.R.grab or q.R.iq) * (low and 0.9 or 0.25) * (q.team == 1 and max(0, 1 - 0.6 * A.ease) or 1) * DT
end

local R -- 지금 공을 가진 선수의 성격
function A.start(r)
  R = r
  A.hold = (0.2 + rnd() * 0.6) * R.hold               -- 바깥에서 재는 시간
  A.back, A.push, A.tries = 0, 0, 0       -- 물러나는 시간 · 막힌 채 파고든 시간 · 물러난 횟수
  A.side = rnd() < 0.5 and 1 or -1       -- 어느 쪽으로 돌아 들어갈까
  A.look, A.stuck, A.fake, A.rel, A.see = 0.3, 0, false, 0, 0.3
end

local function len(x, y) return sqrt(x * x + y * y) end

-- ── 2대2: 공 없는 선수 ──
-- p 가 비었나: 1.7 m 안에 수비가 없고, 공에서 오는 길 0.8 m 안에도 없다
function A.open(p, h, DEF)
  local dx, dy = p.x - h.x, p.y - h.y
  local l = max(0.1, dx * dx + dy * dy)
  for i = 1, #DEF do
    local q = DEF[i]
    local x, y = q.x - h.x, q.y - h.y
    if len(q.x - p.x, q.y - p.y) < 1.7 then return false end
    local u = (x * dx + y * dy) / l
    if u > 0.08 and u < 1 and len(x - dx * u, y - dy * u) < 0.8 then return false end
  end
  return true
end

-- 공 없는 공격수: 벌릴 자리 (구석 · 옆 · 가운데 3점 줄, 자유투 줄 양쪽) 를 고르거나 골밑으로 뛰어든다
local SPOT = { { 12.2, 0.7 }, { 8.1, 2.3 }, { 5.8, 7.5 }, { 8.1, 12.7 }, { 12.2, 14.3 }, { 9.8, 4.3 }, { 9.8, 10.7 } }
function A.space(J, p, h, DEF)
  p.planT = p.planT - DT
  local hd = len(HX - h.x, HY - h.y)
  if len(p.x - h.x, p.y - h.y) < 2.6 then p.planT = min(p.planT, p.plan == "dive" and 1 or 0) end -- 공 가진 사람과 겹치면 비켜 준다
  if p.planT <= 0 then
    if p.plan ~= "dive" and p.plan and hd > 3.5 and rnd() < 0.4 then
      p.plan, p.planT, p.gx, p.gy = "dive", 1.5, HX - 0.9, HY + (p.y > HY and 0.7 or -0.7)
    else
      local best
      for i = 1, #SPOT do
        local x, y = SPOT[i][1], SPOT[i][2]
        local near = 3
        for j = 1, #DEF do near = min(near, len(DEF[j].x - x, DEF[j].y - y)) end
        local v = near * 0.6 - abs(len(x - h.x, y - h.y) - 6) * 0.5 - len(x - p.x, y - p.y) * 0.25 + rnd() * 1.5
        if not best or v > best then best, p.gx, p.gy = v, x, y end
      end
      p.plan, p.planT = "spot", 0.8 + rnd() * 1.3
    end
  end
  local dx, dy = p.gx - p.x, p.gy - p.y
  local l = len(dx, dy)
  if l > 0.3 then J.mx, J.my, J.ml, J.run = dx / l, dy / l, 1, l > 1.5 else J.mx, J.my, J.ml, J.run = 0, 0, 0, false end
  J.ap = false
end

-- 공 없는 공격수를 맡은 수비 → 갈 곳 x, y, 서두르나. 골대 · 공 쪽으로 처져 있다가, 동료가 제쳐지면 골밑을 막으러 간다
function A.cover(q, h)
  local m, d = q.man, h.man
  local gx, gy = HX - h.x, HY - h.y
  local gl = max(0.1, len(gx, gy))
  local beaten = gl < 6.5 and (len(HX - d.x, HY - d.y) > gl + 0.3 or d.stun > 0.3)
  q.help = beaten and q.help + DT or 0
  if q.help > 0.12 + q.R.reb * 0.6 then
    local k = min(1.3, gl * 0.5)
    return h.x + gx / gl * k, h.y + gy / gl * k, true
  end
  local mx, my = HX - m.x, HY - m.y
  local ml = max(0.1, len(mx, my))
  local sag = max(0.8, min(1.9, ml * 0.28))
  local x, y = m.x + mx / ml * sag + (h.x - m.x) * 0.1, m.y + my / ml * sag + (h.y - m.y) * 0.1
  return x, y, len(x - q.x, y - q.y) > 1.6
end

-- clock: 남은 초, p · sep: 내가 막고 있는 정도 · 거리, best: 딱 맞는 순간 (뛴 뒤 초), gather: 모으는 시간
-- mate: 비어 있는 우리 편 (없으면 nil), full: 필살기를 쓸 수 있다
function A.attack(K, h, d, clock, p, sep, best, gather, mate, full)
  K.mx, K.my, K.ml, K.run, K.a, K.ap, K.bp, K.pass, K.to = 0, 0, 0, false, false, false, false, false, nil
  if h.act then
    if h.act == "shot" then
      if A.fake then K.a = h.st < 0.16 else K.a = h.st - gather < A.rel end
    end
    return
  end
  local gx, gy = HX - h.x, HY - h.y
  local dist = max(0.1, sqrt(gx * gx + gy * gy))
  gx, gy = gx / dist, gy / dist

  if full and p < 0.45 then -- 필살기: 골대로 달리고 있으면 덩크, 먼 슛을 좋아하면 밖에서 불꽃 슛
    local vr = h.vx * gx + h.vy * gy
    if dist < 5.8 and dist > 1.2 and vr > 1.5 or R.far > 0.5 and dist > 6.3 and dist < 8 then
      A.fake, A.rel = false, max(0.03, best + (rnd() + rnd() - 1) * R.err)
      K.mx, K.my, K.ml, K.run, K.ap, K.a = gx, gy, 1, true, true, true
      return
    end
    A.hold = 0
  end

  -- 쏠까: 시간이 없거나 · 골밑이거나 · 앞이 비었으면. 막혀 있으면 가끔 속임수
  A.look = A.look - DT
  if A.hold > 0 and R.far > 0.5 and p < 0.3 and dist < 7.6 then A.hold = 0 end -- 슈터는 비면 바로
  local late = clock < 2.2
  local go, fake = late or dist < 1.9, false
  if not late and A.tries < 2 and clock > 7 and (A.push > 1.7 or go and p > 0.35 and rnd() < 0.5) then -- 막혔다: 밖으로 나와 다시
    A.back, A.push, A.tries, A.hold, go = 0.9, 0, A.tries + 1, 0.3 + rnd() * 0.6 * R.hold, false
  end
  if A.back > 0 and not late then go = false end
  if not go and A.look <= 0 and A.hold <= 0 then
    A.look = 0.3
    if A.back > 0 then
    elseif p < 0.3 then go = dist < 7.6 and rnd() < (dist < 4.5 and 0.7 or R.far)
    elseif sep < 2 and dist < 6.5 and h.fakes < 2 and rnd() < 0.2 then go, fake = true, true end
  end
  A.see = A.see - DT
  if mate and A.see <= 0 and clock > 0.8 and (p > 0.2 or not go) then -- 줄까: 막혔거나, 비어 있는 편이 골밑이면
    A.see = 0.3
    local near = len(HX - mate.x, HY - mate.y)
    if rnd() < (near < 3.5 and near < dist and R.give + 0.25 or p > 0.2 and R.give or R.give * 0.2) then K.pass, K.to = true, mate return end
  end
  if go then
    A.fake = not late and h.fakes < 2 and (fake or p > 0.4 and rnd() < 0.5)
    A.rel = max(0.03, best + (rnd() + rnd() - 1) * R.err) -- 떼는 때의 실수 (초)
    K.ap, K.a = true, true
    return
  end

  -- 옆줄 가까이면 가운데 쪽으로
  if abs(h.y - 7.5) > 4.5 and gx * A.side * (7.5 - h.y) < 0 then A.side = -A.side end
  local nx, ny = -gy * A.side, gx * A.side
  K.ml = 1
  if d.cont >= 0 then A.hold, K.mx, K.my, K.run = 0, gx, gy, true return end -- 헛뛰었다: 곧장
  if A.back > 0 then
    A.back = A.back - DT
    if dist < 6.5 then K.mx, K.my = nx * 0.6 - gx * 0.8, ny * 0.6 - gy * 0.8 return end
  end
  if A.hold > 0 and clock > 7 then
    A.hold = A.hold - DT
    K.mx, K.my = nx, ny
    return
  end
  K.run = true
  if R.dunk > 0 and dist > 1.5 and dist < 3.3 and p < 0.35 and not h.tired and h.vx * gx + h.vy * gy > 3.4 and rnd() < R.dunk * DT then K.mx, K.my, K.ap, K.a, A.fake = gx, gy, true, true, false return end -- 길이 비었다: 덩크
  if p > 0 and sep < 2.3 then -- 막혔다: 비스듬히 돌다가, 막히거나 마음이 바뀌면 반대로 꺾는다
    K.mx, K.my = gx * 0.5 + nx * 0.87, gy * 0.5 + ny * 0.87
    A.push = A.push + DT
    local slow = h.vx * h.vx + h.vy * h.vy < 2.5
    A.stuck = slow and A.stuck + DT or 0
    if A.stuck > 0.3 or h.cutT <= 0 and sep < 1.8 and rnd() < 1.2 * DT then A.side, A.stuck = -A.side, 0 end
  else K.mx, K.my = gx, gy end
end

-- 공이 떠 있거나 흐를 때 (슛이 날아가는 중 · 리바운드): 떨어질 자리로 뛰어가 때맞춰 점프
function A.loose(P)
  for i = 1, #P do
    local p = P[i]
    local r = p.R.reb + (p.team == 1 and 0.3 * A.ease or 0)
    p.wake, p.leap = r * (0.7 + rnd() * 0.6), rnd() < 1 - r
  end
end
-- first: 팀에서 공에 가장 가깝다. 아니면 골대 반대쪽에 자리만 잡는다
function A.chase(J, p, b, live, first)
  J.mx, J.my, J.ml, J.run, J.ap = 0, 0, 0, false, false
  local x, y, late
  if b.mode == "fly" or live and not first then -- 골대 앞 1.6 m (던진 쪽) 에서 기다린다. 둘째는 옆으로 비켜서
    local ux, uy = (b.x0 or b.x) - HX, (b.y0 or b.y) - HY
    local l = max(0.1, sqrt(ux * ux + uy * uy))
    ux, uy = ux / l, uy / l
    if not first then
      local o = (p.x - HX) * uy - (p.y - HY) * ux > 0 and 0.9 or -0.9
      ux, uy = ux * 0.45 + uy * o, uy * 0.45 - ux * o
    end
    x, y = HX + ux * 1.6, HY + uy * 1.6
  elseif live then
    p.wake = p.wake - DT
    if p.wake > 0 then return end
    local fall = function(z) -- 높이 z 까지 떨어지는 데 걸리는 초
      return b.z > z and (b.vz + sqrt(b.vz * b.vz + 19.6 * (b.z - z))) / 9.8 or 0
    end
    local t = fall(1.8)
    x, y = b.x + b.vx * max(t, 0.15), b.y + b.vy * max(t, 0.15)
    t = fall(2.5)
    late = p.leap and t > 0.1 and t < 0.36
  else return end
  local dx, dy = x - p.x, y - p.y
  local l = sqrt(dx * dx + dy * dy)
  if late and l < 1 then J.ap, p.leap = true, false end
  if l > 0.25 then J.mx, J.my, J.ml, J.run = dx / l, dy / l, 1, l > 0.8 end
end

return A
