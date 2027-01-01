-- 1대1 · 2대2 농구 — 흰 팀 (나) 과 검은 팀 (상대) 이 한 골대에서 번갈아 공격. 공격마다 24 초, 11 점 먼저. 그림 · 동작은 전달 시안 (play.js), 조작 · 규칙은 design.md.
local V = require("view")
local B = require("body")
local A = require("ai")
local W = require("words")
local M = require("screens")
local D = require("hud")
local N = require("mini")
local C, CF = B.clips, B.fps
local HX, HY, HZ = V.HX, V.HY, V.HZ
local sin, cos, atan, sqrt, pi, floor = math.sin, math.cos, math.atan, math.sqrt, math.pi, math.floor
local max, min, abs = math.max, math.min, math.abs

local DT, PACE = V.DT, V.PACE -- 아래의 초는 게임 초 (실제보다 15 % 빨리 흐른다). 버튼 시간만 PACE 를 곱해 실제 초로
local LINE3 = 6.75            -- 3점 거리 (m)
-- 슛: A 를 누르면 모으고 (GATHER) 뛴다 (AIR). 뛴 뒤 떼는 순간이 세기 — 뛰기 전에 떼면 속임수. 시간은 초
local GATHER, AIR, JUMP = 0.3, 0.84, 0.85
local HOP = 0.5               -- 막는 · 잡는 점프: 캡처 (서전트 30 cm 쯤) 에 더하는 높이 (m)
local function arc(u) return u > 0 and u < 1 and 1 - abs(2 * u - 1) ^ 2.5 or 0 end -- 점프 높이 0 ~ 1: 꼭대기에서 조금 머문다
local WALK, RUN = 3.6, 6.6    -- 드리블 · 달리기 빠르기 (m/s)
local TIRE, REST = 2.2, 3.4   -- 달리기 기운: 계속 달리면 바닥나는 · 쉬면 가득 차는 시간 (초)
local LIMIT, AGAIN = 24, 14    -- 공격 시간 · 공격 리바운드 뒤 시간 (초)
local GOAL = 11               -- 먼저 넣으면 이기는 점수
local PASS = 11               -- 패스 빠르기 (m/s)
local TAP = 0.2 * PACE               -- B 를 이보다 짧게 눌렀다 떼면 패스 (초)
local REACH, TOUCH = 0.22 + 0.21 * PACE, 0.22 -- 뺏는 손: 남은 초. TOUCH 에서 공에 닿는다
local LUNGE = 0.42                    -- 내가 뺏을 때 몸을 내밀고 있는 초 (빗나가 굳어도 이 동안은 뒤로 젖히지 않는다)
local SHORT = 0.3 * PACE             -- 이보다 짧게 눌렀다 떼면 수비의 B = 뺏기 · SELECT = 선수 바꾸기 (길게는 달리기 · 카메라). 0.19 초는 사람 손에 빡빡하다
local GLIDE = 0.5 * PACE             -- 저절로 바뀐 선수가 하던 대로 움직이는 동안
local KEEP, LATE = 1.5 * PACE, 0.2 * PACE -- SELECT 로 고른 선수는 이 동안 저절로 안 바뀐다 · 우리 편이 더 가까운 지 이만큼 되면 바뀐다
local AUTO = 0.45 * PACE             -- 조작이 저절로 넘어간 뒤 이 동안의 SELECT 는 무시 (같은 뜻으로 누른 것이라 도로 바뀐다)
local P, OFF, DEF = {}, {}, {} -- 모든 선수 · 공격 팀 · 수비 팀
local me                      -- 내가 움직이는 선수
local ZOOM = 46               -- 처음 크기 (1 m = px, 화면 가운데에서)
local h, d, b                 -- 공을 가진 (패스를 받을 · 던진) 공격수 · 그를 맡은 수비수 · 공
local I, K = {}, {}           -- 내 버튼 · 공격수에게 가는 입력 { mx, my, ml (방향), run, a, ap, bp, tap, pass }. 나머지 선수는 p.J
local S = { n = 1, mine = 0, his = 0, turn = 0, clock = LIMIT, popT = { [0] = 0, 0 }, powTip = 6, hint = { [0] = 5, 5, 4 }, made = 0, shots = 0, blk = 0, stl = 0, reb = 0, ast = 0, screen = "intro", screenT = 0, stage = 1, tab = 1, beat = 0, help = 0, mini = nil, pow = { [0] = 0, 0 }, cine = 0, skip = 0, boom = 0, msg = "", msgT = 0, msgA = 0, msgK = 0, msgY = 34, swish = 0, after = -1, fade = 0, snap = true, t = 0, autoT = 0, glideT = 0, keepT = 0, lateT = 0, mark = 0,
  zoom = ZOOM, wide = 1, run = 0, abuf = 0, note = "", noteT = 0, gauge = 0 }
local PUFF = {}               -- 바닥 먼지 { x, y, t }
local P1, P2, P3 = {}, {}, {} -- 자세를 섞을 때 쓰는 표 (프레임마다 새로 만들지 않는다)

local function clamp(v, a, z) return v < a and a or v > z and z or v end
local function len(x, y) return sqrt(x * x + y * y) end
local function turn(a, to, r) -- a 를 to 쪽으로 r 까지만 돌린다
  local e = (to - a + pi) % (2 * pi) - pi
  return a + clamp(e, -r, r)
end

-- 소리는 여기 한곳
local function sfx(name, v)
  if name == "bounce" then snd.tone(95, 45, { wave = "sine", to = 60, vol = v or 0.5, ch = 1 })
  elseif name == "pass" then snd.tone(420, 70, { wave = "noise", vol = 0.18, ch = 2 })
  elseif name == "shot" then snd.tone(300, 60, { wave = "noise", vol = 0.12, ch = 2 })
  elseif name == "swish" then snd.tone(2400, 220, { wave = "noise", to = 900, vol = 0.3, ch = 2 })
  elseif name == "rim" then snd.tone(520, 130, { wave = "tri", to = 430, vol = 0.5, ch = 3 })
  elseif name == "skid" then snd.tone(1500, 90, { wave = "square", to = 2100, vol = 0.1, ch = 3 }) -- 운동화 끌리는 소리
  elseif name == "jump" then snd.tone(180, 90, { wave = "sine", to = 320, vol = 0.25, ch = 3 })
  elseif name == "swipe" then snd.tone(700, 90, { wave = "noise", to = 2600, vol = 0.28, ch = 3 }) -- 뺏는 손: 휙
  elseif name == "slam" then snd.tone(70, 260, { wave = "sine", to = 38, vol = 0.7, ch = 1 }) snd.tone(300, 160, { wave = "noise", vol = 0.5, ch = 2 })
  elseif name == "whoosh" then snd.tone(500, 420, { wave = "noise", to = 2600, vol = 0.3, ch = 2 })
  elseif name == "block" then snd.tone(140, 120, { wave = "noise", vol = 0.5, ch = 2 })
  elseif name == "perfect" then snd.tone(1320, 90, { wave = "tri", vol = 0.3, ch = 4 })
  elseif name == "tick" then snd.tone(880, 50, { wave = "square", vol = 0.15, ch = 4 })
  elseif name == "buzzer" then snd.tone(190, 600, { wave = "square", vol = 0.35, ch = 4 })
  elseif name == "win" then snd.play("C5:110 E5:110 G5:110 C6:320", { vol = 0.3, ch = 4 })
  elseif name == "lose" then snd.play("G4:160 E4:160 C4:380", { vol = 0.3, ch = 4 })
  elseif name == "lost" then snd.play("E4:90 C4:160", { vol = 0.25, ch = 4 })
  elseif name == "score" then snd.play("G5:70 C6:140", { vol = 0.25, ch = 4 }) end
end

local function player(x, y, th, team, i) -- team 0 = 우리 · 1 = 상대, i = 팀에서 몇째
  local R = team == 0 and A.MATES[i] or A.TEAM[i]
  local spd = team == 1 and R.spd * (1 - 0.08 * A.ease) or R.spd
  return { x = x, y = y, z = 0, th = th, vx = 0, vy = 0, lean = 0, team = team, R = R, kit = R.kit, size = R.size, spd = spd, L = {}, J = { mx = 0, my = 0, ml = 0 },
    wind = 1, tired = false, -- 달리기 기운 0 ~ 1, 바닥나면 0.35 찰 때까지 못 달린다
    -- 공격: act = nil (드리블) · "shot" (슛) · "fake" (속임수), st = 누른 뒤 초, cf = 클립 프레임, w = 멈춤 ~ 달림 섞기
    act = nil, st = 0, cf = 0, fakes = 0, cuts = 0, cutT = 0, idle = 0, move = 0, w = 0, bt = 1, prev = nil,
    hot = 0, toss = 0, vz = 0, hop = 0, -- 막 패스를 받은 뒤 남은 초 · 손을 뻗은 정도 (패스 · 받기) · 떨어지는 빠르기 (뛰어서 패스한 뒤)
    plan = nil, planT = 0, call = 0, open = false, -- 공 없는 공격: 갈 곳, 바꿀 때까지 초, 손 들기 0 ~ 1, 비었나
    -- 수비: man = 맡은 공격수 (공격수는 자기를 맡은 수비수), cont = 막는 점프의 클립 프레임 (-1 = 안 뜀), stun = 굳은 초, reach = 뺏는 손 (초), lunge = 몸 내밀기 (초), rw = 걸음 ~ 달림 섞기
    man = nil, back = 0, side = 0, sideR = 0, cont = -1, stun = 0, reach = 0, lunge = 0, rw = 0, lag = 0, help = 0 }
end

-- 공을 다룰 사람이 p 로. 우리 편이면 내가 그 선수가 되고, 상대의 패스면 그를 맡은 선수가 된다
local function take(p)
  if h and h ~= p and h.act then h.act, h.kind, h.up, h.vz = nil, nil, false, 0 end -- 떠 있던 선수는 그대로 내려온다
  h, d = p, p.man
  local was = me
  if p.team == 0 then me = p elseif S.n > 1 then me = d end
  if me ~= was and p.team == 1 then S.autoT = AUTO end
end

-- 큰 글 (words.lua). kind: 1 = 나에게 좋은 일 · 2 = 나쁜 일 · 0 = 그냥. 공이 화면 위쪽에 있으면 아래에 띄워 공과 골대를 가리지 않는다
local function say(s, t, kind, y)
  S.msg, S.msgT, S.msgA, S.msgK = s, t, 0, kind or 0
  local _, Y = V.proj(b.x, b.y, b.z)
  S.msgY = y or Y < 150 and 200 or 36
end

