-- main.lua — 길동, 새벽닭이 울기 전에: 조선풍 시네마틱 플랫포머 데모 (서장 + 1장 「관아 지하 옥」).
-- 조작 · 이야기 · 레벨은 design.md. 『홍길동전』 (17세기, 저작권 없음) 의 인물만 빌리고 그림 · 레벨 · 대사는 새로 만들었다.
--   ← → 달리기 · B 누른 채 살금살금 (싸울 때 막기) · A 점프 (싸울 때 베기)
--   ↑ 턱에 매달리기 · 오르기 · 문 · ↓ 매달려 내려가기 · 떨어지며 ↑ 턱 잡기
--   SELECT 분신술 (부적 3 장) · START 멈춤

-- 칸 · 층 ----------------------------------------------------------------

local ART = require("art")          -- 프레임 그림 (art/*.lua 가 있으면, 없으면 코드로 그린 모습)

local TW, RH, FEET = 40, 100, 88      -- 칸 폭 · 층 높이 · 층 위에서 바닥 판까지 (길동 키 64)
local CW, CH = 10, 3                  -- 한 방 = 10 칸 × 3 층 = 400 × 300
local HANG = 76                       -- 매달리면 발이 턱보다 이만큼 아래 (키 64 + 뻗은 팔)
local FPS = fps()
local DAWN = 8 * 60 * FPS              -- 새벽까지 8 분 (프레임)

local LEVEL_GAME = {
  -- 위층 방 셋: A (시작) · B (함정) · C (포졸 · 옥문 · 복실이)
  "#.t....t.." .. "...t....t." .. "..t....t.#",
  "#.....====" .. "n=^^==..~~" .. "====.....#",
  "#@=n==####" .. "####..====" .. "=.==g==|D#",
  -- 아래층: (막힘) · E (계단 · 기관 발판 · 주먹밥) · F (구멍 아래)
  "##########" .. "####=T=..=" .. "=n=T==####",
  "##########" .. "####...===" .. "##########",
  "##########" .. "####p+n=T=" .. "##########",
}

-- 연습장 (타이틀에서 SELECT → 동작 시험 → START): 길동의 모든 움직임을 마음껏 해 보는 방 셋.
-- 턱 오르기 · 매달려 내려가기 · 두 층 떨어지기 · 달려서 틈 뛰기 · 떨어지며 턱 잡기 · 살금살금 · 칼싸움
local LEVEL_PRACTICE = {
  "#t...==..t" .. "..t....t.." .. "..t....t.#",
  "#..====..." .. "====..====" .. "==.......#",
  "#@========" .. "==========" .. "=====g===#",
}
local LEVEL = LEVEL_GAME
local NC, NR = #LEVEL[1], #LEVEL

-- 벽 낙서 (칸 → 글)
local SIGNS = {
  [2 * 1000 + 3]  = "갇힌 지 사흘째. 밥은 맛있음. — 복실",
  [1 * 1000 + 10] = "가시 조심! B 를 누르고 살금살금. — 먼저 간 자",
  [5 * 1000 + 16] = "이 발판 밟지 마시오. 옥문 열림. — 관아 관리부",
  [3 * 1000 + 21] = "위로 가는 길. 아마도.",
}

-- 방에 처음 들어오면: 길동의 혼잣말 · 위쪽 안내
local ROOMS = {
  ["0,0"] = { say = "관아 지하 옥… 복실아, 형님 왔다.", hint = "← → 달리기 · 벽 앞 턱에서 ↑ 매달려 오르기" },
  ["1,0"] = { say = "바닥에 구멍이 숭숭… 엄 부사 취향 한번 고약하다.", hint = "A 점프 (달리며 멀리) · B 누른 채 살금살금" },
  ["2,0"] = { say = "포졸이다. 자는 척… 은 아니고 진짜 자네.", hint = "B 살금살금 지나가기 · 싸울 땐 A 베기 B 막기 · SELECT 분신술" },
  ["1,1"] = { say = "더 깊은 옥이라니. 이 관아는 지하가 본관이구먼.", hint = "↓ 낭떠러지 끝에서 매달려 내려가기 · 떨어지며 ↑ 턱 잡기" },
  ["2,1"] = { say = "위에 구멍이 보인다.", hint = "구멍 아래에서 ↑" },
}

local DIE_SAY = {
  spike = { "아야야! 바늘방석이 따로 없네.", "가시… 낙서가 맞았어…", "엄 부사, 함정 하나는 잘 만들었네." },
  fall  = { "다리가… 다리가 저린다…", "하늘이 노랗다…", "활빈당 두령 체면이…" },
  hit   = { "방망이 맛이 맵구나…", "포졸 주제에 손이 맵네…" },
}
-- 연습장 방 안내
local ROOMS_P = {
  ["0,0"] = { say = "연습장. 여기선 몇 번을 굴러도 비밀이다.", hint = "← → · B 살금 · A 점프 · ↑ 턱 매달리기 · ↓ 내려가기" },
  ["1,0"] = { say = "틈이다. 달려서 뛰어 보자.", hint = "달리며 A 멀리뛰기 · 빠지면 ↑ 로 올라오기" },
  ["2,0"] = { say = "포졸이 자고 있다. 연습 상대로 딱이군.", hint = "B 살금살금 · 싸울 땐 A 베기 B 막기 · SELECT 분신술" },
}
local RM = ROOMS                      -- 지금 레벨의 방 안내

local LAND_SAY = { "으윽, 발목!", "아이고 허리야…" }

-- 그리기 옵션 (프레임마다 새 표를 만들지 않게)
local F9, F11, F9W = { font = "galmuri9" }, { font = "galmuri11" }, { font = "galmuri9", wrap = 180 }
local F9I, F11I = { font = "galmuri9", c = 0 }, { font = "galmuri11", c = 0 } -- 검은 판 위 흰 글자
local SPR_R, SPR_L = { scale = 2 }, { flip = true, scale = 2 }
local BIG, DEF = { scale = 2 }, { font = "default" }

-- 상태 ------------------------------------------------------------------

local scene                           -- "title" · "story" · "play" · "end" · "motion" (동작 시험)
local practice = false                -- 연습장 (새벽 시계 없음)
local mv = { i = 1, f = 1, play = true, fps = 8, view = 1, t = 0 } -- 동작 시험: 시트 · 프레임 · 재생 · 빠르기 · 보기
local grid, gate, gate_to, door
local P, G, cp, decoy
local loose, debris, rubble
local bubbles, msg, msg_t, shake
local T, deaths, talismans, seen
local scarf = {}
local frames = 0

-- 칸 함수 ---------------------------------------------------------------

local function cell(c, r)
  if c < 0 or r < 0 or c >= NC or r >= NR then return "#" end
  return grid[r + 1][c + 1]
end
local function setcell(c, r, ch) grid[r + 1][c + 1] = ch end
local function solid(c, r)
  local ch = cell(c, r)
  return ch == "#" or (ch == "|" and gate < 0.8)
end
local function floor_at(c, r)
  local ch = cell(c, r)
  return ch ~= "." and ch ~= "t" and ch ~= "#"
end
local function fy(r) return r * RH + FEET end
local function col(x) return math.floor(x / TW) end
local function row_of(y) return math.floor(y / RH) end
local function room_of(x, y) return math.floor(x / 400), math.floor(math.floor(y / RH) / CH) end
local function pick(t) return t[rnd(#t) + 1] end

-- 소리 ------------------------------------------------------------------

local BGM = "D4:360 E4 G4 A4:480 G4 E4 D4:600 - A4 C5 D5:480 C5 A4 G4 E4:600 - G4 A4 G4 E4 D4:720 - -"

local SFX = {
  jump    = function() snd.tone(330, 110, { wave = "square", to = 660, vol = 0.18, ch = 1 }) end,
  hop     = function() snd.tone(300, 80, { wave = "square", to = 450, vol = 0.15, ch = 1 }) end,
  land    = function() snd.tone(140, 70, { wave = "noise", vol = 0.25, ch = 2 }) end,
  step    = function() snd.tone(90, 25, { wave = "noise", vol = 0.06, ch = 3 }) end,
  grab    = function() snd.tone(880, 40, { wave = "square", vol = 0.15, ch = 1 }) end,
  climb   = function() snd.tone(400, 180, { wave = "tri", to = 760, vol = 0.2, ch = 1 }) end,
  swing   = function() snd.tone(900, 90, { wave = "noise", to = 300, vol = 0.18, ch = 2 }) end,
  clang   = function() snd.tone(1500, 90, { wave = "square", to = 1200, vol = 0.2, ch = 2 }) end,
  bonk    = function() snd.tone(260, 90, { wave = "tri", to = 120, vol = 0.3, ch = 2 }) end,
  hurt    = function() snd.tone(520, 220, { wave = "square", to = 140, vol = 0.25, ch = 2 }) end,
  die     = function() snd.play("E5 C5 A4 F4:320", { wave = "tri", vol = 0.3, ch = 3 }) end,
  creak   = function() snd.tone(180, 300, { wave = "saw", to = 120, vol = 0.12, ch = 3 }) end,
  crumble = function() snd.tone(220, 450, { wave = "noise", to = 60, vol = 0.3, ch = 3 }) end,
  rumble  = function() snd.tone(55, 1200, { wave = "noise", vol = 0.35, ch = 3 }) end,
  food    = function() snd.play("C5 E5 G5 C6:200", { inst = "bell", vol = 0.35, ch = 3 }) end,
  poof    = function() snd.tone(1200, 200, { wave = "noise", to = 200, vol = 0.2, ch = 3 }) end,
  magic   = function() snd.play("G5:60 C6:60 E6:60 G6:160", { inst = "bell", vol = 0.3, ch = 3 }) end,
  door    = function() snd.play("C5 E5 G5 C6:240 G5 C6:480", { inst = "bell", vol = 0.4, ch = 3 }) end,
  rooster = function() snd.play("G5:120 B5:120 D6:500 B5:300", { wave = "saw", vol = 0.3, ch = 3 }) end,
}
local function sfx(n) SFX[n]() end

-- 말풍선 · 알림 ---------------------------------------------------------

-- who: "P" (길동) · "G" (포졸) 또는 {x=, y=} (세계 좌표의 머리 위)
local function bubble(who, s, n)
  for i = #bubbles, 1, -1 do
    if bubbles[i].who == who then table.remove(bubbles, i) end
  end
  bubbles[#bubbles + 1] = { who = who, s = s, t = n or 90 }
end

local function say(s, n)
  msg, msg_t = s, n or 90
end

-- 머리띠 끈 (흔들리는 사슬) -----------------------------------------------

local function scarf_anchor()
  if P.kx then return P.kx, P.ky end      -- 그림의 매듭 (art 에 knot 가 있을 때)
  local cr = P.state == "land" and 8 or 0
  return P.x - P.face * 12, P.y - 50 + cr
end

local function scarf_reset()
  local ax, ay = scarf_anchor()
  for i = 1, 7 do scarf[i] = { x = ax, y = ay } end
end

local SEG = 4.5                       -- 머리띠 끈 마디 길이 (7 점 = 약 27 px)

local function update_scarf()
  local ax, ay = scarf_anchor()
  scarf[1].x, scarf[1].y = ax, ay
  local vx = P.vx or 0
  for i = 2, #scarf do
    local p, q = scarf[i], scarf[i - 1]
    -- 뒤로 · 아래로 처지고, 빨리 움직일수록 뒤로 눕고 더 빨리 펄럭인다
    local sp = math.min(1, math.abs(vx) / 4.8)
    local tx = q.x - P.face * (2.5 + sp * 1.5) - vx * 0.25
    local ty = q.y + 2.2 - sp * 1.6 + math.sin(frames * (0.25 + sp * 0.35) + i * 1.1) * (0.8 + sp * 1.2)
    p.x = p.x + (tx - p.x) * 0.5
    p.y = p.y + (ty - p.y) * 0.5
    -- 끈 길이는 늘지 않는다: 마디 사이를 SEG px 까지로
    local dx, dy = p.x - q.x, p.y - q.y
    local d = math.sqrt(dx * dx + dy * dy)
    if d > SEG then p.x, p.y = q.x + dx * SEG / d, q.y + dy * SEG / d end
  end
end

-- 길동 ------------------------------------------------------------------

local function checkpoint()
  local rx, ry = room_of(P.x, P.y)
  cp = { x = P.x, y = P.y, face = P.face, rx = rx, ry = ry }
end

local function die(kind)
  if P.state == "dead" then return end
  P.state, P.t, P.vx, P.vy = "dead", 0, 0, 0
  P.hp = 0
  deaths = deaths + 1
  bubble("P", pick(DIE_SAY[kind]), 70)
  sfx("die")
  vibrate(300, 0.8)
  shake = 10
end

local function hurt(n, kind)
  if P.inv > 0 or P.state == "dead" then return end
  P.hp = P.hp - n
  P.inv = 40
  sfx("hurt")
  vibrate(120, 0.6)
  if P.hp <= 0 then die(kind or "hit") end
end

local function respawn()
  P.x, P.y, P.face = cp.x, cp.y, cp.face
  P.state, P.vx, P.vy, P.kb, P.t, P.spd = "stand", 0, 0, 0, 0, 0
  P.hp, P.inv, P.atk = 3, 45, 0
  scarf_reset()
end

local function begin_fall(vx)
  P.state, P.vx, P.vy = "air", vx, 0
  P.fall0, P.coyote = P.y, 5
end

local function jump(run)
  if run then P.vx, P.vy = 7.2 * P.face, -6.67 else P.vx, P.vy = 3.5 * P.face, -6 end
  P.state, P.fall0, P.coyote = "air", P.y, 0
  sfx("jump")
end

local function start_hang(R, ex, side)
  P.hang = { R = R, ex = ex, side = side }
  P.spd = 0
  P.face = side
end

-- 지금 칸 바로 위가 비었고 옆 칸 위층에 바닥이 있으면 그 턱으로
local function try_ledge_up(r)
  local c = col(P.x)
  if floor_at(c, r - 1) or solid(c, r - 1) then return false end
  for _, s in ipairs({ P.face, -P.face }) do
    if floor_at(c + s, r - 1) and not solid(c + s, r - 1) then
      start_hang(r - 1, s > 0 and (c + 1) * TW or c * TW, s)
      P.state, P.t, P.sx, P.sy = "jumpup", 0, P.x, P.y
      sfx("jump")
      return true
    end
  end
  return false
end

-- 서 있는 칸의 끝 (옆이 낭떠러지) 에서 매달려 내려가기
local function try_climb_down(r)
  local c = col(P.x)
  for _, s in ipairs({ P.face, -P.face }) do
    local nc = c + s
    if not floor_at(nc, r) and not solid(nc, r) then
      local ex = s > 0 and (c + 1) * TW or c * TW
      if math.abs(ex - P.x) <= 26 then
        start_hang(r, ex, -s)
        P.state, P.t, P.sx, P.sy = "climbdown", 0, P.x, P.y
        return true
      end
    end
  end
  return false
end

-- 떨어지다 턱 잡기
local function grab_edge(x, R)
  local c = col(x)
  if floor_at(c, R) or solid(c, R) then return false end
  for _, s in ipairs({ P.face, -P.face }) do
    if floor_at(c + s, R) and not solid(c + s, R) then
      local ex = s > 0 and (c + 1) * TW or c * TW
      if math.abs(ex - x) <= 26 then
        start_hang(R, ex, s)
        P.state, P.vx, P.vy = "hang", 0, 0
        P.x, P.y = ex - s * 14, fy(R) + HANG
        sfx("grab")
        return true
      end
    end
  end
  return false
end

local function landed(r)
  local rows = math.floor((fy(r) - P.fall0 + 33) / RH)
  P.spd = rows == 0 and math.max(-4.8, math.min(4.8, P.vx)) or 0 -- 같은 높이에 내리면 달리던 기세 그대로
  P.vx, P.vy = 0, 0
  local inx = P.x - col(P.x) * TW
  if cell(col(P.x), r) == "^" and inx > 5 and inx < 35 then die("spike") return end
  if rows >= 3 then die("fall") return end
  sfx("land")
  if rows == 2 then
    shake = 8
    hurt(1, "fall")
    if P.state == "dead" then return end
    bubble("P", pick(LAND_SAY), 50)
    P.state, P.t = "land", 22
  else
    if rows == 1 then shake = 4 end
    P.state, P.t = "land", rows == 1 and 8 or 3
  end
end

local function start_exit()
  P.state, P.t = "exit", 0
  P.door_x = col(P.x) * TW + TW // 2
  sfx("door")
end

local function guard_target()
  if decoy and G and G.row == decoy.row then return decoy.x, true end
  return P.x, false
end

local function engaged()
  local g = G
  if not g or g.state == "beaten" or g.state == "sleep" or g.state == "confused" then return false end
  local tx, isdecoy = guard_target()
  if isdecoy then return false end
  local grx, gry = room_of(g.x, fy(g.row))
  local prx, pry = room_of(P.x, P.y)
  return g.row == row_of(P.y) and math.abs(g.x - P.x) < 240 and grx == prx and gry == pry
end

local function player_hit()
  local g = G
  if not g or g.state == "beaten" then return end
  local dx = g.x - P.x
  if math.abs(dx) > 83 or dx * P.face <= 0 or g.row ~= row_of(P.y) then return end
  if g.state == "block" then
    sfx("clang")
    P.kb = -P.face * 3.2
    if rnd(3) == 0 then bubble("G", "어림없다!", 40) end
    return
  end
  g.hp = g.hp - 1
  g.kb = P.face * 6.4
  sfx("bonk")
  if g.state == "sleep" then g.alert = 30 end
  if g.hp <= 0 then
    g.state, g.t = "beaten", 0
    bubble("G", "아이고… 녹봉도 쥐꼬리만 한데…", 110)
    say("포졸이 주저앉아 운다", 80)
  else
    g.state, g.t = "hurt", 14
    bubble("G", pick({ "아얏!", "이, 이놈이!", "엄 부사 나리께 이르겠다!" }), 45)
  end
end

local function ground_effects(sp)
  local c, r = col(P.x), row_of(P.y)
  local ch = cell(c, r)
  local inx = P.x - c * TW
  if ch == "^" and inx > 6 and inx < 34 and math.abs(sp) > 2.4 then die("spike") return end
  local key = r * 1000 + c
  if ch == "~" and not loose[key] then
    loose[key] = 24
    sfx("creak")
  elseif ch == "p" and gate_to == 0 then
    gate_to = 1
    shake = 30
    sfx("rumble")
    say("쿠구궁… 어딘가에서 옥문이 올라갔다", 120)
    bubble("P", "…낙서에 밟지 말라고 써 있었는데.", 90)
  elseif ch == "+" then
    setcell(c, r, "=")
    P.hp = 3
    sfx("food")
    bubble("P", "주먹밥! 엄 부사네 쌀이라 그런가, 맛있다.", 90)
  end
  if SIGNS[key] and P.sign ~= key then
    P.sign = key
    bubble({ x = c * TW + TW // 2, y = fy(r) - 80 }, SIGNS[key], 120)
  end
  local rx, ry = room_of(P.x, P.y)
  if (rx ~= cp.rx or ry ~= cp.ry) and ch ~= "~" and ch ~= "^" then
    checkpoint()
    local k = rx .. "," .. ry
    if RM[k] and not seen[k] then
      seen[k] = true
      bubble("P", RM[k].say, 110)
    end
  end
end

-- 바닥 위 걸음 (벽 · 포졸 · 낭떠러지)
local function move_ground(sp)
  local r = row_of(P.y)
  if sp ~= 0 then
    local s = sp > 0 and 1 or -1
    local nx = P.x + sp
    local lc = col(nx + s * 11)
    if solid(lc, r) then nx = s > 0 and lc * TW - 11.01 or (lc + 1) * TW + 11.01 end
    local g = G
    if g and g.state ~= "beaten" and g.row == r and (g.x - P.x) * s > 0 and math.abs(nx - g.x) < 40 then
      -- 자는 포졸 옆은 살금살금이면 지나간다, 분신에 홀린 포졸 옆도
      local _, isdecoy = guard_target()
      if not ((g.state == "sleep" and P.careful) or isdecoy or g.state == "confused") then nx = P.x end
    end
    if (P.careful or P.fight) and not floor_at(col(nx), r) then nx = P.x end -- 싸울 때도 낭떠러지로는 안 밀린다
    P.x = math.max(12, math.min(NC * TW - 12, nx))
  end
  if not floor_at(col(P.x), r) then begin_fall(sp * 0.7) end
end

local function update_air()
  local px, py = P.x, P.y
  if P.coyote > 0 then
    P.coyote = P.coyote - 1
    if btnp("a") then jump(true) return end
  end
  P.vy = math.min(12, P.vy + 0.667)
  local nx, ny = P.x + P.vx, P.y + P.vy
  if P.vx ~= 0 then
    local s = P.vx > 0 and 1 or -1
    local lc = col(nx + s * 11)
    if solid(lc, row_of(ny - 40)) or solid(lc, row_of(ny - 5)) then
      nx = s > 0 and lc * TW - 11.01 or (lc + 1) * TW + 11.01
      P.vx = 0
    end
  end
  if P.vy < 0 then
    local rf = row_of(ny)
    if ny - 66 < rf * RH and (floor_at(col(nx), rf - 1) or solid(col(nx), rf - 1)) then
      ny, P.vy = rf * RH + 66, 0
    end
  end
  if P.vy > 0 and (btn("up") or btn("a")) then
    local R = math.floor((ny - HANG - FEET) / RH)
    if fy(R) + HANG > py and fy(R) + HANG <= ny and grab_edge(nx, R) then return end
  end
  if P.vy > 0 then
    local r = math.floor((ny - FEET) / RH)
    if fy(r) > py and fy(r) <= ny and floor_at(col(nx), r) and not solid(col(nx), r) then
      P.x, P.y = nx, fy(r)
      landed(r)
      return
    end
  end
  P.x, P.y = nx, ny
  if P.y > NR * RH + 60 then die("fall") end
end

local function update_player()
  if P.inv > 0 then P.inv = P.inv - 1 end
  local st = P.state
  if st == "dead" then
    P.t = P.t + 1
    if P.t > 75 then respawn() end
    return
  elseif st == "exit" then
    P.t = P.t + 1
    door = math.min(1, P.t / 25)
    P.vx = 0
    if P.t > 25 then P.x = P.x + (P.door_x - P.x) * 0.15 end
    return
  elseif st == "land" then
    P.t = P.t - 1
    P.vx = 0
    if P.t <= 0 then P.state = "stand" end
    return
  elseif st == "jumpup" or st == "climbdown" then
    P.t = P.t + 1
    local n = st == "jumpup" and 9 or 10
    local k = P.t / n
    local h = P.hang
    local hx, hy = h.ex - h.side * 14, fy(h.R) + HANG
    P.x, P.y = P.sx + (hx - P.sx) * k, P.sy + (hy - P.sy) * k
    if P.t >= n then
      P.state = "hang"
      sfx("grab")
    end
    return
  elseif st == "hang" then
    P.vx = 0
    if btnp("up") or btnp("a") then
      P.state, P.t = "climb", 0
      sfx("climb")
    elseif btnp("down") or btnp("b") then
      P.x = P.hang.ex - P.hang.side * 16
      P.state, P.vx, P.vy, P.coyote = "air", 0, 0, 0
      P.fall0 = fy(P.hang.R)
    end
    return
  elseif st == "climb" then
    P.t = P.t + 1
    local k = P.t / 16
    local h = P.hang
    local hx, hy = h.ex - h.side * 14, fy(h.R) + HANG
    local tx, ty = h.ex + h.side * 20, fy(h.R)
    local ky, kx = math.min(1, k * 1.6), math.max(0, (k - 0.4) / 0.6)
    P.x, P.y = hx + (tx - hx) * kx, hy + (ty - hy) * ky
    if P.t >= 16 then P.state, P.x, P.y = "stand", tx, ty end
    return
  elseif st == "air" then
    update_air()
    return
  end

  -- 서 있음
  local r = row_of(P.y)
  local dir = (btn("right") and 1 or 0) - (btn("left") and 1 or 0)
  local sp = 0
  P.fight = engaged()
  if btnp("select") then
    if talismans > 0 and not decoy then
      talismans = talismans - 1
      decoy = { x = P.x, row = r, t = 150, face = P.face, hp = 2 }
      sfx("magic")
      bubble("P", pick({ "둔갑술!", "분신아, 부탁한다.", "종이도 사람 노릇 좀 해라." }), 50)
    elseif talismans == 0 then
      bubble("P", "부적이 다 떨어졌다…", 50)
    end
  end
  if P.fight then
    P.spd = 0
    P.face = G.x > P.x and 1 or -1
    P.careful = false
    if P.atk > 0 then
      P.atk = P.atk - 1
      if P.atk == 6 then player_hit() end
    elseif btnp("a") then
      P.atk = 12
      sfx("swing")
      if G.state == "idle" and rnd(10) < 4 then G.state, G.t = "block", 14 end
    end
    P.blocking = btn("b") and P.atk == 0
    if P.atk == 0 and not P.blocking then sp = dir * 2.4 end
  else
    P.atk, P.blocking = 0, false
    P.careful = btn("b")
    if dir ~= 0 then
      if dir ~= P.face then P.spd = 0 end            -- 돌아서면 처음부터 (뒤로 미끄러지지 않게)
      P.face = dir
    end
    -- 서서히 빨라지고 서서히 선다 (출발 약 6 프레임, 멈춤 약 4 프레임)
    local want = dir * (P.careful and 1.6 or 4.8)
    P.spd = P.spd + (want - P.spd) * (want == 0 and 0.5 or 0.3)
    if math.abs(P.spd) < 0.2 then P.spd = 0 end
    sp = P.spd
    if btnp("a") then
      jump(dir ~= 0 and not P.careful)
      return
    end
    if btnp("up") then
      if cell(col(P.x), r) == "D" then start_exit() return end
      if try_ledge_up(r) then return end
      P.state, P.vx, P.vy, P.fall0, P.coyote = "air", 0, -4.67, P.y, 0
      sfx("hop")
      return
    end
    if btnp("down") and try_climb_down(r) then return end
  end
  sp = sp + P.kb
  P.kb = math.abs(P.kb) < 0.2 and 0 or P.kb * 0.7
  P.vx = sp
  if sp ~= 0 then
    local before = P.run
    P.run = P.run + math.abs(sp)
    if math.abs(sp) >= 4.8 and before // 48 ~= P.run // 48 then sfx("step") end
  end
  move_ground(sp)
  if P.state == "stand" then ground_effects(sp) end
end

-- 포졸 ------------------------------------------------------------------

local function guard_move(g, d)
  if d == 0 then return end
  local s = d > 0 and 1 or -1
  local nx = g.x + d
  if solid(col(nx + s * 16), g.row) or not floor_at(col(nx + s * 13), g.row) then return end
  local tx, isdecoy = guard_target()
  if not isdecoy and row_of(P.y) == g.row and (P.x - g.x) * s > 0 and math.abs(nx - P.x) < 40
      and not (g.state == "sleep") then
    return
  end
  g.x = nx
end

local function guard_strike(g)
  local tx, isdecoy = guard_target()
  if math.abs(tx - g.x) > 80 then return end
  if isdecoy then
    decoy.hp = decoy.hp - 1
    sfx("bonk")
    if decoy.hp > 0 then
      bubble("G", pick({ "이놈! 대답 안 하냐?!", "왜 웃고만 있어?!" }), 60)
      decoy.t = math.max(decoy.t, 60)
      return
    end
    decoy = nil
    sfx("poof")
    bubble("G", "…어? 종이잖아?!", 80)
    g.state, g.t = "confused", 75
    return
  end
  if P.state == "dead" then return end
  if P.blocking and P.face == -g.face then
    sfx("clang")
    g.kb = -g.face * 4.8
    return
  end
  hurt(1, "hit")
  P.kb = g.face * 8
end

local function update_guard()
  local g = G
  if not g then return end
  g.t = g.t - 1
  if g.alert > 0 then g.alert = g.alert - 1 end
  if g.kb ~= 0 then
    guard_move(g, g.kb)
    g.kb = math.abs(g.kb) < 0.2 and 0 or g.kb * 0.7
  end
  if g.state == "beaten" then return end
  local tx, isdecoy = guard_target()
  local dx = tx - g.x
  local same = row_of(P.y) == g.row
  if g.state == "sleep" then
    -- 달려서 가까이 오면 깬다 (살금살금이면 안 깸)
    if same and math.abs(P.x - g.x) < 176 and math.abs(P.vx or 0) > 1.9 and P.state == "stand" then
      g.state, g.t, g.alert = "idle", 20, 40
      g.face = P.x > g.x and 1 or -1
      bubble("G", "어? 거, 거기 누구냐!", 80)
    elseif frames % 70 == 0 then
      bubble("G", pick({ "쿨… 쿨…", "음냐… 누룽지…", "드르렁…" }), 50)
    end
    return
  end
  if g.state == "hurt" or g.state == "confused" then
    if g.t <= 0 then g.state, g.t = "idle", 12 end
    return
  end
  -- 위에서 떨어져 겹쳐 서면 조금씩 벌린다
  if same and P.state == "stand" and math.abs(P.x - g.x) < 38 then
    local s = P.x >= g.x and 1 or -1
    if floor_at(col(P.x + s * 3), g.row) and not solid(col(P.x + s * 14), g.row) then P.x = P.x + s * 3 end
  end
  local near = isdecoy or engaged()
  if not near then
    if g.state ~= "idle" then g.state = "idle" end
    return
  end
  g.face = dx > 0 and 1 or -1
  if g.state == "windup" then
    if g.t <= 0 then
      g.state, g.t = "strike", 8
      guard_strike(g)
    end
  elseif g.state == "strike" then
    if g.t <= 0 then g.state, g.t = "rest", 14 + rnd(16) end
  elseif g.state == "block" or g.state == "rest" then
    if g.t <= 0 then g.state, g.t = "idle", 0 end
  else
    if math.abs(dx) > 64 then
      guard_move(g, g.face * 1.9)
      g.walk = g.walk + 1
    elseif g.t <= 0 then
      if rnd(10) < 7 then g.state, g.t = "windup", 16 else g.t = 10 end
    end
  end
end

-- 무너지는 바닥 · 부스러기 ------------------------------------------------

local function update_loose()
  for k, t in pairs(loose) do
    if t > 1 then
      loose[k] = t - 1
    else
      loose[k] = nil
      local c, r = k % 1000, k // 1000
      setcell(c, r, ".")
      debris[#debris + 1] = { x = c * TW, y = fy(r), vy = 0, c = c }
      sfx("crumble")
    end
  end
  for i = #debris, 1, -1 do
    local d = debris[i]
    local py = d.y
    d.vy = math.min(12, d.vy + 0.667)
    d.y = d.y + d.vy
    local r = math.floor((d.y - FEET) / RH)
    if P.x > d.x - 6 and P.x < d.x + TW + 6 and d.y > P.y - 64 and d.y < P.y and d.vy > 3
        and P.state ~= "dead" and P.state ~= "air" then
      hurt(1, "fall")
    end
    if fy(r) > py and fy(r) <= d.y and floor_at(d.c, r) then
      rubble[r * 1000 + d.c] = true
      table.remove(debris, i)
      sfx("land")
      shake = 4
    elseif d.y > NR * RH + 60 then
      table.remove(debris, i)
    end
  end
end

-- 시작 · 이야기 ---------------------------------------------------------

local function reset_game(level)
  practice = level == LEVEL_PRACTICE
  LEVEL = level or LEVEL_GAME
  NC, NR = #LEVEL[1], #LEVEL
  RM = practice and ROOMS_P or ROOMS
  grid = {}
  G = nil
  local start
  for r = 1, NR do
    grid[r] = {}
    for c = 1, NC do
      local ch = LEVEL[r]:sub(c, c)
      if ch == "@" then
        start = { c - 1, r - 1 }
        ch = "="
      elseif ch == "g" then
        G = { x = (c - 1) * TW + TW // 2, row = r - 1, face = -1, hp = 3, state = "sleep", t = 0,
              kb = 0, alert = 0, walk = 0 }
        ch = "="
      end
      grid[r][c] = ch
    end
  end
  gate, gate_to, door = 0, 0, 0
  P = { x = start[1] * TW + TW // 2, y = fy(start[2]), face = 1, state = "stand", vx = 0, vy = 0,
        hp = 3, inv = 0, kb = 0, atk = 0, t = 0, run = 0, fall0 = 0, coyote = 0, spd = 0 }
  loose, debris, rubble, bubbles = {}, {}, {}, {}
  msg, msg_t, shake = nil, 0, 0
  T, deaths, talismans, seen = 0, 0, 3, {}
  decoy = nil
  cp = { rx = -1, ry = -1 }
  checkpoint()
  scarf_reset()
end

local function bgm_on()
  snd.play(BGM, { inst = "flute", loop = true, vol = 0.14, ch = 4, len = 240 })
end

local function start_story()
  if DEBUG_SKIP then                    -- 시험용: 서장을 건너뛰고 바로 (입력 프레임이 대화 길이에 흔들리지 않게)
    scene, seen["0,0"] = "play", true
    return
  end
  scene = "story"
  ui.run(function()
    ui.dialog(nil, { "조선, 어느 고을.", "대감댁 별채에 길동이라는 아이가 살았다." })
    ui.dialog("어린 길동", { "아버지… 아니, 대감마님.", "소자, 물러가옵니다." })
    ui.dialog(nil, { "아버지를 아버지라 부르지 못하던 아이는 그날 밤 집을 떠났고,",
                     "몇 해 뒤 가난한 이들의 편, 활빈당의 두령이 되었다." })
    ui.dialog("활빈당원", { "두령님! 엄 부사가 고을 곡식을 몽땅 곳간 누각에 쌓아 두고…",
                            "막내 복실이까지 관아 지하 옥에 가뒀습니다!" })
    ui.dialog("길동", "복실이를? …그 녀석, 또 관아 부엌에서 누룽지 훔치다 걸렸구나.")
    ui.dialog("활빈당원", "새벽닭이 울면 곡식을 한양으로 실어 간답니다!")
    ui.dialog("길동", "그럼 닭보다 먼저 움직이면 되지.")
    ui.dialog(nil, "— 1장 · 관아 지하 옥 —")
    scene = "play"
    seen["0,0"] = true
    bubble("P", ROOMS["0,0"].say, 110)
    bgm_on()
  end)
end

local function finish()
  snd.stop(4)
  scene = "story"
  ui.run(function()
    ui.dialog("복실이", { "형님! 왔어요?", "여기 밥 진짜 맛있어요. 고깃국도 나와요." })
    ui.dialog("길동", "…너 구하러 지하 옥을 세 층이나 기어 왔다.")
    ui.dialog("복실이", "그럼 형님도 한 그릇 드실래요?")
    ui.dialog("길동", { "됐다. 가자.", "닭 울기 전에 곳간을 열어야 한다." })
    scene = "end"
    sfx("door")
  end)
end

-- 생명주기 --------------------------------------------------------------

function init()
  collectgarbage("incremental", 110, 400) -- 살아 있는 양의 1.1 배가 되면 바로 치운다 (최고를 낮게 — 기기 PSRAM 을 아낌)
  ART.load()
  sprite("gd", [[
    .......##.......
    ......####......
    .......##.......
    ....########....
    ..############..
    .##############.
    #::::::::::::::#
    #oooooooooooooo#
    #ooooooo##oo##o#
    #ooooooo##oo##o#
    #oooooo:ooooo:o#
    .#ooooooooo##o#.
    ..##oooooooo##..
    ....########....
  ]])
  sprite("gd_blink", [[
    .......##.......
    ......####......
    .......##.......
    ....########....
    ..############..
    .##############.
    #::::::::::::::#
    #oooooooooooooo#
    #oooooooooooooo#
    #ooooooo##oo##o#
    #oooooo:ooooo:o#
    .#ooooooooo##o#.
    ..##oooooooo##..
    ....########....
  ]])
  sprite("heart", { ".oo.oo.", "ooooooo", "ooooooo", ".ooooo.", "..ooo..", "...o..." })   -- 검은 판 위라 흰색
  sprite("heart0", { ".oo.oo.", "o..o..o", "o.....o", ".o...o.", "..o.o..", "...o..." })
  sprite("tal", { "#####", "#ooo#", "#o#o#", "#ooo#", "#o#o#", "#ooo#", "#####" })
  scene = "title"
  reset_game()
end

local function update_play()
  T = T + 1
  frames = frames + 1
  if msg_t > 0 then msg_t = msg_t - 1 end
  if shake > 0 then shake = shake - 1 end
  if gate < gate_to then gate = math.min(gate_to, gate + 0.015) end
  for i = #bubbles, 1, -1 do
    local b = bubbles[i]
    b.t = b.t - 1
    if b.t <= 0 then table.remove(bubbles, i) end
  end
  if decoy then
    decoy.t = decoy.t - 1
    if decoy.t <= 0 then
      decoy = nil
      sfx("poof")
    end
  end
  if not practice and T == DAWN - 60 * FPS then bubble("P", "저 멀리서 닭이 목을 가다듬는다…", 90) end
  if not practice and T >= DAWN then -- 연습장은 새벽이 오지 않는다
    snd.stop(4)
    sfx("rooster")
    scene = "story"
    ui.run(function()
      ui.dialog(nil, { "꼬끼오—!", "날이 밝았다. 곡식 수레가 한양으로 떠났다…" })
      ui.dialog("길동", "…내일 밤에 다시 오자. 이번엔 닭부터 재워 두고.")
      reset_game()
      scene = "title"
    end)
    return
  end
  update_loose()
  update_guard()
  update_player()
  update_scarf()
  if P.state == "exit" and P.t > 70 then finish() end
  if DEBUG and (T % 15 == 0 or (DEBUG_ALL and FR >= DEBUG_ALL[1] and FR <= DEBUG_ALL[2])) then
    log("F%d T%d %s x%.0f y%.0f c%d r%d hp%d g=%s%d x%.0f", FR or 0, T, P.state, P.x, P.y, col(P.x), row_of(P.y), P.hp, G and G.state or "-", G and G.hp or 0, G and G.x or 0)
  end
end

-- 동작 시험 ----------------------------------------------------------------
-- ↑ ↓ 동작 (시트) · ← → 한 장씩 (멈춤) · A 재생 / 멈춤 · B 빠르기 · SELECT 보기 (오른쪽 · 왼쪽 · 2 배) · START 연습장
local MV_FPS = { 2, 4, 6, 8, 10, 12, 15 }

local function mv_n()
  local t = ART.info(ART.SHEETS[mv.i])
  return t and t.n or 1
end

local function update_motion()
  local ns = #ART.SHEETS
  if btnp("up") then mv.i, mv.f, mv.t = (mv.i - 2) % ns + 1, 1, 0 end
  if btnp("down") then mv.i, mv.f, mv.t = mv.i % ns + 1, 1, 0 end
  local n = mv_n()
  if btnp("left") then mv.play, mv.f = false, (mv.f - 2) % n + 1 end
  if btnp("right") then mv.play, mv.f = false, mv.f % n + 1 end
  if btnp("a") then mv.play, mv.t = not mv.play, 0 end
  if btnp("b") then
    local k = 1
    for j, v in ipairs(MV_FPS) do if v == mv.fps then k = j end end
    mv.fps = MV_FPS[k % #MV_FPS + 1]
  end
  if btnp("select") then mv.view = mv.view % 3 + 1 end
  if btnp("start") then
    ui.run(function()
      local i = ui.menu({ "연습장", "계속 보기", "타이틀로" })
      if i == 1 then
        reset_game(LEVEL_PRACTICE)
        scene = "play"
      elseif i == 3 then
        scene = "title"
      end
    end)
    return
  end
  if mv.play then
    mv.t = mv.t + 1
    if mv.t * mv.fps >= FPS then
      mv.t = 0
      mv.f = mv.f % n + 1
    end
  end
end

function update()
  frames = frames + (scene == "play" and 0 or 1)
  if scene == "title" then
    P.x, P.y, P.face, P.state, P.vx = 200, 222, 1, "stand", 0
    update_scarf()
    if btnp("select") then
      scene, mv.t = "motion", 0
    elseif btnp("a") or btnp("start") or touchp() then
      reset_game()
      start_story()
    end
  elseif scene == "motion" then
    update_motion()
  elseif scene == "play" then
    if btnp("start") then
      ui.run(function()
        if practice then
          local i = ui.menu({ "계속", "처음 자리로", "그림 보기", "타이틀로" })
          if i == 2 then reset_game(LEVEL_PRACTICE) end
          if i == 3 then scene = "motion" end
          if i == 4 then
            reset_game()
            scene = "title"
          end
          return
        end
        local i = ui.menu({ "계속", "처음부터" })
        if i == 2 then
          snd.stop()
          reset_game()
          scene = "title"
        end
      end)
      return
    end
    update_play()
  elseif scene == "end" then
    if btnp("a") or btnp("start") then
      reset_game()
      scene = "title"
    end
  end
end

-- 그리기 ---------------------------------------------------------------

local function thick(x0, y0, x1, y1, c)
  line(x0, y0, x1, y1, c)
  line(x0 + 1, y0, x1 + 1, y1, c)
end

local function blade(x0, y0, x1, y1)
  line(x0, y0 - 1, x1, y1 - 1, 1)
  line(x0, y0 + 1, x1, y1 + 1, 1)
  line(x0, y0, x1, y1, 0)
  circ(x1, y1, 1, 1, true)
end

local ox_, oy_ = 0, 0                 -- 지금 그리는 방의 화면 원점 (gd_art 용)

local function draw_scarf(ox, oy)
  for i = 1, #scarf - 1 do
    local a, b = scarf[i], scarf[i + 1]
    local x0, y0, x1, y1 = a.x - ox, a.y - oy, b.x - ox, b.y - oy
    line(x0, y0, x1, y1, 1)
    line(x0, y0 + 1, x1, y1 + 1, 1)
  end
end

-- 그림 캐릭터의 머리띠 끈: 매듭에서 두 가닥 (둘째는 조금 아래로 벌어짐).
-- 흰 테두리를 먼저 다 그리고 검정을 그 위에 (회색 배경에서도 보이게, 끝으로 갈수록 가늘게).
local function draw_ribbon(ox, oy)
  for pass = 0, 1 do
    for tail = 0, 1 do
      local spread = tail * 1.3
      for i = 1, #scarf - 1 do
        local a, b = scarf[i], scarf[i + 1]
        local x0, y0 = math.floor(a.x - ox), math.floor(a.y - oy + (i - 1) * spread)
        local x1, y1 = math.floor(b.x - ox), math.floor(b.y - oy + i * spread)
        local w = i < 3 and 2 or 1
        if pass == 0 then
          for d = -1, w + 1, w + 2 do
            line(x0 + d, y0, x1 + d, y1, 0)
            line(x0, y0 + d, x1, y1 + d, 0)
          end
        else
          for dx = 0, w do
            for dy = 0, w do line(x0 + dx, y0 + dy, x1 + dx, y1 + dy, 1) end
          end
        end
      end
    end
  end
end

-- 길동 그리기 (x, y = 발 · 화면 좌표)
local function draw_gd(x, y, f, pose, ph, hx, hy, blink)
  x, y = math.floor(x), math.floor(y)
  if pose == "dead" then
    rect(x - 16, y - 9, 20, 9, 1)
    rect(x - 15, y - 8, 18, 7, 0, true)
    spr("gd_blink", x + (f > 0 and 2 or -34), y - 28, (f < 0 and SPR_L or SPR_R))
    for i = 0, 2 do
      local a = frames * 0.15 + i * 2.1
      circ(x + (f > 0 and 18 or -18) + math.floor(math.cos(a) * 12), y - 34 + math.floor(math.sin(a) * 4), 1, 1, true)
    end
    return
  end
  local cr = pose == "land" and 6 or 0
  local hip = y - 10 + cr
  -- 다리
  if pose == "run" or pose == "walk" then
    local a = math.floor(math.sin(ph * (pose == "run" and 0.22 or 0.3)) * 5)
    thick(x - 3, hip, x - 3 + a, y - 1, 1)
    thick(x + 1, hip, x + 1 - a, y - 1, 1)
  elseif pose == "air" then
    thick(x - 3, hip, x - 3 - f * 5, hip + 6, 1)
    thick(x + 1, hip, x + 1 + f * 5, hip + 5, 1)
  elseif pose == "fall" then
    thick(x - 3, hip, x - 8, y - 2, 1)
    thick(x + 2, hip, x + 7, y - 2, 1)
  elseif pose == "hang" then
    local sw = math.floor(math.sin(frames * 0.1) * 2)
    thick(x - 3, hip, x - 3 + sw, y, 1)
    thick(x + 1, hip, x + 1 + sw, y, 1)
  else
    rect(x - 5, hip, 4, y - hip, 1, true)
    rect(x + 1, hip, 4, y - hip, 1, true)
  end
  -- 저고리 (흰 바탕, 깃 · 고름)
  local ty = y - 24 + cr
  rect(x - 7, ty, 15, 15, 1)
  rect(x - 6, ty + 1, 13, 13, 0, true)
  line(x - f * 5, ty + 1, x + f * 2, ty + 8, 1)
  line(x - 6, ty + 10, x + 6, ty + 10, 1)
  pset(x + f * 3, ty + 11, 1)
  pset(x + f * 4, ty + 12, 1)
  -- 매달리면 팔이 머리 뒤로 올라간다 (머리보다 먼저)
  if pose == "hang" then
    thick(x - 6, ty + 2, hx - 4, hy + 1, 1)
    thick(x + 5, ty + 2, hx + 3, hy + 1, 1)
    rect(hx - 6, hy - 1, 4, 3, 1, true)
    rect(hx + 2, hy - 1, 4, 3, 1, true)
  end
  -- 머리
  spr(blink and "gd_blink" or "gd", x - 16, y - 52 + cr, (f < 0 and SPR_L or SPR_R))
  -- 팔 · 목검
  local sx, sy = x + f * 5, ty + 3
  if pose == "hang" then
    -- 위에서 그렸다
  elseif pose == "run" or pose == "walk" then
    local a = math.floor(math.sin(ph * 0.22) * 5)
    thick(sx, sy, sx + f * 2 - a, sy + 8, 1)
  elseif pose == "air" then
    thick(sx, sy, sx + f * 7, sy - 8, 1)
  elseif pose == "fall" then
    thick(x - 6, sy, x - 12, sy - 10, 1)
    thick(x + 5, sy, x + 11, sy - 10, 1)
  elseif pose == "fight" or pose == "windup" or pose == "strike" or pose == "block" then
    local hx2, hy2, bx, by
    if pose == "strike" then
      hx2, hy2, bx, by = x + f * 14, sy + 2, x + f * 38, sy
    elseif pose == "windup" then
      hx2, hy2, bx, by = x - f * 1, sy - 7, x - f * 10, sy - 26
    elseif pose == "block" then
      hx2, hy2, bx, by = x + f * 12, sy + 2, x + f * 14, sy - 24
    else
      hx2, hy2, bx, by = x + f * 10, sy + 3, x + f * 27, sy - 12
    end
    thick(sx, sy, hx2, hy2, 1)
    blade(hx2, hy2, bx, by)
    line(hx2 - 2, hy2 + (f > 0 and 2 or -2), hx2 + 2, hy2 - (f > 0 and 2 or -2), 1)
  else
    thick(sx, sy, sx + f, sy + 9, 1)
  end
end

local function player_pose()
  local st = P.state
  if st == "dead" then return "dead" end
  if st == "hang" or st == "jumpup" or st == "climbdown" then return "hang" end
  if st == "climb" then return P.t < 9 and "hang" or "land" end
  if st == "air" then return P.vy < 0 and "air" or "fall" end
  if st == "land" then return "land" end
  if P.fight then
    if P.atk > 6 then return "windup" end
    if P.atk > 0 then return "strike" end
    if P.blocking then return "block" end
    return "fight"
  end
  local v = math.abs(P.vx or 0)
  if v > 0 then return P.careful and "walk" or "run" end -- 살금살금은 B 를 누를 때만 (출발 가속 중에 웅크린 그림이 비치지 않게)
  return "stand"
end

-- 그림 프레임으로 길동 그리기 (그 동작의 그림이 없으면 false)
-- 칼 (그림이 없을 때 선으로): 손 · 칼끝, (x, y - 30) 기준, 앞쪽이 +
local SWORD = { fight = { 14, 4, 38, -17 }, windup = { -1, -10, -14, -36 }, strike = { 20, 3, 53, 0 }, block = { 17, 3, 20, -34 } }

local function gd_art(pose, x, y, f)
  if not ART.has("gd_idle") then return false end
  local function d(name, i, top)
    if top then
      if ART.draw(name, i, x, top, f, true) then return true end
    elseif ART.draw(name, i, x, y, f) then
      return true
    end
    ART.draw("gd_idle", 1, x, y, f)                -- 그 동작 그림이 아직 없으면 서기
    local sw = SWORD[pose]
    if sw then blade(x + f * sw[1], y - 30 + sw[2], x + f * sw[3], y - 30 + sw[4]) end
    return true
  end
  local st = P.state
  if pose == "dead" then return d("gd_fall", 1) end
  if st == "climb" then
    local h = P.hang
    local k = math.min(5, 2 + P.t // 4)             -- 당김 2 · 무릎 3 · 넘어감 4 · 일어섬 5
    if k == 2 and ART.draw("gd_hang", 2, h.ex - ox_ - h.side * 14, fy(h.R) - oy_ - 2, f, true) then return true end
    return d("gd_hang", k)
  end
  if pose == "hang" then return d("gd_hang", 1, y - HANG - 2) end
  if pose == "air" then return d("gd_jump", math.abs(P.vy) < 2 and 3 or 2) end
  if pose == "fall" then return d("gd_jump", 4) end
  if pose == "land" then return d("gd_jump", 5) end
  if pose == "windup" then return d("gd_sword", 3) end
  if pose == "strike" then return d("gd_sword", 4) end
  if pose == "block" then return d("gd_sword", 5) end
  if pose == "fight" then return d("gd_sword", P.inv > 25 and 6 or 2) end
  if pose == "run" then
    if ART.has("gd_run") then return d("gd_run", P.run // 10 % ART.count("gd_run") + 1) end
    return d("gd_walk", P.run // 10 % ART.count("gd_walk") + 1)
  end
  if pose == "walk" then
    if ART.has("gd_sneak") then return d("gd_sneak", P.run // 8 % ART.count("gd_sneak") + 1) end
    return d("gd_walk", P.run // 6 % ART.count("gd_walk") + 1)
  end
  return d("gd_idle", ART.cycle("gd_idle", frames, 2))
end

-- 포졸: 그림이 있으면 그림으로
local function pj_art(g, x, y)
  local st, f = g.state, g.face
  local i
  if st == "sleep" then i = 7 + (frames // 20) % 2
  elseif st == "windup" then i = 4
  elseif st == "strike" then i = 5
  elseif st == "beaten" or st == "confused" or st == "hurt" then i = 6
  elseif g.lx and math.abs(g.x - g.lx) > 0.1 then i = 2 + (frames // 6) % 2
  else i = 1 end
  g.lx = g.x
  if st == "hurt" and frames % 4 < 2 then return true end
  if not ART.draw("pj", i, x, y, f) then return false end
  if st == "confused" then text(x - 4, y - 84, "?", F11) end
  if g.alert > 0 then text(x - 3, y - 88, "!", DEF) end
  return true
end

local function draw_guard(g, ox, oy)
  local x, y = math.floor(g.x - ox), fy(g.row) - oy
  if pj_art(g, x, y) then return end
  local f = g.face
  if g.state == "beaten" then
    -- 주저앉아 우는 포졸
    rect(x - 10, y - 4, 8, 4, 1, true)
    rect(x + 3, y - 4, 8, 4, 1, true)
    circ(x, y - 12, 12, gray(6), true)
    circ(x, y - 12, 12, 1)
    circ(x - 3, y - 16, 2, 0, true)
    circ(x + 4, y - 16, 2, 0, true)
    line(x - 6, y - 19, x - 1, y - 18, 1)
    line(x + 7, y - 19, x + 2, y - 18, 1)
    if frames % 20 < 10 then pset(x - 4, y - 12, 1) pset(x + 5, y - 11, 1) end
    -- 전립은 옆에 떨어져 있다
    circ(x + 22, y - 5, 6, 1, true)
    line(x + 12, y - 1, x + 32, y - 1, 1)
    return
  end
  if g.state == "hurt" and frames % 4 < 2 then return end
  -- 발 · 몸
  rect(x - 9, y - 3, 7, 3, 1, true)
  rect(x + 3, y - 3, 7, 3, 1, true)
  circ(x, y - 17, 14, gray(5), true)
  circ(x, y - 17, 14, 1)
  -- 전립 (넓은 챙 + 꼭지 술)
  circ(x, y - 28, 8, 1, true)
  rect(x - 16, y - 28, 33, 3, 1, true)
  line(x, y - 36, x, y - 40, 1)
  circ(x + 2, y - 41, 2, 1, true)
  -- 얼굴
  local ey = y - 20
  if g.state == "sleep" then
    line(x + f * 2, ey, x + f * 5, ey, 1)
    line(x + f * 8, ey, x + f * 11, ey, 1)
  else
    circ(x + f * 3, ey, 3, 0, true)
    circ(x + f * 10, ey, 3, 0, true)
    circ(x + f * 3, ey, 3, 1)
    circ(x + f * 10, ey, 3, 1)
    rect(x + f * 4 - 1, ey - 1, 2, 2, 1, true)
    rect(x + f * 11 - 1, ey - 1, 2, 2, 1, true)
    if g.state == "windup" or g.state == "strike" then
      line(x + f * 0, ey - 6, x + f * 5, ey - 4, 1)
      line(x + f * 13, ey - 6, x + f * 8, ey - 4, 1)
    end
    if g.state == "confused" then text(x - 4, y - 62, "?", F11) end
  end
  -- 육모방망이
  local hx, hy, bx, by
  if g.state == "sleep" then
    hx, hy, bx, by = x - f * 8, y - 8, x - f * 24, y - 2
  elseif g.state == "windup" then
    hx, hy, bx, by = x + f * 6, y - 30, x - f * 6, y - 46
  elseif g.state == "strike" then
    hx, hy, bx, by = x + f * 14, y - 18, x + f * 36, y - 16
  elseif g.state == "block" then
    hx, hy, bx, by = x + f * 15, y - 16, x + f * 16, y - 40
  else
    hx, hy, bx, by = x + f * 13, y - 15, x + f * 26, y - 30
  end
  line(hx, hy, bx, by, 1)
  line(hx + 1, hy, bx + 1, by, 1)
  line(hx, hy + 1, bx, by + 1, 1)
  circ(bx, by, 3, 1, true)
  circ(hx, hy, 3, 1, true)
  if g.alert > 0 then text(x - 3, y - 66, "!", DEF) end
end

local function draw_bricks(X, Y, gc)
  rect(X, Y, TW, RH, gray(7), true)
  for k = 0, 4 do
    local ly = Y + k * 20
    line(X, ly, X + TW - 1, ly, 1)
    local bx = X + (((k + gc) % 2 == 0) and 10 or 30)
    line(bx, ly, bx, ly + 19, 1)
  end
end

-- 횃불 조명: 방 전체를 어둡게 깔고 횃불마다 밝은 원 (바깥 → 안, 횃불끼리 섞이게 단계별로).
-- 흔들림은 frames 로만 (rnd 를 쓰면 게임 진행이 달라진다).
local LIGHT = { { 150, 5 }, { 130, 4 }, { 110, 3 }, { 90, 2 }, { 70, 1 }, { 50, 0 } } -- 반지름 · 회색
local torches = {}
local function draw_light(rx, ry, ox, oy)
  rect(0, 0, 400, 300, gray(6), true)
  local n = 0
  for r = ry * CH, ry * CH + CH - 1 do
    for c = rx * CW, rx * CW + CW - 1 do
      local ch = cell(c, r)
      if ch == "t" or ch == "T" then
        n = n + 1
        torches[n] = torches[n] or {}
        torches[n][1], torches[n][2] = c * TW + 20 - ox, r * RH + 38 - oy
      end
    end
  end
  for k, L in ipairs(LIGHT) do
    for i = 1, n do
      local fl = math.floor(math.sin(frames * 0.23 + i * 1.7 + k) * 2.5)
      circ(torches[i][1], torches[i][2], L[1] + fl, L[2] == 0 and 0 or gray(L[2]), true)
    end
  end
  -- 뒷벽 돌 줄눈 (빛 속에서만 보이게 옅게)
  for y = 12, 299, 25 do
    line(0, y, 399, y, gray(9))
    for x = ((y // 25) % 2) * 25, 399, 50 do line(x, y + 1, x, y + 24, gray(9)) end
  end
end

local function draw_cell(gc, gr, X, Y)
  local ch = cell(gc, gr)
  if ch == "#" then
    draw_bricks(X, Y, gc)
    return
  end
  -- 뒷벽 얼룩 (모래 점)
  if (gc * 7 + gr * 3) % 5 == 0 then pset(X + 10, Y + 27, gray(16)) pset(X + 29, Y + 59, gray(16)) end
  if ch == "t" or ch == "T" then
    line(X + 20, Y + 45, X + 20, Y + 58, 1)
    line(X + 19, Y + 45, X + 19, Y + 58, 1)
    line(X + 13, Y + 58, X + 27, Y + 58, 1)
    local fl = (frames // 5) % 2
    circ(X + 20, Y + 38 - fl, 5 + fl, 1, true)
    circ(X + 20, Y + 39, 2, 0, true)
  end
  if ch == "D" then
    -- 옥방 문: 나무 문, 열리면 안이 검다
    local dx, dy, dw, dh = X - 6, Y + 14, TW + 12, FEET - 14
    rect(dx, dy, dw, dh, 1)
    if door > 0 then
      rect(dx + 1, dy + 1, math.floor((dw - 2) * door), dh - 2, 1, true)
    else
      for i = 1, 4 do line(dx + i * 10, dy + 1, dx + i * 10, dy + dh - 1, 1) end
      rect(dx + dw - 12, dy + 32, 6, 9, 1, true)
    end
  end
  if SIGNS[gr * 1000 + gc] then
    -- 낙서: 삐뚤빼뚤한 줄
    for i = 0, 2 do
      line(X + 5, Y + 34 + i * 8, X + 32 - (i * 7) % 13, Y + 35 + i * 8, gray(12))
    end
  end
  if not floor_at(gc, gr) then return end
  -- 바닥 판
  local sy = Y + FEET
  local key = gr * 1000 + gc
  local dy = (loose[key] and frames % 2 == 0) and 1 or 0
  -- 비스듬히 내려다본 바닥: 윗면 (밝게, 발이 가운데) + 앞면 (어둡게)
  local top = sy - 4 + dy
  rect(X, top, TW, 8, gray(2), true)
  line(X, top, X + TW - 1, top, 1)
  rect(X, top + 8, TW, 8, gray(7), true)
  line(X, top + 8, X + TW - 1, top + 8, 1)
  line(X, top + 15, X + TW - 1, top + 15, 1)
  line(X + TW - 1, top + 8, X + TW - 1, top + 15, 1)
  if not floor_at(gc - 1, gr) then line(X, top, X, top + 15, 1) end
  if not floor_at(gc + 1, gr) then line(X + TW - 1, top, X + TW - 1, top + 15, 1) end
  if ch == "~" then
    line(X + 6, sy + 2 + dy, X + 16, sy + 11 + dy, 1)
    line(X + 22, sy + 3 + dy, X + 32, sy + 10 + dy, 1)
  elseif ch == "^" then
    local near = row_of(P.y) == gr and math.abs(P.x - (gc * TW + 20)) < 72
    local h = near and 14 or 3
    for i = 0, 3 do
      local bx = X + 2 + i * 9
      line(bx, sy - 4, bx + 4, sy - 4 - h, 1)
      line(bx + 4, sy - 4 - h, bx + 8, sy - 4, 1)
      line(bx + 4, sy - 3 - h, bx + 4, sy - 4, 1)
    end
  elseif ch == "p" then
    local down = gate_to > 0 and 2 or 0
    rect(X + 7, sy - 4 + down, 26, 4, 1, true)
  elseif ch == "+" then
    -- 주먹밥 (세모 + 김)
    local bx, by = X + 20, sy - 4
    for i = 0, 9 do line(bx - i, by - 10 + i, bx + i, by - 10 + i, 0) end
    line(bx, by - 11, bx - 10, by - 1, 1)
    line(bx, by - 11, bx + 10, by - 1, 1)
    line(bx - 10, by - 1, bx + 10, by - 1, 1)
    rect(bx - 4, by - 5, 9, 4, 1, true)
    if frames % 40 < 20 then pset(bx + 12, by - 12, 1) end
  end
  if rubble[key] then
    for i = 0, 4 do circ(X + 6 + i * 7, sy - 4, 3, gray(10), true) end
  end
end

local function draw_gates(rx, ry, ox, oy)
  for r = ry * CH, ry * CH + CH - 1 do
    for c = rx * CW, rx * CW + CW - 1 do
      if cell(c, r) == "|" then
        local X, Y = c * TW - ox, r * RH - oy
        local top, bot = Y + 8, Y + FEET - 4
        local lift = math.floor(gate * (FEET - 16))
        rect(X - 3, Y, TW + 6, 8, 1, true)
        for i = 0, 4 do
          local bx = X + 4 + i * 8
          rect(bx, top, 4, bot - lift - top, 1, true)
        end
        rect(X, bot - lift - 4, TW, 4, 1, true)
      end
    end
  end
end

-- 둥근 사각형 채우기 (두 사각형 + 네 귀퉁이 원)
local function rfill(x, y, w, h, r, c)
  rect(x + r, y, w - 2 * r, h, c, true)
  rect(x, y + r, w, h - 2 * r, c, true)
  circ(x + r, y + r, r, c, true)
  circ(x + w - 1 - r, y + r, r, c, true)
  circ(x + r, y + h - 1 - r, r, c, true)
  circ(x + w - 1 - r, y + h - 1 - r, r, c, true)
end

-- 발밑 그림자: 망점 타원 (x 가운데, y 바닥, 반폭 w)
local function shadow(x, y, w)
  local h = math.max(2, w // 5)
  for dy = -h, h do
    local k = 1 - (dy / (h + 0.5)) ^ 2
    local hw = math.floor(w * math.sqrt(k) + 0.5)
    if hw > 0 then rect(math.floor(x) - hw, math.floor(y) + dy, hw * 2, 1, gray(13), true) end
  end
end

-- 그 자리 아래로 가장 가까운 바닥 (없으면 nil)
local function ground_below(x, y)
  local c = col(x)
  for r = math.max(0, row_of(y - 1)), NR - 1 do
    if fy(r) >= y - 1 and floor_at(c, r) and not solid(c, r) then return fy(r) end
  end
  return nil
end

-- 검은 판 (Playdate 풍 HUD): 흰 테두리 1 px, 한쪽 끝을 비스듬히. side = 1 이면 오른쪽 끝이 빗변, -1 이면 왼쪽
local function panel(x, y, w, h, side)
  for i = -1, h do
    local cut = (h - math.max(0, math.min(h - 1, i))) // 2
    if side > 0 then
      rect(x - 1, y + i, w + cut + 2, 1, 0, true)
    else
      rect(x - cut - 1, y + i, w + cut + 2, 1, 0, true)
    end
  end
  for i = 0, h - 1 do
    local cut = (h - i) // 2
    if side > 0 then rect(x, y + i, w + cut, 1, 1, true) else rect(x - cut, y + i, w + cut, 1, 1, true) end
  end
end

-- 검은 테두리 흰 둥근 상자
local function rbox(x, y, w, h, r)
  rfill(x, y, w, h, r or 5, 1)
  rfill(x + 1, y + 1, w - 2, h - 2, (r or 5) - 1, 0)
end

local function draw_bubble(b, ox, oy)
  local x, y
  if b.who == "P" then
    x, y = P.x, P.y - 84
  elseif b.who == "G" then
    if not G then return end
    x, y = G.x, fy(G.row) - 80
  else
    x, y = b.who.x, b.who.y
  end
  x, y = math.floor(x - ox), math.floor(y - oy)
  if x < -20 or x > 420 or y < -20 or y > 340 then return end -- 다른 방
  local f = F9W
  local w, h = text_width(b.s, f)
  local bx = math.max(4, math.min(396 - w - 10, x - (w + 10) // 2))
  local by = math.max(4, y - h - 8)
  rbox(bx, by, w + 12, h + 8, 6)
  if b.who == "P" or b.who == "G" then
    -- 꼬리: 둥근 상자 아래에서 말하는 쪽으로
    local tx = math.max(bx + 8, math.min(bx + w + 4, x))
    for i = 0, 5 do
      local half = 4 - i * 4 // 5
      line(tx - half, by + h + 6 + i, tx + half - 1, by + h + 6 + i, 0)
      pset(tx - half - 1, by + h + 6 + i, 1)
      pset(tx + half, by + h + 6 + i, 1)
    end
    pset(tx, by + h + 12, 1)
  end
  text(bx + 6, by + 4, b.s, f)
end

local function clock_text()
  local s = math.max(0, (DAWN - T) // FPS)
  return string.format("%d:%02d", s // 60, s % 60)
end

local function draw_hud()
  panel(0, 0, 130, 18, 1)
  for i = 1, 3 do spr(i <= P.hp and "heart" or "heart0", 5 + (i - 1) * 10, 6) end
  for i = 1, talismans do spr("tal", 38 + (i - 1) * 8, 5) end
  text(66, 3, practice and "연습장" or ("닭까지 " .. clock_text()), F9I)
  local rx, ry = room_of(P.x, P.y)
  local room = RM[rx .. "," .. ry]
  if room then
    local w = text_width(room.hint, F9I)
    local hy = w > 240 and 21 or 0      -- 길면 한 줄 아래로
    panel(400 - w - 8, hy, w + 8, 18, -1)
    text(400 - w - 4, hy + 3, room.hint, F9I)
  end
end

local function draw_play()
  cls(0)
  local rx, ry = room_of(P.x, P.y)
  local ox, oy = rx * 400, ry * 300
  if shake > 0 then ox, oy = ox + rnd(5) - 2, oy + rnd(3) - 1 end
  draw_light(rx, ry, ox, oy)
  for r = 0, CH - 1 do
    for c = 0, CW - 1 do draw_cell(rx * CW + c, ry * CH + r, c * TW + (rx * 400 - ox), r * RH + (ry * 300 - oy)) end
  end
  for _, d in ipairs(debris) do
    rect(math.floor(d.x - ox), math.floor(d.y - oy), TW, 10, gray(4), true)
    rect(math.floor(d.x - ox), math.floor(d.y - oy), TW, 10, 1)
  end
  if G then shadow(G.x - ox, fy(G.row) - oy + 2, 16) end
  if decoy then shadow(decoy.x - ox, fy(decoy.row) - oy + 2, 15) end
  if P.state ~= "dead" and P.state ~= "exit" and not P.hang then
    local gy = ground_below(P.x, P.y)
    if gy then
      local d = gy - P.y                  -- 높이 뜰수록 작게
      local w = math.floor(15 * math.max(0.35, 1 - d / 160))
      shadow(P.x - ox, gy - oy + 2, w)
    end
  end
  if decoy and frames % 4 < 3 then
    if not ART.draw("gd_idle", 1, decoy.x - ox, fy(decoy.row) - oy, decoy.face) then
      draw_gd(decoy.x - ox, fy(decoy.row) - oy, decoy.face, "stand", 0, 0, 0, true)
    end
    text(math.floor(decoy.x - ox) - 10, fy(decoy.row) - oy - 88, "분신", F9)
  end
  if G then draw_guard(G, ox, oy) end
  local hide = P.state == "exit" and P.t > 50
  if not hide and not (P.inv > 0 and P.state ~= "dead" and frames % 4 < 2) then
    local pose = player_pose()
    ox_, oy_ = ox, oy
    if P.kx and P.state ~= "dead" then draw_ribbon(ox, oy) end -- 지난 프레임의 매듭 자리에서 (그림 뒤로)
    local drawn = gd_art(pose, P.x - ox, P.y - oy, P.face)
    if drawn and ART.kx then P.kx, P.ky = ART.kx + ox, ART.ky + oy else P.kx, P.ky = nil, nil end
    if not drawn then
      if P.state ~= "dead" then draw_scarf(ox, oy) end
      local hx, hy = 0, 0
      if P.hang then hx, hy = P.hang.ex - ox, fy(P.hang.R) - oy end
      local blink = (frames % 100) < 4 or P.inv > 20
      draw_gd(P.x - ox, P.y - oy, P.face, pose, P.run, hx, hy, blink)
    end
  end
  draw_gates(rx, ry, ox, oy)
  for _, b in ipairs(bubbles) do draw_bubble(b, ox, oy) end
  draw_hud()
  if msg_t > 0 then
    local w = text_width(msg, F11I)
    rfill(200 - w // 2 - 11, 118, w + 22, 26, 8, 0)    -- 흰 테두리
    rfill(200 - w // 2 - 10, 119, w + 20, 24, 7, 1)
    text(200 - w // 2, 123, msg, F11I)
  end
end

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

local function draw_title()
  cls(0)
  -- 달 · 기와지붕 실루엣
  circ(350, 170, 20, gray(3), true)
  circ(350, 170, 20, 1)
  rect(0, 230, 400, 70, gray(9), true)
  for i = 0, 7 do
    local x = i * 56 - 10
    line(x, 230, x + 28, 214, 1)
    line(x + 28, 214, x + 56, 230, 1)
  end
  line(0, 230, 399, 230, 1)
  center(40, "길동,", BIG)
  center(76, "새벽닭이 울기 전에", BIG)
  center(118, "— 1장 · 관아 지하 옥 (데모) —", F11)
  if not ART.draw("gd_idle", ART.cycle("gd_idle", frames, 2), 200, 236, 1) then
    draw_scarf(0, 0)
    draw_gd(200, 222, 1, "stand", 0, 0, 0, frames % 100 < 4)
  end
  if frames % 40 < 28 then center(150, "A 시작", F11) end
  center(168, "SELECT 동작 시험", F9)
  rect(14, 258, 372, 26, 0, true)
  rect(14, 258, 372, 26, 1)
  center(265, "← → 달리기 · A 점프 · ↑ 매달리기 · B 살금살금 · SELECT 분신술", F9)
end

local function draw_end()
  cls(0)
  local used = T // FPS
  center(22, "1장 끝", BIG)
  center(58, "— 복실이를 구했다! —", F11)
  local f = F11
  center(90, string.format("걸린 시간 %d:%02d · 넘어진 횟수 %d · 남은 부적 %d", used // 60, used % 60, deaths, talismans), f)
  local verdict
  if deaths == 0 then verdict = "한 번도 안 넘어지다니, 과연 두령님!"
  elseif deaths <= 3 then verdict = "몇 번 구른 건 비밀로 해 두지요."
  elseif deaths <= 8 then verdict = "활빈당 체면이… 그래도 구했으니 됐다."
  else verdict = "복실이가 기다리다 밥을 세 그릇 먹었다." end
  center(114, verdict, f)
  -- 길동과 복실이
  if not ART.draw("gd_idle", ART.cycle("gd_idle", frames, 2), 170, 236, 1) then
    draw_gd(170, 230, 1, "stand", 0, 0, 0, frames % 100 < 4)
  end
  local bx, by = 230, 230
  rect(bx - 6, by - 20, 12, 12, 1)
  rect(bx - 5, by - 19, 10, 10, 0, true)
  rect(bx - 4, by - 8, 3, 8, 1, true)
  rect(bx + 1, by - 8, 3, 8, 1, true)
  circ(bx, by - 30, 11, 0, true)
  circ(bx, by - 30, 11, 1)
  circ(bx, by - 38, 9, 1, true)
  rect(bx - 15, by - 36, 6, 14, 1, true)
  rect(bx + 9, by - 36, 6, 14, 1, true)
  rect(bx - 6, by - 31, 2, 3, 1, true)
  rect(bx + 3, by - 31, 2, 3, 1, true)
  line(bx - 2, by - 25, bx + 2, by - 25, 1)
  text(bx + 16, by - 50, "냠", F9)
  center(250, "2장 · 곳간 — 쥐 떼가 기다린다 (데모 끝)", f)
  if frames % 40 < 28 then center(274, "A 처음으로", f) end
end

local MV_VIEW = { "오른쪽", "왼쪽", "2 배" }

local function draw_motion()
  cls(0)
  local name = ART.SHEETS[mv.i]
  local t = ART.info(name)
  local face = mv.view == 2 and -1 or 1
  text(4, 3, string.format("동작 시험 %d/%d · %s", mv.i, #ART.SHEETS, name), F11)
  text(4, 20, "↑↓ 동작 · ←→ 한 장 · A " .. (mv.play and "멈춤" or "재생") .. " · B 빠르기 · SELECT 보기 · START 연습장", F9)
  line(0, 34, 399, 34, 1)
  if not t then
    center(110, "아직 그림이 없다 — ai-img 가 만드는 중", F11)
    center(132, "(게임에선 서기 그림으로 대신한다)", F9)
    return
  end
  local f = math.min(mv.f, t.n)
  text(4, 38, string.format("%d / %d 장 · %d×%d · 기준 x %d · %d fps · %s",
    f, t.n, t.w[f], t.h[f], t.foot[f] or 0, mv.fps, MV_VIEW[mv.view]), F9)
  -- 위: 흰 바탕 (왼쪽) · 게임 바탕 gray(6) (오른쪽), 바닥 y 205
  local GY = 205
  if mv.view == 3 then
    rect(0, 52, 400, GY - 52 + 4, gray(6), true)
    ART.draw(name, f, 200, GY, face, nil, 2)
    line(0, GY + 1, 399, GY + 1, 1)
    line(200, GY + 2, 200, GY + 6, 1)
  else
    rect(200, 52, 200, GY - 52 + 4, gray(6), true)
    for _, cx in ipairs({ 100, 300 }) do
      ART.draw(name, f, cx, GY, face)
      line(cx, GY + 2, cx, GY + 6, 1)  -- 기준점 (몸통 가운데)
    end
    line(0, GY + 1, 399, GY + 1, 1)
  end
  -- 아래: 모든 장 (지금 장 밑에 막대)
  local slot = math.min(60, 400 // t.n)
  local x0 = (400 - slot * t.n) // 2
  for k = 1, t.n do
    local cx = x0 + slot * (k - 1) + slot // 2
    ART.draw(name, k, cx, 290, face)
    if k == f then rect(cx - slot // 2 + 4, 293, slot - 8, 4, 1, true) end
  end
end

function draw()
  if scene == "title" then
    draw_title()
  elseif scene == "motion" then
    draw_motion()
  elseif scene == "end" then
    draw_end()
  elseif scene == "story" and T == 0 then
    -- 서장: 밤의 대감댁
    -- 서장: 밤의 대감댁 (대화창이 아래 1/3 을 덮으니 위쪽에)
    cls(0)
    circ(340, 40, 18, gray(3), true)
    circ(340, 40, 18, 1)
    rect(0, 180, 400, 120, gray(10), true)
    for yy = 72, 108, 3 do -- 기와지붕 (줄무늬 면)
      local k = (yy - 70) / 40
      line(math.floor(160 - 130 * k), yy, math.floor(160 + 130 * k), yy, 1)
    end
    line(30, 110, 160, 70, 1)
    line(160, 70, 290, 110, 1)
    line(24, 112, 296, 112, 1)
    rect(60, 110, 200, 70, 0, true)
    rect(60, 110, 200, 70, 1)
    for i = 1, 4 do line(60 + i * 40, 110, 60 + i * 40, 180, 1) end
    line(0, 180, 399, 180, 1)
    if not ART.draw("gd_idle", 1, 330, 180, -1) then draw_gd(330, 180, -1, "stand", 0, 0, 0, frames % 100 < 4) end
    text(296, 112, "…", F11)
  else
    draw_play()
  end
end