local function reset() -- 공격 한 번을 처음부터. S.turn: 0 = 내 공격, 1 = 상대 공격
  S.keepT, S.glideT, S.lateT = 0, 0, 0
  for t = 1, 3 do local L = t == 1 and P or t == 2 and OFF or DEF for i = #L, 1, -1 do L[i] = nil end end
  A.ease = min(2, A.RIVALS[S.stage].ease + 0.25 * S.help + 0.1 * max(0, S.his - S.mine - 2)) -- 봐주기
  local side = rnd() < 0.5 and 1 or -1
  for i = 1, S.n do -- 첫째는 가운데 바깥, 둘째는 옆 3점 줄
    local p = i == 1 and player(6.2, 7.5 + (rnd() - 0.5) * 3, 0, S.turn, 1) or player(8.4, 7.5 + side * 5, 0, S.turn, i)
    local q = i == 1 and player(8.0, 7.5, pi, 1 - S.turn, 1) or player(9.7, 7.5 + side * 3.4, pi, 1 - S.turn, i)
    OFF[i], P[#P + 1] = p, p
    if S.mini then p.x, p.y = N.place() -- 미니 게임: 혼자
    else p.man, q.man, DEF[i], P[#P + 1] = q, p, q, q end
    B.pose(C.idle, 0, true, p.L) -- 바로 그려도 되게 첫 자세를 채워 둔다
    B.guard_arms(B.pose(C.back, 0, true, q.L), S.t)
  end
  me = S.turn == 0 and OFF[1] or DEF[1]
  take(OFF[1])
  b = { mode = "hand", x = 0, y = 0, z = 1, vx = 0, vy = 0, vz = 0, t = 0 }
  S.after, S.fade, S.snap, S.noteT, S.gauge, S.clock, S.abuf = -1, 0.35, true, 0, 0, LIMIT, 0
  S.live = false -- 공을 다투는 중 (빗나감 · 블록)
  S.cine, S.boom = 0, 0
  if not S.mini then say(S.turn == 0 and "공격" or "수비", 0.9, 0, 36) end
  A.start(h.R)
end

local X = { sfx = sfx, say = say } -- mini.lua 가 쓰는 것
local function new_game()
  S.mine, S.his, S.turn, S.made, S.shots, S.blk, S.stl, S.reb, S.ast = 0, 0, 0, 0, 0, 0, 0, 0, 0
  S.pow[0], S.pow[1] = 0, 0
  A.forget()
  A.pick(S.stage)
  if S.mini then N.start(S.mini, X) end
  reset()
  S.screen, S.screenT, S.pickT = "intro", 0, 0
end
local function start_game()
  S.screen, S.fade = "play", 0.35
  if not S.mini then say(GOAL .. "점 먼저!", 1.4, 1, 36) end
end

local function puff(x, y) -- 바닥 먼지
  if #PUFF >= 6 then table.remove(PUFF, 1) end
  PUFF[#PUFF + 1] = { x = x, y = y, t = 0 }
end

local function hand_z(p) return max(p.L[48], p.L[57]) * 0.01 * p.size + p.hop end -- 높은 쪽 손 (m)

local function note(p, s) S.noteP, S.note, S.noteT = p, s, 0.8 end -- 선수 p 머리 위 작은 글
-- 기세 = 화면의 「필살」 막대 (팀마다): 좋은 일마다 찬다. 가득 차면 B 를 누른 채 A 로 필살기. 상대는 성격 (fury) 만큼 덜 · 더 찬다
function X.note(p, s) note(p, s) end
local function power(team, v)
  if S.mini or S.pow[team] >= 1 then return end
  S.pow[team] = min(1, S.pow[team] + v * (team == 1 and A.R.fury or 1))
  if S.pow[team] >= 1 then
    note(team == 0 and me or h.team == 1 and h or d, team == 0 and "필살기 준비!" or "상대 필살기 준비!") sfx(team == 0 and "perfect" or "tick")
  end
end

local function put_ball(lx, ly, lz) -- 로컬 (cm) → 공 자리
  local m = 0.01 * h.size
  local c, s = cos(h.th) * m, sin(h.th) * m
  local z = lz * m + h.z + h.hop
  if z < 0.12 then z = 0.12 end
  if not h.act and z < 0.2 and b.z >= 0.2 then sfx("bounce") end -- 드리블이 바닥에 닿음
  if not h.act then lx = lx + h.lean * (107 + 136 * (1 - min(1, lz / 110))) end -- 달릴 때는 앞으로 민다: 바닥에서 더 앞 (최고 68 cm)
  lx = lx + lz * h.lean
  local x, y = h.x + c * lx - s * ly, h.y + s * lx + c * ly
  if b.ct and b.ct > 0 then -- 막 잡은 공은 0.2 초 동안 손으로 끌려온다
    local k = min(1, DT / b.ct)
    b.ct = b.ct - DT
    x, y, z = b.x + (x - b.x) * k, b.y + (y - b.y) * k, b.z + (z - b.z) * k
  end
  b.x, b.y, b.z = x, y, z
end

-- 달리면 기운이 줄고 아니면 찬다. want = 달리려 하나 → 달릴 수 있나
local function can_run(p, want)
  local run = want and not p.tired
  p.wind = clamp(p.wind + (run and -DT / TIRE or DT / REST), 0, 1)
  if p.wind <= 0 then p.tired = true elseif p.wind >= 0.35 then p.tired = false end
  return run
end

-- 수비가 골대 쪽을 막고 있는 정도 0 ~ 1 (1 m 안에서 손을 들고 뛰면 1)
local function pressure() -- 정도, 그 수비수까지 거리, 그 수비수
  local gx, gy = HX - h.x, HY - h.y
  local gl = len(gx, gy)
  local best, sep, who = -1, 99, d
  for i = 1, #DEF do
    local q = DEF[i]
    local dx, dy = q.x - h.x, q.y - h.y
    local l = len(dx, dy)
    local p = dx * gx + dy * gy < 0.3 * l * gl and 0 or clamp((2.3 - l) / 1.2, 0, 1) * (q.cont >= 0 and 1 or 0.5) -- 옆 · 뒤에 있으면 방해가 안 된다
    if p > best or p == best and l < sep then best, sep, who = p, l, q end
  end
  return max(0, best), sep, who
end
-- 딱 맞는 순간 (뛴 뒤 초) 과 너그러움: 멀수록 오래 눌러 세게. 멀거나 · 수비가 붙거나 · 달리며 쏘면 좁아진다
local function aim()
  local dist = len(HX - h.x, HY - h.y)
  local p = pressure()
  local wide = clamp(1.3 - 0.06 * dist, 0.75, 1.2) * (1 - 0.45 * p) * (1 - 0.25 * min(1, len(h.vx, h.vy) / 3))
  if h.team == 0 then wide = wide * (1.15 + 0.3 * A.ease) end
  if h.hot > 0 then wide = wide * 1.3 end -- 패스를 받아 바로 쏘면 너그럽다
  if h.kind == "lay" then return 0.24, 0.08 * (1 - 0.45 * p), 0.2 * (1 - 0.45 * p), dist, p end
  if h.kind == "fire" then wide = max(wide, 0.7) * 2 end
  local best = clamp(0.2 + 0.034 * dist, 0.22, 0.5)
  if S.mini then best, wide = N.aim(best, wide) end
  return best, max(0.02, 0.05 * wide), 0.14 * wide, dist, p -- 아무리 좁아도 한 프레임은 맞는다
end

local function shoot(t) -- t = 뛴 뒤 초
  local best, tight, loose, dist, p = aim()
  local e = t - best
  local _, sep, q = pressure()
  local a = abs(e)
  if h.team == 0 then S.shots = S.shots + 1 end
  sfx("shot")
  if h.kind ~= "fire" and p > 0 and q.cont >= 0 and hand_z(q) > b.z - 0.1 and rnd() < (q == me and (1.9 - sep) * 0.55 or (1.7 - sep) * 0.45 * q.R.blk * (q.team == 1 and max(0.3, 1 - 0.35 * A.ease) or 1)) then -- 블록: 뛴 손이 공 높이까지 왔을 때, 가까울수록
    local k = 1 / max(0.1, len(h.x - HX, h.y - HY))
    b.mode, b.vx, b.vy, b.vz = "free", (h.x - HX) * k * 4 + rnd() - 0.5, (h.y - HY) * k * 4 + rnd() * 2 - 1, 1.5
    say(q.team == 0 and "블록!" or "막혔다!", 0.9, q.team == 0 and 1 or 2) sfx("block")
    if q.team == 0 then S.blk = S.blk + 1 sfx("perfect") end power(q.team, 0.35)
    S.live, b.t = true, 0
    A.loose(P)
    return
  end
  local chance
  if a <= tight then
    chance = 0.98 - 0.2 * p
    if h == me then note(h, "완벽!") sfx("perfect") end
    power(h.team, 0.12)
  else
    chance = a <= loose and 0.9 - 0.6 * (a - tight) / (loose - tight) or 0.04
    if h == me then note(h, a <= loose and (e < 0 and "조금 일찍" or "조금 늦게") or e < 0 and "너무 일찍" or "너무 늦게") end
  end
  if h.team == 1 then chance = chance * (1 - 0.22 * A.ease) end
  b.make, b.pts = rnd() < chance, dist > LINE3 and 3 or 2
  b.ast = b.from and b.from ~= h and S.t - h.gotT < 3 and b.from -- 받은 지 3 초 안에 쏘면 도움
  A.loose(P)
  b.mode, b.t, b.T = "fly", 0, 0.62 + dist * 0.065
  b.x0, b.y0, b.z0 = b.x, b.y, b.z
  b.air = false
  if b.make then b.x1, b.y1, b.z1 = HX, HY, HZ + 0.05
  else -- 일찍 떼면 짧고 (앞쪽 림), 늦게 떼면 길다 (뒤쪽 림). 아주 일찍이면 림에도 안 닿는다
    local ux, uy = (HX - h.x) / max(0.1, dist), (HY - h.y) / max(0.1, dist)
    local off, side = (e < 0 and -0.26 or 0.26), (rnd() - 0.5) * 0.3
    if e < -loose * 1.6 then off, b.air = -0.3 - min(1.2, (-e - loose) * 6), true end
    b.x1, b.y1, b.z1 = HX + ux * off - uy * side, HY + uy * off + ux * side, HZ + (b.air and -0.3 or 0.08)
  end
  b.arc = 1.2 + dist * 0.12
  b.word, b.fire = h.kind == "lay" and "레이업!" or h.kind == "fire" and "불꽃 슛!", h.kind == "fire"
  if h.kind == "lay" then b.T, b.arc = 0.4, 0.45
  elseif b.fire then b.T, b.arc = b.T * 0.8, b.arc * 0.8 S.pow[h.team] = 0 sfx("whoosh") end
end

-- 달리다 반대로 꺾기: 바로 속도가 붙고, 가까운 수비수는 휘청한다. 상대 수비는 같은 공격에서 되풀이하면 덜 속고,
-- 나는 꺾기 전 쪽으로 따라 뛰고 있을 때만 속는다.
local function crossover(mx, my, sp)
  local ox, oy = h.vx / sp, h.vy / sp
  h.vx, h.vy, h.cutT = mx * sp * 0.8, my * sp * 0.8, 0.9
  h.wind = max(0, h.wind - 0.15)
  puff(h.x, h.y) sfx("skid")
  if not d then return end -- 혼자 (미니 게임)
  local sep = len(d.x - h.x, d.y - h.y)
  local fooled
  if d == me then fooled = d.vx * ox + d.vy * oy > 2 else fooled = rnd() < max(0.15, 0.8 - 0.25 * h.cuts) end
  if sep < 2.6 and d.cont < 0 and d.stun <= 0 and fooled then
    d.stun = d == me and 0.4 or sep < 1.8 and 1.0 or 0.7
    if d == me then note(d, "휘청!") else note(h, "제쳤다!") power(0, 0.1) end
  end
  h.cuts = h.cuts + 1
end

-- 패스: 공은 받을 사람의 가슴을 따라간다 (step_ball). 던진 순간부터 받는 선수가 공격수 (h)
local function pass(to)
  local p = h
  b.mode, b.t, b.T = "pass", 0, clamp(len(to.x - p.x, to.y - p.y) / PASS, 0.15, 0.9)
  b.x0, b.y0, b.z0, b.from = b.x, b.y, b.z, p
  for i = 1, #DEF do DEF[i].tried = false end
  p.act, p.vz, p.toss, p.chase, p.planT, p.cutT, p.w = nil, 0, 1, false, 0, 0, 0
  take(to)
  d.lag = 0.15 + rnd() * 0.2 -- 맡은 수비수가 알아채기까지
  S.abuf, S.gauge = 0, 0
  sfx("pass")
end
-- 받을 사람: 방향키 쪽에 가까운 우리 편
local function mate(mx, my)
  local who, best
  for i = 1, #OFF do
    local p = OFF[i]
    if p ~= h then
      local dx, dy = p.x - h.x, p.y - h.y
      local v = (dx * mx + dy * my) / max(0.1, len(dx, dy))
      if not best or v > best then who, best = p, v end
    end
  end
  return who
end

-- 무엇을 할까: 골대로 달리며 = 덩크 · 걸어가며 = 레이업 · 아니면 점프 슛. 기세가 가득한 우리 팀이 B 를 누른 채면 필살 덩크 · 불꽃 슛 (멀 때)
local PRE, HANGT = 0.12, 0.3 -- 덩크: 발 구르기 · 림에 매달리는 시간 (초)
local function start_shot()
  local gx, gy = HX - h.x, HY - h.y
  local dist = max(0.1, len(gx, gy))
  local vr = (h.vx * gx + h.vy * gy) / dist -- 골대로 가는 빠르기
  local full = S.pow[h.team] >= 1 and K.run
  h.kind = nil
  if h.x < 12.9 then
    if full and dist < 6.2 and dist > 1 and vr > 1 then h.kind = "big"
    elseif K.run and not h.tired and dist > 1 and dist < 3.5 and vr > 3 then h.kind = "dunk"
    elseif dist > 0.9 and dist < 3.2 and vr > 1.2 then h.kind = "lay" end
  end
  if full and not h.kind then h.kind = "fire" end
  if S.mini then
    h.kind = nil
    if S.mini == 3 then
      local ok, why = N.can_dunk(dist, vr)
      if not ok then S.abuf = 0 note(h, why) return end
      h.kind = "big"
    end
  end
  h.up, h.auto = false, false
  if h.team == 0 then local k = dist < 3.5 and "near" or "far" A.mem[k] = A.mem[k] + 1 end
  h.act, h.st, h.cf, h.prev, h.bt = "shot", 0, 4, B.copy(h.L), 0
  for i = 1, #DEF do -- 수비수가 알아채는 때
    local q = DEF[i]
    if q ~= me then q.react, q.wait = 0.08 + rnd() * 0.12 + (q.team == 1 and 0.12 * A.ease or 0), false end
  end
  S.abuf = 0
end

local function step_dribble(mx, my, ml)
  local run = can_run(h, K.run and ml > 0)
  local sp = len(h.vx, h.vy)
  if run and sp > 2.8 and h.cutT <= 0 and h.vx * mx + h.vy * my < -0.25 * sp then crossover(mx, my, sp) end
  local vmax, ac = (run and RUN or WALK) * h.spd, (ml > 0 and (run and 27 or 19) or 22) * DT
  if run and sp < 1.5 and not h.dash then h.dash = true puff(h.x, h.y) end -- 박차고 나가기
  if not run then
    if h.dash and ml == 0 and sp > 3.8 then puff(h.x, h.y) sfx("skid") end -- 급히 서기
    h.dash = false
  end
  -- 더하는 속도를 방향 그대로 자른다 (x · y 따로 자르면 비스듬히 갈 때 휜다)
  local ax, ay = mx * vmax - h.vx, my * vmax - h.vy
  local al = len(ax, ay)
  if al > ac then ax, ay = ax / al * ac, ay / al * ac end
  h.vx, h.vy = h.vx + ax, h.vy + ay
  sp = len(h.vx, h.vy)
  if sp > 0.3 then h.th = turn(h.th, atan(h.vy, h.vx), (run and 13 or 9) * DT)
  else h.th = turn(h.th, atan(HY - h.y, HX - h.x), 4 * DT) end
  h.lean = h.lean + (clamp((sp - 2.5) * 0.09, 0, 0.28) - h.lean) * min(1, 9 * DT) -- 빨리 달리면 앞으로 숙인다
end

-- 공이 림에 닿는 순간: 뛴 수비수가 가까우면 막힌다
local function slam()
  local big = h.kind == "big"
  if h.team == 0 then S.shots = S.shots + 1 end
  A.loose(P)
  b.fire, b.ast = false, b.from and b.from ~= h and S.t - h.gotT < 3 and b.from
  b.x0, b.y0 = h.x0, h.y0
  local risk = 0
  for i = 1, #DEF do
    local q = DEF[i]
    local l = len(q.x - h.x, q.y - h.y)
    if q.cont > 4 and q.cont < 25 and l < 1.4 then
      risk = 0.12
      if rnd() < (q == me and 0.7 or 0.45 * q.R.blk) * (big and 0.25 or 1) then
        b.mode, b.vx, b.vy, b.vz = "free", (h.x0 - HX) * 1.2 + rnd() - 0.5, (h.y0 - HY) * 1.2 + rnd() * 2 - 1, 2
        say(q.team == 0 and "블록!" or "막혔다!", 0.9, q.team == 0 and 1 or 2) sfx("block")
        if q.team == 0 then S.blk = S.blk + 1 sfx("perfect") end power(q.team, 0.35)
        S.live, b.t, h.hangT = true, 0, 0
        return
      end
    end
  end
  local ok
  if S.mini then ok = N.slam() else ok = big or rnd() < 0.97 - risk end
  if ok then
    S.boom = big and 0.5 or 0.3
    sfx("slam")
    b.mode, b.t, b.T, b.make, b.pts, b.arc, b.air = "fly", 0, 0, true, 2, 0, false
    b.x1, b.y1, b.z1 = HX, HY, HZ + 0.05
    b.word = h.team == 1 and "상대 덩크" or big and "필살 덩크!" or "덩크!"
  else
    b.mode, b.vx, b.vy, b.vz, S.live, b.t = "free", (h.x0 - HX) * 0.6, (h.y0 - HY) * 0.6 + rnd() - 0.5, 4, true, 0
    say(h.team == 0 and "아깝다!" or "빗나갔다!", 0.8, h.team == 0 and 2 or 0, S.mini and 150) sfx("rim")
  end
end

-- 덩크: 발 구르기 → 림까지 날아가며 공을 뒤로 젖혔다 → 내리꽂고 → 매달렸다 떨어진다
local function step_dunk()
  h.st = h.st + DT
  h.lean = h.lean * 0.7
  local big, t = h.kind == "big", h.st - PRE
  if t < 0 then
    h.move = h.move + DT * CF * 2
    B.pose(C.move, h.move, true, h.L)
    B.reach(h.L, min(1, h.st / 0.08))
    put_ball((h.L[46] + h.L[55]) / 2 + 6, (h.L[47] + h.L[56]) / 2, (h.L[48] + h.L[57]) / 2 + 4)
    return
  end
  if not h.up then
    local gx, gy = HX - h.x, HY - h.y
    local l = max(0.1, len(gx, gy))
    h.up, h.x0, h.y0, h.x1, h.y1 = true, h.x, h.y, HX - gx / l * 0.5, HY - gy / l * 0.5
    h.T, h.hangT, h.th0 = (big and 0.5 or 0.36) + l * 0.06, HANGT * (big and 1.6 or 1), atan(gy, gx)
    h.wind, h.vx, h.vy, h.prev, h.bt = max(0, h.wind - 0.25), 0, 0, B.copy(h.L), 0
    puff(h.x, h.y) sfx(big and "whoosh" or "jump")
    if big and not S.mini then S.pow[h.team] = 0 say("필살!", 0.7, h.team == 0 and 1 or 2, 200) end
  end
  local u = min(1, t / h.T)
  B.pose(C.shot, 31, false, h.L)
  B.lean(h.L, 0.12)
  local rot, dir = 2 * pi * u * u * (3 - 2 * u), nil -- 필살은 한 바퀴 돌며
  if S.mini and u < 1 then rot, dir = N.fly(h, t, u) elseif S.mini then rot = 0 end
  local zt = HZ + 0.1 - (h.L[51] + 62) * 0.01 * h.size -- 손이 림 위로 오는 높이
  if t < h.T + h.hangT then
    h.x, h.y, h.z = h.x0 + (h.x1 - h.x0) * u, h.y0 + (h.y1 - h.y0) * u, zt * (1 - (1 - u) ^ 2) + (big and 0.45 or 0.3) * sin(pi * u) -- 림 위로 솟았다가 내리꽂는다
    h.th = h.th0 + (big and rot or 0)
    h.vz = 0
  else
    h.vz = h.vz - 12 * DT
    h.z = h.z + h.vz * DT
  end
  B.fly(h.L, u < 1 and min(1, u * 4) or max(0.35, 1 - (t - h.T) * 2), big)
  if dir then B.swing(h.L, 1, dir)
  elseif u < 1 then B.hand(h.L, 1, (S.mini and not N.good or u < 0.72) and "cock" or "slam") else B.hand(h.L, 1, "hang") end
  if h.bt < 1 then h.bt = min(1, h.bt + DT / 0.12) B.mix(h.prev, h.L, h.bt, h.L) end
  if b.mode == "hand" then
    put_ball(B.palm(h.L))
    if u >= 1 or S.mini and N.fail then slam() end
  end
  if h.z <= 0 then
    h.z = 0
    puff(h.x, h.y) puff(h.x + 0.2, h.y + 0.2)
    h.act, h.kind, h.prev, h.bt, h.idle, h.vz = nil, nil, B.copy(h.L), 0, 0, 0
  end
end

local function step_shot()
  if h.kind == "dunk" or h.kind == "big" then return step_dunk() end
  h.st = h.st + DT
  h.lean = h.lean * 0.7
  local lay = h.kind == "lay"
  local t = h.st - GATHER -- 뛴 뒤 초
  local k = (t < 0 and 0.03 or 0.5) ^ DT -- 모을 때는 서고, 공중에서는 미끄러진다
  if lay then k = len(HX - h.x, HY - h.y) > 1 and 1 or 0.02 ^ DT end -- 레이업은 가던 대로 미끄러져 들어간다
  h.vx, h.vy = h.vx * k, h.vy * k
  h.th = turn(h.th, atan(HY - h.y, HX - h.x), 12 * DT)
  if h.act == "fake" then -- 들어 올렸다가 (16 프레임까지) 드리블로
    h.cf = h.cf + 60 * DT
    if h.cf >= 17 then h.act, h.prev, h.bt, h.idle, h.fakes = nil, B.copy(h.L), 0, 0, h.fakes + 1 if h.team == 0 then A.mem.fake = A.mem.fake + 1 end return end
  elseif b.mode == "hand" then
    if t < 0 then
      if lay then
        if not K.a then h.auto = true end -- 톡 눌러도 레이업은 된다 (떼는 때를 맞추면 더 잘 들어간다)
        h.cf = 4 + 19 * h.st / GATHER
      elseif not K.a then h.act, h.kind = "fake", nil
      else h.cf = 4 + 19 * h.st / GATHER end
    else
      if h.z == 0 then sfx("jump") end
      h.cf = min(C.shot.rel, 23 + t * 42)
      S.gauge = clamp(t / (AIR * 0.85), 0, 1)
    end
  else h.cf = h.cf + (h.z > 0 and max(CF, (50 - h.cf) / max(DT, AIR - t)) or CF) * DT end -- 놓은 뒤: 내려올 때 50 프레임 (착지)
  local u = t / AIR
  local z = (lay and 1.05 or JUMP) * arc(u)
  if z == 0 and h.z > 0 then puff(h.x, h.y) end
  h.z = z
  B.pose(C.shot, h.cf, false, h.L)
  if lay then
    local w = clamp(h.st / 0.2, 0, 1) * clamp((1 - u) * 5, 0, 1)
    B.fly(h.L, w) B.hand(h.L, w * clamp(t / 0.12 + 0.6, 0, 1), "lay")
  end
  if h.bt < 1 then h.bt = min(1, h.bt + DT / 0.12) B.mix(h.prev, h.L, h.bt, h.L) end
  if b.mode == "hand" then
    if lay and t > -0.1 then put_ball(B.palm(h.L)) else put_ball(B.ball(C.shot, h.cf, false)) end
    if h.act == "shot" and t >= 0 and K.bp and S.n > 1 then pass(mate(K.mx, K.my)) return end -- 떠서 내주기
    if h.auto then
      if t >= 0.24 then shoot(0.24 + 0.11) end
    elseif h.act == "shot" and t >= 0 and (not K.a or t > AIR * (lay and 0.6 or 0.85)) then shoot(t) end -- 떼면 나간다, 내려올 때까지 들고 있으면 저절로
  elseif h.cf >= 54 or lay and u >= 1 then h.act, h.kind, h.prev, h.bt, h.idle = nil, nil, B.copy(h.L), 0, 0 end
end

-- 내 버튼 → 코트 방향 (화면 기준으로 누른 것을 카메라 각도만큼 돌린다)
local function read_buttons()
  local ix, iy = 0, 0
  -- SELECT: 2대2 는 톡 = 선수 바꾸기라, 누르고 있은 지 좀 되어야 카메라 (방향키를 누른 채 바꿔도 화면이 안 돌게)
  I.sw = false
  if btnp("select") then I.st = 0
  elseif btn("select") then I.st = I.st and I.st + DT
  elseif I.st then I.sw, I.st = I.st < SHORT, nil end
  I.cam = btn("select") and (S.n < 2 or not I.st or I.st >= SHORT)
  if not I.cam then
    ix = (btn("right") and 1 or 0) - (btn("left") and 1 or 0)
    iy = (btn("up") and 1 or 0) - (btn("down") and 1 or 0)
  end
  local cy, sy = cos(V.yaw), sin(V.yaw)
  local mx, my = ix * cy + iy * sy, ix * sy - iy * cy
  I.ml = len(mx, my)
  if I.ml > 0 then mx, my = mx / I.ml, my / I.ml end
  I.mx, I.my, I.run, I.a, I.ap, I.bp = mx, my, btn("b"), btn("a"), btnp("a"), btnp("b")
  I.tap, I.poke = false, false -- B 를 짧게 눌렀다 뗌 (패스 / 뺏기)
  if I.bp then I.bt = 0
  elseif I.run then I.bt = I.bt and I.bt + DT
  elseif I.bt then I.tap, I.poke, I.bt = I.bt < TAP, I.bt < SHORT, nil end
end

-- 막는 · 잡는 점프: 몸 그림과 진행
local function jump_pose(p)
  if p.cont < 0 then p.hop = max(0, p.hop - 4 * DT) return end
  p.cont = p.cont + DT * CF
  p.hop = HOP * arc((p.cont - 4) / 22)
  local e = min(1, p.cont / 5, (C.contest.n - p.cont) / 5)
  if e > 0 then B.mix(p.L, B.pose(C.contest, p.cont, false, P3), e, p.L) end
  if p.cont >= C.contest.n then p.cont = -1 puff(p.x, p.y) return true end
end

-- 공 없는 선수가 입력 q 대로 걷고 뛴다 (모두 같다). q.ap = 점프해서 잡기
local function walk(p, q)
  p.reach, p.lunge = 0, 0
  if not p.chase then p.chase, p.prev, p.bt = true, B.copy(p.L), 0 end
  if p.stun > 0 then p.stun = p.stun - DT end
  if p.cont >= 4 and p.cont < 26 then
  elseif p.stun > 0 then local k = 0.05 ^ DT p.vx, p.vy = p.vx * k, p.vy * k
  else
    local vmax, ac = can_run(p, q.run and q.ml > 0) and 6.4 or 4.3, 26 * DT
    vmax = vmax * p.spd
    local ax, ay = q.mx * vmax - p.vx, q.my * vmax - p.vy
    local al = len(ax, ay)
    if al > ac then ax, ay = ax / al * ac, ay / al * ac end
    p.vx, p.vy = p.vx + ax, p.vy + ay
    if q.ap and p.cont < 0 and S.after < 0 then p.cont = 0 sfx("jump") end
  end
  if p.z > 0 then -- 뛰어서 패스한 뒤 내려온다
    p.vz = p.vz - 9.8 * DT
    p.z = max(0, p.z + p.vz * DT)
  end
  p.x, p.y = clamp(p.x + p.vx * DT, 0.3, 13.6), clamp(p.y + p.vy * DT, 0.3, 14.7)
  local v = len(p.vx, p.vy)
  p.th = turn(p.th, v > 1.2 and p.cont < 0 and p.toss <= 0 and atan(p.vy, p.vx) or atan(b.y - p.y, b.x - p.x), 11 * DT)
  p.lean = p.lean + (clamp((v - 2.5) * 0.08, 0, 0.22) - p.lean) * min(1, 9 * DT)
  p.rw = p.rw + clamp((v > 1 and 1 or 0) - p.rw, -DT / 0.15, DT / 0.15)
  p.back, p.move = p.back + DT * CF * 0.15, p.move + DT * CF * clamp(v / C.run.speed, 0.6, 1.5)
  if p.rw <= 0 then B.pose(C.back, p.back, true, p.L)
  elseif p.rw >= 1 then B.pose(C.run, p.move, true, p.L) -- 공이 없으니 그냥 달린다 (C.move 는 드리블)
  else B.mix(B.pose(C.back, p.back, true, P1), B.pose(C.run, p.move, true, P2), p.rw, p.L) end
  B.lean(p.L, p.lean)
  if p.call > 0 then B.raise(p.L, p.call) end
  if p.toss > 0 then B.reach(p.L, min(1, p.toss * 2)) p.toss = p.toss - DT / 0.35 end
  if p.bt < 1 then p.bt = min(1, p.bt + DT / 0.18) B.mix(p.prev, p.L, p.bt, p.L) end
  jump_pose(p)
end

-- 아무도 공을 안 들었을 때 (날아가는 중 · 리바운드). 상대 · 우리 편은 팀에서 공에 가장 가까운 한 명만 쫓는다
local function step_loose(p)
  p.call = max(0, p.call - DT / 0.2)
  if p == me and S.glideT <= 0 then walk(p, I) return end
  local first = true
  for i = 1, #P do
    local q = P[i]
    if q ~= p and q.team == p.team and len(q.x - b.x, q.y - b.y) < len(p.x - b.x, p.y - b.y) then first = false end
  end
  A.chase(p.J, p, b, S.live, first)
  walk(p, p.J)
end

-- 공 없는 공격수: 빈 곳으로 벌리거나 골밑으로 뛰어든다. 비었으면 손을 든다
local function step_off(p)
  A.space(p.J, p, h, DEF)
  p.open = A.open(p, h, DEF)
  p.call = clamp(p.call + (p.open and DT or -DT) / 0.2, 0, 1)
  walk(p, p.J)
end

local function step_handler()
  if h.cont < 0 then h.hop = max(0, h.hop - 4 * DT) end -- 뛰어서 공을 잡았으면 내려온다
  if h.hot > 0 then h.hot = h.hot - DT end
  if b.mode == "pass" then h.cutT, h.toss, h.call = 0, max(h.toss, 0.5), 0 walk(h, h.J) return end -- 받는 중: 가던 대로 가며 손을 내민다
  if b.mode ~= "hand" and not h.act then h.cutT = 0 step_loose(h) return end
  if h == me then
    for k, v in pairs(I) do K[k] = v end
    K.pass, K.to = I.tap, nil
  elseif b.mode == "hand" and S.fade <= 0 then
    local p, sep = pressure()
    local to -- 비어 있는 우리 편 (여럿이면 골대에 가까운 쪽)
    for i = 1, #OFF do
      local q = OFF[i]
      if q ~= h and q.open and (not to or len(HX - q.x, HY - q.y) < len(HX - to.x, HY - to.y)) then to = q end
    end
    A.attack(K, h, d, S.clock, p, sep, aim(), GATHER, to, S.pow[1] >= 1)
  else K.ml, K.mx, K.my, K.run, K.a, K.ap, K.pass = 0, 0, 0, false, false, false, false end
  if K.ap and b.mode == "hand" then S.abuf = 0.15 elseif S.abuf > 0 then S.abuf = S.abuf - DT end -- 조금 일찍 눌러도 받아 준다
  if h.cutT > 0 then h.cutT = h.cutT - DT end
  if h.act then step_shot()
  elseif K.pass and S.n > 1 and b.mode == "hand" and S.fade <= 0 then pass(K.to or mate(K.mx, K.my))
  else
    step_dribble(K.mx, K.my, K.ml)
    if S.abuf > 0 and b.mode == "hand" and S.fade <= 0 then start_shot() end
    local sp = len(h.vx, h.vy)
    local to = sp > 0.45 and 1 or 0
    h.w = h.w + clamp(to - h.w, -DT / 0.16, DT / 0.16)
    h.move = h.move + DT * CF * clamp(sp / C.move.speed, 0.6, 2.6)
    h.idle = h.idle + DT * CF
    if to == 1 and h.w < 0.05 then h.move = 0 end -- 출발은 오른손으로 공을 놓는 장면부터
    local w = h.w
    if w <= 0 then B.pose(C.idle, h.idle, true, h.L)
    elseif w >= 1 then B.pose(C.move, h.move, true, h.L)
    else B.mix(B.pose(C.idle, h.idle, true, P1), B.pose(C.move, h.move, true, P2), w, h.L) end
    if b.mode == "hand" then B.push(h.L, h.lean * 107) end -- 손도 공을 따라 앞으로
    B.lean(h.L, h.lean)
    if h.bt < 1 then h.bt = min(1, h.bt + DT / 0.2) B.mix(h.prev, h.L, h.bt, h.L) end
    if b.mode == "hand" then
      local x, y, z = B.ball(C.idle, h.idle, true)
      local u, v, q = B.ball(C.move, h.move, true)
      put_ball(x + (u - x) * w, y + (v - y) * w, z + (q - z) * w)
    end
  end
  if b.mode == "pass" then return end
  h.x, h.y = clamp(h.x + h.vx * DT, 0.3, 13.6), clamp(h.y + h.vy * DT, 0.3, 14.7)
end

local function steal(q) -- 공에 손이 닿을 만하면. 꺾는 순간 · 공이 낮을 때 잘 된다. 빗나가면 굳는다
  local near = len(q.x - b.x, q.y - b.y) < 1.3
  if near and not h.act and b.mode == "hand" and rnd() < 0.14 + (q == me and 0.14 * A.ease or 0) + (h.cutT > 0.5 and 0.35 or 0) + (b.z < 0.5 and 0.12 or 0) then
    local dx, dy = q.x - h.x, q.y - h.y
    b.mode, b.vx, b.vy, b.vz = "free", dx * 2 + rnd() - 0.5, dy * 2 + rnd() - 0.5, 1.5
    sfx("block")
    power(q.team, 0.35)
    if q.team == 1 then say("뺏겼다!", 1.2, 2) return end
    S.stl = S.stl + 1
    say("뺏었다!", 1.2, 1) sfx("perfect")
  elseif len(q.x - h.x, q.y - h.y) < 1.7 and (q ~= me or b.mode == "hand" and not h.act) then q.stun = 0.55 end -- 멀리서 · 쏘거나 패스하는 상대에게 헛손질한 것은 봐준다
end

-- 내 수비: 방향키로 움직이고, B 톡 = 뺏기 (누르고 있으면 달리기), A = 점프해서 막기. 1대1 · 2대2 가 같다 (선수 바꾸기는 SELECT).
-- A 는 늘 바로 뛰고 B 는 절대 뛰지 않는다: 한 단추에 둘을 두고 누른 시간으로 가르니 짧게 눌러도 점프가 됐다 (design.md).
-- 뺏기는 공이나 공 가진 상대 가까이에서만 손을 뻗는다 (멀리서는 짧게 달린 것)
-- 방향키를 놓으면 천천히 골대와 맡은 공격수 사이로 간다
local function guard_by_hand(d, gx, gy)
  local m = d.man
  d.run = can_run(d, I.run and I.ml > 0)
  local mx, my, vmax, ac = I.mx, I.my, d.run and 6.2 or 4.3, 26 * DT
  if I.ml == 0 then
    mx, my = m.x + gx * 1.2 - d.x, m.y + gy * 1.2 - d.y
    local l = len(mx, my)
    vmax = min(1.8 + 1.2 * A.ease, l * 3)
    if l > 0.01 then mx, my = mx / l, my / l end
  end
  local ax, ay = mx * vmax - d.vx, my * vmax - d.vy
  local al = len(ax, ay)
  if al > ac then ax, ay = ax / al * ac, ay / al * ac end
  d.vx, d.vy = d.vx + ax, d.vy + ay
  if S.fade > 0 then return end
  if d.cont >= 0 then return end
  if I.ap then d.reach, d.lunge, d.cont = 0, 0, 0 sfx("jump")
  elseif I.poke and min(len(d.x - h.x, d.y - h.y), len(d.x - b.x, d.y - b.y)) < 2.6 then d.reach, d.lunge = TOUCH + DT * 1.5, LUNGE sfx("swipe") end -- 다음 프레임에 닿는다
end

-- 몸은 겹치지 않는다: 반씩 밀리고, 부딪친 공격수의 속도는 죽는다 (옆으로 비껴가야 한다)
local function collide()
  for i = 1, #P - 1 do
    local a = P[i]
    for j = i + 1, #P do
      local z = P[j]
      local nx, ny = z.x - a.x, z.y - a.y
      local sep = len(nx, ny)
      if sep < 0.9 and not ((a == h or z == h) and h.up and h.z > 0) then
        nx, ny = nx / max(sep, 0.01), ny / max(sep, 0.01)
        local k = (0.9 - sep) * 0.5
        z.x, z.y, a.x, a.y = z.x + nx * k, z.y + ny * k, a.x - nx * k, a.y - ny * k
        local o = a == h and a or z == h and z
        if o and o == z then nx, ny = -nx, -ny end
        local vn = o and o.vx * nx + o.vy * ny or 0
        if vn > 0 then o.vx, o.vy = o.vx - nx * vn * 0.7, o.vy - ny * vn * 0.7 end
      end
    end
  end
end

local function step_defender(d) -- 골대와 맡은 공격수 사이를 지킨다. 공 없는 쪽을 맡으면 안쪽으로 처져 있다가 도와주러 간다
  if b.mode ~= "hand" and b.mode ~= "pass" then d.react, d.wait, d.run = nil, false, false step_loose(d) return end
  local m = d.man
  local on = m == h
  local tox, toy = HX - m.x, HY - m.y
  local tl = len(tox, toy)
  if tl == 0 then tl = 1 end
  local hand = d == me and S.glideT <= 0 -- 내가 움직인다
  local rush = on and len(HX - d.x, HY - d.y) > tl + 0.1 -- 제쳐졌다
  if d.stun > 0 then d.stun = d.stun - DT end
  if d.cont >= 4 and d.cont < 26 then -- 공중: 방향을 못 바꾼다
  elseif d.stun > 0 then local k = 0.05 ^ DT d.vx, d.vy = d.vx * k, d.vy * k -- 휘청
  elseif hand then guard_by_hand(d, tox / tl, toy / tl)
  else
    local gap, see = 1.4, 0
    if on then gap, see = A.gap(d, h) end
    if h.act then gap = 1.05 end
    local tx, ty = m.x + m.vx * see + tox / tl * gap, m.y + m.vy * see + toy / tl * gap
    if on and b.mode == "hand" and not h.act and S.fade <= 0 and d.reach <= 0 and d.cont < 0 and A.grab(d, len(d.x - h.x, d.y - h.y), b.z < 0.6) then d.reach = REACH end
    if not on then tx, ty, rush = A.cover(d, h) end
    if d.lag > 0 then d.lag, tx, ty = d.lag - DT, d.x, d.y end -- 아직 패스를 못 봤다
    d.vx = d.vx + ((tx - d.x) * 14 - d.vx * 5) * DT
    d.vy = d.vy + ((ty - d.y) * 14 - d.vy * 5) * DT
  end
  if d.reach > 0 then
    local was = d.reach
    d.reach = d.reach - DT
    if was > TOUCH and d.reach <= TOUCH then steal(d) end
  end
  local v = len(d.vx, d.vy)
  if not hand then -- 상대 · 우리 편 수비: 평소 5.0, 제쳐지거나 멀면 기운을 써서 쫓는다
    local vmax = can_run(d, rush) and 5.8 or 5.0
    vmax = vmax * d.spd
    if v > vmax then d.vx, d.vy = d.vx * vmax / v, d.vy * vmax / v end
  end
  d.x, d.y = clamp(d.x + d.vx * DT, 0.3, 13.6), clamp(d.y + d.vy * DT, 0.3, 14.7)
  local sep = len(d.x - h.x, d.y - h.y)
  local run = hand and d.run and v > 3.2 and d.cont < 0 and d.stun <= 0 -- 달릴 때는 가는 쪽을, 아니면 공격수를 본다
  if run then d.th = turn(d.th, atan(d.vy, d.vx), 13 * DT)
  elseif d.stun <= 0 or d.lunge > 0 then
    local x, y = h.x, h.y
    if not on and sep > 2 then x, y = (x + m.x) / 2, (y + m.y) / 2 end -- 공과 맡은 사람을 함께 본다
    d.th = turn(d.th, atan(y - d.y, x - d.x), (hand and 12 or 8) * DT)
  end

  -- 앞뒤 · 옆 빠르기대로 뒷걸음 · 옆걸음 클립을 섞는다
  local c, s = cos(d.th), sin(d.th)
  local vf, vl = c * d.vx + s * d.vy, -s * d.vx + c * d.vy
  d.back = d.back + DT * CF * (-vf / C.back.speed + 0.12)
  d.side = d.side + DT * CF * (max(0, vl) / C.side.speed + 0.12)
  d.sideR = d.sideR + DT * CF * (max(0, -vl) / C.side.speed + 0.12)
  local w = len(vf, vl) > 0.05 and abs(vl) / (abs(vl) + abs(vf)) or 0
  B.pose(C.back, d.back, true, P1)
  if w > 0.02 then
    if vl >= 0 then B.pose(C.side, d.side, true, P2) else B.pose(C.sideR, d.sideR, true, P2) end
    B.mix(P1, P2, w, d.L)
  else B.mix(P1, P1, 0, d.L) end
  B.guard_arms(d.L, S.t)
  if hand then
    d.rw = d.rw + clamp((run and 1 or 0) - d.rw, -DT / 0.15, DT / 0.15)
    d.move = d.move + DT * CF * clamp(v / C.run.speed, 0.6, 1.5)
    if d.rw > 0 then B.mix(d.L, B.lean(B.pose(C.run, d.move, true, P2), 0.15), d.rw, d.L) end
  end
  local k = d.reach > 0 and min(1, d.reach / 0.1, (REACH - d.reach) / 0.08) or 0 -- 뻗은 만큼
  if d.lunge > 0 then k, d.lunge = max(k, min(1, (LUNGE - d.lunge + DT) / (2 * DT), d.lunge / 0.14)), d.lunge - DT end
  if k > 0 then B.lunge(d.L, k) B.swipe(d.L, k) end

  if d.stun > 0 then B.lean(d.L, -0.3 * min(1, d.stun * 3) * (1 - k)) end -- 뒤로 기우뚱
  -- 막기: 슛 동작을 보고 잠깐 뒤 바로 뛰거나 (속임수에 걸리는 때), 기다렸다가 진짜로 뛰면 따라 뛴다
  if d.react then
    d.react = d.react - DT
    if d.react <= 0 then
      d.react = nil
      if sep < 2.6 and d.cont < 0 and d.stun <= 0 then
        if rnd() < A.bite(d, h) then d.cont = 0 else d.wait = true end
      end
    end
  end
  if d.wait then
    if h.act ~= "shot" then d.wait = false
    elseif h.st > GATHER + 0.06 and sep < 2.6 then d.cont, d.wait = 0, false end
  end
  if jump_pose(d) and not h.act then d.stun = 0.25 end -- 헛뛰었다: 내려와서 한 박자 늦다
end

-- 맡은 사람 바꾸기: 제쳐진 수비수보다 도우러 온 수비수가 확실히 가까우면 서로 바꾼다
local function switch_men()
  if S.n < 2 or b.mode ~= "hand" then return end
  local far = len(d.x - h.x, d.y - h.y)
  if far < 2 then return end
  for i = 1, #DEF do
    local q = DEF[i]
    if q ~= d and len(q.x - h.x, q.y - h.y) + 0.8 < far then
      local m = q.man
      q.man, h.man, d.man, m.man = h, q, m, d
      d = q
      return
    end
  end
end

-- 수비 · 공이 흐를 때 SELECT 를 톡: 내가 움직일 선수를 공에 가까운 우리 편으로
local function switch_me()
  if S.n < 2 or not I.sw or S.turn == 0 and b.mode ~= "fly" and not S.live then return end
  if S.autoT > 0 then return end
  local who, best
  for i = 1, #P do
    local p = P[i]
    local l = len(p.x - b.x, p.y - b.y)
    if p.team == 0 and p ~= me and not p.act and (not best or l < best) then who, best = p, l end
  end
  if who and not me.act then me, S.keepT, S.glideT = who, KEEP, 0 sfx("tick") end
end

-- 2대2: 내가 공에서 떨어져 있고 우리 편이 확실히 더 가까우면 그 선수로 저절로 바뀐다 (제쳐졌을 때 · 튄 공).
-- 뛰거나 손을 뻗는 중 · 방금 SELECT 로 고른 뒤 · 상대가 쏘는 중에는 안 바꾼다.
-- 바뀐 뒤 GLIDE 동안은 그 선수가 하던 대로 움직인다 (누르고 있던 방향은 앞 선수에게 맞춘 것이라 엉뚱하게 뛴다). 새로 누르면 바로 내 것
local function auto_me()
  S.glideT = (I.ap or I.bp or btnp("left") or btnp("right") or btnp("up") or btnp("down")) and 0 or max(0, S.glideT - DT)
  S.keepT = max(0, S.keepT - DT)
  local loose = b.mode == "free" and S.live and S.after < 0
  if S.n < 2 or S.keepT > 0 or me.cont >= 0 or me.lunge > 0 or me.act or not loose and (S.turn == 0 or b.mode ~= "hand" or h.act or S.fade > 0) then S.lateT = 0 return end
  local x, y = b.x + (loose and b.vx * 0.3 or 0), b.y + (loose and b.vy * 0.3 or 0)
  local mine, who, best = len(me.x - x, me.y - y), nil, nil
  for i = 1, #P do
    local p = P[i]
    local l = len(p.x - x, p.y - y)
    if p.team == 0 and p ~= me and p.stun <= 0 and not p.act and (not best or l < best) then who, best = p, l end
  end
  if not who or mine < (loose and 1.5 or 2.2) or best + 1 > mine then S.lateT = 0 return end
  S.lateT = S.lateT + DT
  if S.lateT > (loose and LATE / 2 or LATE) then me, S.lateT, S.keepT, S.autoT, S.glideT = who, 0, AUTO * 2, AUTO, GLIDE sfx("tick") end
end

-- 흐르는 공 잡기: 손이 닿는 선수 중 가까운 쪽. 그냥 서면 1.95 m, 뛰면 뻗은 손 높이까지
local function hold_ball(p) -- 공격수 p 가 공을 잡았다: 드리블부터
  b.mode, b.ct = "hand", 0.2
  p.prev, p.bt, p.idle, p.w, p.cont, p.chase, p.fakes, p.cuts, p.call, p.toss, p.z = B.copy(p.L), 0, 0, 0, -1, false, 0, 0, 0, 0, 0
  A.start(p.R)
end
local function catch()
  if b.t < 0.15 then return end
  local who, best = nil, 0.75
  for i = 1, #P do
    local p = P[i]
    local reach = p.cont > 4 and p.cont < 25 and hand_z(p) + 0.12 or 1.95 * p.size
    local l = len(b.x - p.x, b.y - p.y)
    if not p.act and p.stun <= 0 and b.z < reach and l < best then who, best = p, l end
  end
  if not who then return end
  S.live = false
  power(who.team, 0.1)
  if who.team == 0 then S.reb = S.reb + 1 sfx("perfect") end
  note(who, who.team == 0 and "리바운드!" or "상대 리바운드")
  if who.team == h.team then -- 공격 리바운드: 그 자리에서 이어서
    for i = 1, #DEF do DEF[i].chase, DEF[i].back = false, 0 end
    take(who)
    hold_ball(who)
    b.from = nil
    S.clock, S.msgT = max(S.clock, AGAIN), 0
    A.hold = rnd() * 0.5
  else b.mode, b.by, S.after = "kept", who, 0.3 end -- 수비 리바운드: 공격이 바뀐다
end

-- 날아가는 패스: 받을 사람의 가슴으로. 길 가까이 있는 수비수는 한 번씩 손을 뻗어 본다
local function step_pass()
  b.t = b.t + DT
  local u = min(1, b.t / b.T)
  local x, y, z = h.x + cos(h.th) * 0.3, h.y + sin(h.th) * 0.3, 1.25 * h.size
  b.x, b.y, b.z = b.x0 + (x - b.x0) * u, b.y0 + (y - b.y0) * u, b.z0 + (z - b.z0) * u + 0.3 * sin(pi * u)
  if u > 0.1 and u < 0.95 then
    for i = 1, #DEF do
      local q = DEF[i]
      if not q.tried and q.stun <= 0 and len(q.x - b.x, q.y - b.y) < (q == me and q.reach > 0 and 0.9 or 0.65) and -- 내가 손을 뻗고 있으면 더 멀리
         b.z < (q.cont > 4 and q.cont < 25 and hand_z(q) + 0.1 or 2.1 * q.size) then
        q.tried = true
        if rnd() < (q == me and 0.75 or q.R.cut) then
          b.mode, b.by, S.after = "kept", q, 0.3
          power(q.team, 0.35)
          if q.team == 0 then S.stl = S.stl + 1 sfx("perfect") end
          say(q.team == 0 and "가로챘다!" or "뺏겼다!", 1.2, q.team == 0 and 1 or 2) sfx("block")
          return
        end
      end
    end
  end
  if u >= 1 then
    hold_ball(h)
    h.hot, h.gotT, b.ct = 1.0, S.t, 0.1
    A.hold = A.hold * 0.3
    sfx("bounce", 0.2)
  end
end

local function step_ball()
  if b.mode == "pass" then step_pass()
  elseif b.mode == "fly" then
    b.t = b.t + DT
    if b.t < b.T then
      local u = b.t / b.T
      b.x, b.y = b.x0 + (b.x1 - b.x0) * u, b.y0 + (b.y1 - b.y0) * u
      b.z = b.z0 + (b.z1 - b.z0) * u + b.arc * sin(pi * u)
    elseif b.make then
      b.mode, b.x, b.y, b.z = "net", b.x1, b.y1, b.z1
      S.swish = 1
      sfx("swish")
      if b.ast then
        power(h.team, 0.12)
        if h.team == 0 then S.ast = S.ast + 1 end
        note(b.ast, "도움!")
      end
      if not b.fire and h.kind ~= "big" then power(h.team, b.pts * 0.1) end
      if S.mini then N.made(h) if b.word then say(b.word, 1.1, 1, 150) end
      elseif h.team == 0 then
        S.mine, S.made, S.popT[0] = S.mine + b.pts, S.made + 1, 0.35
        say(b.word or b.pts .. "점!", 1.4, 1) sfx("score")
      else
        S.his, S.popT[1] = S.his + b.pts, 0.35
        say(b.word == "상대 덩크" and b.word or "상대 " .. b.pts .. "점", 1.4, 2) sfx("lost")
      end
      if not S.mini and max(S.mine, S.his) >= GOAL then say(S.mine > S.his and "승리!" or "패배", 2, S.mine > S.his and 1 or 2) end
    elseif b.air then
      b.mode, b.vx, b.vy, b.vz = "free", (b.x1 - b.x0) / b.T * 0.7, (b.y1 - b.y0) / b.T * 0.7, -3
      S.live, b.t = true, 0
      if S.mini then N.miss(h) else say("에어볼!", 0.9, h.team == 0 and 2 or 0) end
    else
      b.mode = "free"
      -- 튀는 쪽: 맞은 자리에서 바깥으로 (짧으면 던진 쪽, 길면 뒤 — 백보드에 맞고 나온다), 멀리서 던질수록 세게
      local a, v = atan(b.y - HY, b.x - HX) + (rnd() - 0.5) * 1.4, 1.2 + len(b.x0 - HX, b.y0 - HY) * 0.2 + rnd() * 0.9
      b.vx, b.vy, b.vz = cos(a) * v, sin(a) * v, 1.8 + rnd() * 1.6
      S.live, b.t = true, 0
      if S.mini then N.miss(h) else say(h.team == 0 and "아깝다!" or "빗나갔다!", 0.8, h.team == 0 and 2 or 0) sfx("rim") end
    end
  elseif b.mode == "net" then
    b.z = b.z - DT * 2.2
    if b.z < HZ - 0.5 then b.mode, b.vx, b.vy, b.vz = "free", -0.4, 0.2, -1 end
  end
  if b.mode == "free" then
    b.vz = b.vz - 9.8 * DT
    local x = b.x + b.vx * DT
    if b.x < 13.3 and x >= 13.2 and b.y > 6.5 and b.y < 8.5 and b.z > 2.8 and b.z < 4.05 then b.vx, x = -abs(b.vx) * 0.6, 13.2 sfx("rim") end -- 백보드
    if x > 13.7 or x < 0.3 then b.vx = -b.vx * 0.5 x = clamp(x, 0.3, 13.7) end -- 코트 둘레는 울타리
    if b.y > 14.7 or b.y < 0.3 then b.vy = -b.vy * 0.5 b.y = clamp(b.y, 0.3, 14.7) end
    b.x, b.y, b.z = x, b.y + b.vy * DT, b.z + b.vz * DT
    if b.z < 0.12 then
      if b.vz < -1 then sfx("bounce", min(0.5, -b.vz * 0.07)) end
      b.z, b.vx, b.vy, b.vz = 0.12, b.vx * 0.8, b.vy * 0.8, -b.vz * 0.6
    end
    if S.mini then S.live, S.after = false, max(0, S.after)
    elseif S.live then
      b.t = b.t + DT
      catch()
      if b.t > 7 then S.live = false end
    elseif S.after < 0 and b.mode == "free" then S.after = 0 end
  elseif b.mode == "kept" then -- 잡은 수비수가 가슴 앞에 들고 있다
    local p = b.by
    local k = min(1, 12 * DT)
    b.x, b.y, b.z = b.x + (p.x + cos(p.th) * 0.3 - b.x) * k, b.y + (p.y + sin(p.th) * 0.3 - b.y) * k, b.z + (p.L[3] * 0.01 + 0.15 - b.z) * k
  end
end

local function step_clock() -- 공을 들고 있는 동안만 준다 (던지면 멈춤). 마지막 5 초는 초마다 소리
  if b.mode ~= "hand" and b.mode ~= "pass" or S.fade > 0 then return end
  local was = math.ceil(S.clock)
  S.clock = max(0, S.clock - DT / PACE)
  local now = math.ceil(S.clock)
  if S.clock == 0 then
    b.mode, b.vx, b.vy, b.vz = "free", 0, 0, 0
    say("24초 초과!", 1.2, h.team == 0 and 2 or 1) sfx("buzzer")
  elseif now < was and now <= 5 then sfx("tick") end
end

local ZMIN, ZMAX = 30, 80
-- 터치 (한 점): 좌우로 끌면 돌리고, 위로 끌면 확대 · 아래로 끌면 축소.
-- 처음 8 px 움직인 쪽으로 정해지고 뗄 때까지 바뀌지 않는다 (돌리다가 크기가 같이 변하지 않게).
local drag = {}
local function step_touch()
  local x, y = touch()
  if not x then drag.x, drag.axis = nil, nil return end
  if not drag.x then drag.x, drag.y, drag.sx, drag.sy = x, y, x, y return end
  if not drag.axis then
    local ax, ay = abs(x - drag.sx), abs(y - drag.sy)
    if max(ax, ay) >= 8 then drag.axis = ax >= ay and "turn" or "zoom" end
  elseif drag.axis == "turn" then V.yaw = (V.yaw + (x - drag.x) * 0.012) % (2 * pi)
  else S.zoom = clamp(S.zoom * math.exp((drag.y - y) * 0.007), ZMIN, ZMAX) end
  drag.x, drag.y = x, y
end

local function step_camera()
  step_touch()
  if I.cam then -- SELECT 를 누른 채 방향키로도: 돌리기 · 확대
    V.yaw = (V.yaw + ((btn("right") and 1 or 0) - (btn("left") and 1 or 0)) * 1.2 * DT) % (2 * pi)
    S.zoom = clamp(S.zoom * (1 + ((btn("up") and 1 or 0) - (btn("down") and 1 or 0)) * 0.8 * DT), ZMIN, ZMAX)
  end
  local sp, dist = len(h.vx, h.vy), len(HX - h.x, HY - h.y)
  S.run = S.run + (clamp((sp - WALK) / (RUN - WALK), 0, 1) - S.run) * min(1, 5 * DT)
  V.zoom = S.zoom * (1 - 0.08 * S.run) * clamp(6.5 / dist, 0.75, 1) -- 달리거나 골대에서 멀면 조금 물러난다
  local tx, ty
  if b.mode == "hand" or b.mode == "pass" then -- 공격수와 골대 사이를 보되 공격수가 가운데에서 화면 120 점 넘게 밀려나지 않게, 달리는 쪽을 더
    local w = min(0.45, 120 / V.zoom / dist)
    local x, y = h.x + h.vx * 0.15, h.y + h.vy * 0.15
    if h.team == 1 then x, y = x + (me.x - h.x) * 0.35, y + (me.y - h.y) * 0.35 end -- 수비할 때는 나도 화면에 들게
    for i = 1, #OFF do -- 공 없는 공격수 쪽으로 조금
      local p = OFF[i]
      if p ~= h then x, y = x + (p.x - h.x) * 0.28, y + (p.y - h.y) * 0.28 end
    end
    tx, ty = x + (HX - h.x) * w, y + (HY - h.y) * w
  else tx, ty = me.x * 0.35 + HX * 0.4 + b.x * 0.25, me.y * 0.35 + HY * 0.4 + b.y * 0.25 end -- 공이 뜨면 나 · 골대 · 공을 함께
  local k = S.snap and 1 or 1 - 0.004 ^ DT
  if S.n > 1 then -- 모두 화면에 들게
    local c, s, far, near = cos(V.yaw), sin(V.yaw), 1, 0 -- 가운데에서 옆으로 · 카메라 쪽으로 가장 먼 거리
    for i = 1, #P do
      local x, y = P[i].x - tx, P[i].y - ty
      far, near = max(far, abs(c * x + s * y)), max(near, c * y - s * x)
    end
    S.wide = S.wide + (clamp(165 / (far * V.zoom), 0.64, 0.92) - S.wide) * (S.snap and 1 or 1 - 0.05 ^ DT) -- 옆은 크기로
    V.zoom = V.zoom * S.wide
    near = near - max(0, 105 / V.zoom - 1.3) * 2.1 -- 앞쪽 발이 화면 아래로 나가는 만큼은 바라보는 점을 당겨서
    if near > 0 then tx, ty = tx - s * near, ty + c * near end
  end
  V.zoom = V.zoom * (1 + 0.25 * S.cine) -- 필살 덩크는 다가가서
  local q = S.boom > 0 and floor(S.boom * 16 + 0.5) or 0 -- 꽂으면 흔들린다
  V.ox, V.oy = 200 + (frame() % 2 * 2 - 1) * q, 168 + (frame() % 3 - 1) * q
  V.tx, V.ty, S.snap = V.tx + (tx - V.tx) * k, V.ty + (ty - V.ty) * k, false
end

local function beat() return "beat" .. (S.n > 1 and S.n or "") end
local function next_rival(i) -- i 다음으로 아직 못 이긴 상대 (없으면 그냥 다음)
  for k = 1, #A.RIVALS do
    local j = (i - 1 + k) % #A.RIVALS + 1
    if S.beat >> j & 1 == 0 then return j end
  end
  return i % #A.RIVALS + 1
end
local function set_mode(n) -- 1 = 1대1, 2 = 2대2, 3 = 미니 게임. 이긴 상대는 따로 기억한다 (beat 의 비트 = 상대 번호)
  S.tab, S.n, S.mini = n, n == 2 and 2 or 1, n == 3 and (S.last or 1) or nil
  for i = 1, #N.LIST do N.best[i] = save.get("mini" .. i, 0) end
  S.beat = save.get(beat(), 0)
  S.stage, S.help = next_rival(#A.RIVALS), 0
  if save.get("mode", 1) ~= n then save.set("mode", n) end
end

function init()
  set_mode(clamp(save.get("mode", 1), 1, 3))
  new_game()
  collectgarbage("incremental", 120, 400) -- 프레임마다 자세 표가 생겼다 버려진다 — 자주 치워 힙을 낮게 (CUBE 와 같은 값)
  collectgarbage() -- 클립을 푸느라 생긴 쓰레기를 먼저 치운다
end

-- 일시정지 (START): 위 · 아래로 고르고 A, B · START 는 계속
local function step_menu()
  S.menuT, S.menuS = S.menuT + DT, S.menuS + DT
  local k = (btnp("down") and 1 or 0) - (btnp("up") and 1 or 0)
  if k ~= 0 then S.menu, S.menuS = (S.menu - 1 + k) % #M.ITEMS + 1, 0 sfx("tick") end
  if btnp("b") or btnp("start") then S.menu = nil return end
  if not btnp("a") then return end
  local i = S.menu
  S.menu = nil
  sfx("block")
  if i == 2 then new_game() start_game()
  elseif i == 3 then new_game()
  elseif i == 4 then V.yaw, S.zoom = 0.3, ZOOM end
end

function update()
  if S.menu then step_menu() return end
  if S.screen == "play" and btnp("start") then S.menu, S.menuT, S.menuS = 1, 0, 0 sfx("tick") return end
  if S.mini and S.screen == "play" then N.press(h) end
  if S.screen == "play" and h.kind == "big" and h.up and b.mode == "hand" then -- 필살 덩크는 느리게 (두 프레임에 하나, 꽂기 직전은 셋에 하나)
    S.skip = (S.skip + 1) % (h.st - PRE > h.T * 0.75 and 3 or 2)
    S.cine = min(1, S.cine + 0.12)
    if S.skip > 0 then return end
  else S.cine = max(0, S.cine - 0.08) end
  S.t = S.t + DT
  if S.screen ~= "play" then -- 상대 소개 · 결과
    S.screenT = S.screenT + DT
    S.pickT = S.pickT + DT
    if S.screen == "intro" then
      local t, k = S.screenT, (btnp("down") and 1 or 0) - (btnp("up") and 1 or 0)
      local m = (btnp("right") and 1 or 0) - (btnp("left") and 1 or 0)
      if m ~= 0 then set_mode((S.tab - 1 + m) % 3 + 1) new_game() S.screenT = t sfx("tick")
      elseif k ~= 0 and S.mini then S.mini = (S.mini - 1 + k) % #N.LIST + 1 S.last = S.mini new_game() S.screenT = t sfx("tick")
      elseif k ~= 0 then S.stage, S.help = (S.stage - 1 + k) % #A.RIVALS + 1, 0 new_game() S.screenT = t sfx("tick") end
    end
    if S.screenT > 0.5 and btnp("a") then
      if S.screen == "intro" then start_game()
      else
        if S.screen == "won" then S.stage = next_rival(S.stage) end
        local again = S.screen == "mini"
        new_game()
        if again then start_game() end
      end
    elseif S.screen == "mini" and S.screenT > 0.5 and btnp("b") then new_game() end
    return
  end
  if S.fade > 0 then S.fade = S.fade - DT end
  read_buttons()
  if S.mini then N.input(I, h, b) end
  local was = me
  if S.autoT > 0 then S.autoT = S.autoT - DT end
  switch_me()
  auto_me()
  step_handler()
  for i = 1, #OFF do
    local p = OFF[i]
    if p == h then
    else
      B.rough = p ~= me
      if b.mode == "hand" or b.mode == "pass" then step_off(p) else step_loose(p) end
    end
  end
  for i = 1, #DEF do
    B.rough = DEF[i] ~= d and DEF[i] ~= me
    step_defender(DEF[i])
  end
  B.rough = false
  switch_men()
  collide()
  if not S.mini then step_clock() end
  step_ball()
  S.boom = max(0, S.boom - DT)
  S.popT[0], S.popT[1] = max(0, S.popT[0] - DT), max(0, S.popT[1] - DT)
  S.mark = me ~= was and 0.3 or max(0, S.mark - DT)
  if S.mini then
    local r = N.tick(h, b)
    if S.after >= 0 then
      S.after = S.after + DT
      r = r or N.after(S.after, h, b)
      if r == "ball" then S.after, S.gauge = -1, 0 elseif r == "reset" then reset() end
    end
    if r == "over" then
      N.new = N.score > N.best[S.mini]
      if N.new then N.best[S.mini] = N.score save.set("mini" .. S.mini, N.score) end
      S.screen, S.screenT = "mini", 0
      sfx((N.new or N.medal(S.mini, N.score) > 0) and "win" or "lose")
    end
  elseif S.after >= 0 then
    S.after = S.after + DT
    if max(S.mine, S.his) >= GOAL then
      if S.after > 1.8 then
        S.screen, S.screenT = S.mine > S.his and "won" or "lost", 0
        sfx(S.screen == "won" and "win" or "lose")
        S.all = false
        if S.screen == "lost" then S.help = min(4, S.help + 1) -- 이어서 지면 조금씩 봐준다
        else
          S.help = 0
          if S.beat >> S.stage & 1 == 0 then
            S.beat = S.beat | 1 << S.stage
            save.set(beat(), S.beat)
            S.all = S.beat == (2 << #A.RIVALS) - 2
          end
        end
      end
    elseif S.after > 0.75 then S.turn = 1 - S.turn reset() end -- 들어가든 · 수비가 잡든 · 뺏기든 공격이 바뀐다
  end
  step_camera()
  if S.msgT > 0 then S.msgT, S.msgA = S.msgT - DT, S.msgA + DT end
  if S.noteT > 0 then S.noteT = S.noteT - DT end
  local i = S.live and 2 or S.turn -- 조작 안내: 공격 · 수비 · 리바운드를 처음 할 때
  if S.hint[i] > 0 then S.hint[i] = S.hint[i] - DT end
  for i = #PUFF, 1, -1 do
    PUFF[i].t = PUFF[i].t + DT
    if PUFF[i].t > 0.4 then table.remove(PUFF, i) end
  end
  if S.swish > 0 then S.swish = max(0, S.swish - DT * 1.3) end
end

-- ── 화면 ──
local WHITE, INK, BLACK = { font = "galmuri11", c = 0 }, { font = "galmuri11", c = 1 }, { font = "galmuri11", c = 1, outline = 0 }

local HINT = {
  { [0] = "[A] 누르고 떼기: 슛   [B] 달리기   달리며 골밑 [A] 덩크", "[B] 톡: 뺏기 · 누르기: 달리기   [A] 막기", "공을 쫓아가 [A] 점프해서 잡기" },
  { [0] = "[B] 톡: 패스 · 누르기: 달리기   [A] 슛 · 달리며 골밑 덩크", "[B] 톡: 뺏기 · 누르기: 달리기   [A] 막기   [SELECT] 선수", "[A] 점프해서 잡기   [SELECT] 선수 바꾸기" },
}
local function team(t, name, score) -- 한 팀의 판: 이름 · 점수 · 기세. t = 0 왼쪽 (나, 흰 판) · 1 오른쪽 (상대, 검은 판)
  local x0, x1 = t == 0 and -8 or 232, t == 0 and 164 or 404
  D.plate(x0, x1, 4, 24, t == 1)
  local pop = S.popT[t] > 0 and S.popT[t] / 0.35
  if t == 0 then
    D.label(name, 24, 16, D.INK, -1)
    D.num(score, 160, -1, true, pop)
  else
    D.label(name, 376, 16, D.WHITE, 1)
    D.num(score, 240, -1, false, pop)
  end
  if S.turn == t then D.ball(t == 0 and 12 or 388, 16, 7) end -- 공격하는 쪽에 공
  if t == 1 and A.R.fury == 0 then return end
  local v = S.pow[t] -- 기세: 가득 차면 깜빡이는 꼬리표로
  if v < 1 then
    D.cells(t == 0 and 32 or 276, 34, v, t == 1)
    D.label("필살", t == 0 and 6 or 372, 38, BLACK, -1)
  elseif frame() % 10 < 7 then D.tag(t == 0 and "필살 B+A" or "필살 조심!", t == 0 and 40 or 356, 32) end
end
local function hud()
  team(0, "나", S.mine)
  team(1, A.R.name, S.his)
  D.clock(math.ceil(S.clock), S.clock <= 5 and S.clock * 4 % 2 < 1) -- 마지막 5 초는 깜빡인다
  local i = S.live and 2 or S.turn
  if S.powTip > 0 and S.pow[0] >= 1 and h == me then -- 막대가 처음 찼을 때
    S.powTip = S.powTip - DT
    D.tip("필살 막대가 찼다!   [B] 누른 채 [A] : 필살 덩크 · 불꽃 슛")
  elseif S.hint[i] > 0 then D.tip(HINT[S.n][i]) -- 처음 한 번씩 조작 안내
  elseif h == me then
    local dist = len(HX - h.x, HY - h.y)
    D.tag(string.format(dist > LINE3 and "3점 %.1fm" or "%.1fm", dist), dist > LINE3 and 38 or 26, 280, dist <= LINE3)
  end
  if S.msgT > 0 then W.draw(S.msg, 200, S.msgY, S.msgA, S.msgT, S.msgK) end
end

local RES = {} -- 결과 화면에 넘길 것
local function screen() -- 대결 · 결과
  if S.screen == "mini" then M.mini_result(N, S.mini, S.screenT) return end
  if S.mini then M.mini_pick(N, S.mini, S.screenT, S.pickT) return end
  if S.screen == "intro" then M.versus(S.tab, S.stage, S.beat, GOAL, S.screenT, S.pickT) return end
  local won, last = S.screen == "won", S.all
  RES.won, RES.last, RES.mine, RES.his, RES.name = won, last, S.mine, S.his, A.R.name
  RES.line = string.format(S.n > 1 and "슛 %d/%d  도움 %d  리바운드 %d  블록 %d  뺏기 %d" or "슛 %d/%d  %.0s리바운드 %d  블록 %d  뺏기 %d", S.made, S.shots, S.ast, S.reb, S.blk, S.stl)
  RES.hint = not won and "A: 다시 도전 — 상대가 조금 느슨해진다" or last and "A: 처음 상대부터" or "A: 다음 상대 — " .. A.RIVALS[next_rival(S.stage)].name
  M.result(RES, S.screenT)
end

-- 내 발밑의 달리기 기운 (가득 차면 안 보인다, 바닥나면 깜빡인다)
local function wind_bar()
  if me.wind >= 1 or me.tired and S.t * 6 % 2 < 0.8 then return end
  local X, Y = V.proj(me.x, me.y, 0)
  X, Y = floor(clamp(X - 14, 2, 370)), floor(min(Y + 10, 268))
  rect(X - 1, Y - 1, 30, 7, 0, true)
  rect(X, Y, 28, 5, 1)
  rect(X + 1, Y + 1, floor(me.wind * 26 + 0.5), 3, me.tired and gray(8) or 1, true)
end

-- 2대2: 내가 움직이는 선수 머리 위 세모, 화면 밖의 우리 편은 가장자리에 화살표
local TRI = {}
local function marker()
  if S.n < 2 then return end
  for i = 1, #P do
    local p = P[i]
    if p == me then
      local X, Y = V.proj(p.x, p.y, 2.05 * p.size + p.z)
      X, Y = floor(X), floor(Y - S.mark * 80) -- 선수가 바뀌면 위에서 떨어져 눈에 띄게
      TRI[1], TRI[2], TRI[3], TRI[4], TRI[5], TRI[6] = X - 7, Y - 10, X + 8, Y - 10, X, Y - 1
      poly(TRI, 0, true)
      TRI[1], TRI[2], TRI[3], TRI[4], TRI[5], TRI[6] = X - 5, Y - 9, X + 6, Y - 9, X, Y - 2
      poly(TRI, 1, true)
    elseif p.team == 0 then
      local X, Y = V.proj(p.x, p.y, 1)
      if X < 4 or X > 396 then
        local x, o = X < 4 and 3 or 397, X < 4 and 1 or -1
        Y = floor(clamp(Y, 40, 260))
        TRI[1], TRI[2], TRI[3], TRI[4], TRI[5], TRI[6] = x, Y, x + o * 9, Y - 7, x + o * 9, Y + 7
        poly(TRI, 1, true)
      end
    end
  end
end

local function head_note()
  if S.noteT <= 0 then return end
  local X, Y = V.proj(S.noteP.x, S.noteP.y, S.n > 1 and S.noteP == me and 2.8 or 2.5 + S.noteP.z * 0.9)
  D.tag(S.note, X, floor(max(46, Y)))
end

-- 슛 게이지: 선수 옆 세로 막대. 회색 = 들어갈 만한 구간, 검은 칸 = 딱 맞는 구간
local GH = 64
local function gauge()
  if h ~= me or h.act ~= "shot" or b.mode ~= "hand" or h.kind == "dunk" or h.kind == "big" then return end
  local X, Y, _, k = V.proj(h.x, h.y, 1.9)
  local best, tight, loose = aim()
  local x, y = X + 0.5 * k, floor(clamp(Y + 6, 30, 228))
  if V.proj(HX, HY, HZ) > X then x = X - 0.5 * k - 10 end -- 골대 반대쪽 (수비수를 가리지 않게)
  x = floor(clamp(x, 6, 380))
  local at = function(t) return y + GH - floor(clamp(t / (AIR * 0.85), 0, 1) * GH + 0.5) end
  rect(x - 2, y - 2, 14, GH + 4, 0, true)
  rect(x - 1, y - 1, 12, GH + 2, 1)
  local a, z = at(best + loose), at(best - loose)
  rect(x, a, 10, z - a, gray(5), true)
  a, z = at(best + tight), at(best - tight)
  rect(x, a, 10, max(2, z - a), 1, true)
  line(x - 4, (a + z) // 2, x - 2, (a + z) // 2) line(x + 11, (a + z) // 2, x + 13, (a + z) // 2)
  local f = y + GH - floor(S.gauge * GH + 0.5)
  rect(x + 3, f, 4, y + GH - f, 1, true) -- 차오르는 세기
  rect(x - 3, f - 1, 16, 3, 0, true) rect(x - 2, f, 14, 1, 1, true)
end

-- 그리는 차례: 골대의 네 조각 (기둥 · 백보드 · 림 뒤쪽 · 림 앞쪽) 을 먼 것부터, 그 사이사이에 몸들을 한 번에 (몸끼리는 깊이 버퍼)
local HOOP = { { "pole", 0 }, { "board", 0 }, { "rim0", 0 }, { "rim1", 0 } }
local BODY, BD, GROUP = {}, {}, {}
local function add(depth, body) local n = #BODY + 1 BODY[n], BD[n] = body, depth end
local function bodies(far, near) -- 깊이가 far 보다 가깝고 near 보다 먼 몸
  local n = 0
  for i = 1, #BODY do
    if BD[i] <= far and BD[i] > near then n = n + 1 GROUP[n] = BODY[i] end
  end
  if n > 0 then V.bodies(GROUP, n) end
end

-- 집중선: 화면 가장자리에서 (X, Y) 쪽으로 모이는 검은 쐐기. r = 비워 둘 반지름
local FT = {}
local function focus(X, Y, r, n)
  local f = frame()
  for i = 1, n do
    local a = (i + (i * 7 + f * 3) % 5 * 0.17) / n * 2 * pi
    local w, q = (0.03 + (i * 5 + f) % 4 * 0.015) * 480, r * (1 + (i * 11 + f * 7) % 6 * 0.09)
    local x, y = cos(a), sin(a)
    local u, v = X + x * 480, Y + y * 480
    FT[1], FT[2], FT[3], FT[4], FT[5], FT[6] = X + x * q, Y + y * q, u - y * w, v + x * w, u + y * w, v - x * w
    poly(FT, 1, true)
  end
end
-- 공 꼬리 (불꽃 슛 · 필살 덩크): 지난 자리에 점점 작아지는 불덩이
local TAIL, FLAME = {}, { 1, gray(12), gray(8), gray(5) }
local function tail()
  local hot = b.fire and b.mode == "fly" or h.kind == "big" and h.up and b.mode == "hand"
  if hot then
    table.insert(TAIL, 1, b.z) table.insert(TAIL, 1, b.y) table.insert(TAIL, 1, b.x)
    for i = #TAIL, 25, -1 do TAIL[i] = nil end
  else for i = #TAIL, max(1, #TAIL - 5), -1 do TAIL[i] = nil end end
  for i = #TAIL - 2, 1, -3 do
    local X, Y, _, k = V.proj(TAIL[i], TAIL[i + 1], TAIL[i + 2])
    local n = i // 3
    local r = floor((0.24 - n * 0.022) * k + (n * 3 + frame()) % 3)
    if r > 1 then circ(X + (n * 5 + frame()) % 5 - 2, Y - n, r, FLAME[min(4, 1 + n // 2)], true) end
  end
end

function draw()
  if S.screen ~= "play" then screen() return end
  cls()
  V.begin()
  if S.screen == "play" then
    if S.cine > 0 and h.up then
      local X, Y = V.proj(h.x, h.y, h.z + 1.1)
      focus(X, Y, 200 - 90 * S.cine, S.skip == 0 and 9 or 20) -- 움직임도 계산하는 프레임에는 적게 (느린 화면이라 번갈아 온다)
    elseif S.boom > 0.1 then
      local X, Y = V.proj(HX, HY, HZ)
      focus(X, Y, 90 + (0.5 - S.boom) * 260, 16)
    end
  end
  V.court()
  local G = gray(8)
  for i = 1, #P do
    local p = P[i]
    V.shadow(p.x, p.y, 0.38 * max(0.45, 1 - (p.L[3] * 0.01 + p.z + p.hop - 1) * 0.5), G)
  end
  V.shadow(b.x, b.y, 0.13 * max(0.4, 1 - b.z / 4), gray(12))

  for i = 1, #PUFF do
    local p = PUFF[i]
    for j = -1, 1 do V.puff(p.x + j * (0.12 + p.t * 0.5), p.y + (j * j - 0.5) * 0.15, 0.05 + p.t * 0.25, 0.09 * (1 - p.t / 0.5)) end
  end

  if S.mini then N.world() end
  local _, _, rim = V.proj(HX, HY, HZ)
  local _, _, pole = V.proj(14.9, 7.5, 1.75)
  local _, _, board = V.proj(13.35, 7.5, 3.4)
  for i = 1, 4 do
    local t = HOOP[i]
    t[2] = t[1] == "pole" and pole or t[1] == "board" and board or t[1] == "rim0" and rim + 0.12 or rim - 0.12
  end
  table.sort(HOOP, function(a, z) return a[2] > z[2] end)
  for i = #BODY, 1, -1 do BODY[i] = nil end
  for i = 1, #P do
    local p = P[i]
    local _, _, z = V.proj(p.x, p.y, 1)
    add(z, B.body(p))
  end
  do -- 들고 있는 공은 그 선수와 한 묶음으로
    local p = b.mode == "hand" and h or b.mode == "kept" and b.by
    local _, _, z = V.proj(p and p.x or b.x, p and p.y or b.y, p and 1 or b.z)
    add(b.mode == "net" and rim or z, B.ball_body(b.x, b.y, b.z, S.mini and N.money() and gray(8)))
  end
  local far = 1e9
  for i = 1, 4 do
    local t = HOOP[i]
    bodies(far, t[2])
    far = t[2]
    if t[1] == "pole" then V.pole()
    elseif t[1] == "board" then V.board(board > rim)
    elseif t[1] == "rim0" then V.rim(false, S.swish)
    else V.rim(true, S.swish) end
  end
  bodies(far, -1e9)
  tail()
  if S.boom > 0 then -- 충격 고리
    local X, Y, _, k = V.proj(HX, HY, HZ - 0.2)
    local r = floor((0.3 + (0.5 - S.boom) * 3) * k)
    circ(X, Y, r, 1) circ(X, Y, r + 1, 1) circ(X, Y, r + 5, 1)
  end
  marker()
  wind_bar()
  gauge()
  head_note()
  if S.fade > 0 then -- 새 공격: 가로 막이 걷힌다
    local n = floor(S.fade / 0.35 * 12 + 0.5)
    if n > 0 then for y = 24, 299, 12 do rect(0, y, 400, n, 0, true) end end
  end
  if S.menu then -- 일시정지가 덮는다
  elseif S.mini then N.hud(S, h) if S.msgT > 0 then W.draw(S.msg, 200, S.msgY, S.msgA, S.msgT, S.msgK) end else hud() end
  if S.menu then M.pause(S.menu, S.menuT, S.menuS, S.mini and N.LIST[S.mini].name or "나 " .. S.mine .. " : " .. S.his .. " " .. A.R.name) end
end
