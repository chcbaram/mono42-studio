-- main.lua — 몰리 크리스마스: 산타 모자 · 사슴뿔을 쓴 몰리 (정육면체 캐릭터) 축하 카드.
--   눈 내리는 밤, 몰리가 걸어 나와 인사하고 캐럴이 흐른다. 그 뒤 키로 움직인다.
--   ← → 걷기 (걷는 쪽으로 몸을 돌림) · A 점프 · B 빙글 (한 바퀴 돌며 뛰고 인사 말풍선) · ↑ 선물 떨어뜨리기 · ↓ 웅크리기
--   START 음악 켬 / 끔 · SELECT 다음 곡
-- 몰리는 스프라이트가 아니라 3D 로 그린다: 상자 (몸 · 다리 · 발판) 꼭짓점을 돌려 정사영하고 보이는 면만 빛에 따라 회색으로,
-- 얼굴 · 모자 · 뿔도 몸 좌표의 점이라 같이 돈다 — 360° 회전 · 눌림 · 늘어남 · 모자 흔들림을 부드럽게.

local floor, sin, cos, sqrt, abs, min, max = math.floor, math.sin, math.cos, math.sqrt, math.abs, math.min, math.max
local poly, rect, circ, text = poly, rect, circ, text
local songs = require("songs")

local K = 30 / fps()                 -- 30 fps 기준 빠르기를 이 fps 로
local GY = 270                       -- 발바닥 (땅)
local S = 112                        -- 몸 앞면 크기
local LEG = 30                       -- 다리 길이 (몸 앞 모서리에 가려지는 몫까지)
local DX, DY = 22, -18               -- 윗면 · 옆면 깊이 (오른쪽 위로)

local SKY, BODY, TOP, SIDE, SHADOW   -- init 에서 gray()
local GR = {}                        -- 밝기 0 ~ 16 → gray()

-- 상태 -------------------------------------------------------------------

local m = {                          -- 몰리
  x = -80, vx = 0, h = 0, vy = 0,    -- 가로 자리 · 땅에서 높이
  sq = 0, sqv = 0,                   -- 눌림 (+ 납작 · − 길쭉)
  hat = 0, hatv = 0,                 -- 모자 끝 흔들림
  phase = 0,                         -- 걸음
  blink = 0, wave = 0, air = false,
  yaw = 0.5, spin = 0,               -- 몸 방향 (y 축 회전) · 빙글 남은 프레임
  face = 0, bheld = false, bturn = false, -- B + ← → 로 돌려 둔 방향 · B 누르는 중 · 그동안 돌렸나
}
local t = 0                          -- 프레임
local intro = true                   -- 처음 걸어 나와 인사하기 (아무 키나 누르면 건너뜀)
local title_n = 0                    -- 보인 제목 글자 수
local bubble, bubble_t, bubble_i = nil, 0, 0
local BUBBLES = { "메리 크리스마스!", "행복한 연말 되세요!", "호호호~", "선물 받으세요!" }
local gifts = {}
local snow_back, snow_front = {}, {}
local music_on, song_i = true, 1
local vibe = true

-- 그리기 도우미 ----------------------------------------------------------

local q4 = { 0, 0, 0, 0, 0, 0, 0, 0 }
local q3 = { 0, 0, 0, 0, 0, 0 }
local q6 = { 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0 }

local function quad(a, b, c, d, e, f, g, h, col)
  q4[1], q4[2], q4[3], q4[4], q4[5], q4[6], q4[7], q4[8] = a, b, c, d, e, f, g, h
  poly(q4, col, true)
  poly(q4, 1)
end

local function grow_pt(x, y, cx, cy, g)
  local dx, dy = x - cx, y - cy
  local l = sqrt(dx * dx + dy * dy) + 0.001
  return x + dx / l * g, y + dy / l * g
end

local function tri(a, b, c, d, e, f, col, grow, gcol)
  if grow then                         -- 테두리: 무게중심에서 grow 만큼 키운 삼각형을 먼저
    local cx, cy = (a + c + e) / 3, (b + d + f) / 3
    q3[1], q3[2] = grow_pt(a, b, cx, cy, grow)
    q3[3], q3[4] = grow_pt(c, d, cx, cy, grow)
    q3[5], q3[6] = grow_pt(e, f, cx, cy, grow)
    poly(q3, gcol, true)
  end
  q3[1], q3[2], q3[3], q3[4], q3[5], q3[6] = a, b, c, d, e, f
  poly(q3, col, true)
end

local function seg(x0, y0, x1, y1, h, col)  -- 굵은 선 (끝 둥글게)
  local dx, dy = x1 - x0, y1 - y0
  local l = sqrt(dx * dx + dy * dy)
  if l > 0.01 then
    local nx, ny = -dy / l * h, dx / l * h
    q4[1], q4[2], q4[3], q4[4] = x0 + nx, y0 + ny, x1 + nx, y1 + ny
    q4[5], q4[6], q4[7], q4[8] = x1 - nx, y1 - ny, x0 - nx, y0 - ny
    poly(q4, col, true)
  end
  circ(floor(x1 + 0.5), floor(y1 + 0.5), floor(h + 0.5), col, true)
end

local function capsule(x0, x1, y, r, col)
  x0, x1, y, r = floor(x0), floor(x1), floor(y), floor(r)
  rect(x0, y - r, x1 - x0 + 1, 2 * r + 1, col, true)
  circ(x0, y, r, col, true)
  circ(x1, y, r, col, true)
end

local dome = {}
local function half_dome(cx, cy, r)       -- 아래가 평평한 반원 (흰색, 검은 테두리)
  local n = 0
  for i = 0, 10 do
    local a = math.pi * i / 10
    dome[n + 1], dome[n + 2] = cx + cos(a) * r, cy - sin(a) * r
    n = n + 2
  end
  for i = n + 1, #dome do dome[i] = nil end
  poly(dome, 0, true)
end

local function star(cx, cy, r, col)       -- 다섯 갈래 별 (볼록 조각으로)
  local ix, iy = {}, {}
  for i = 0, 4 do
    local a = -math.pi / 2 + (i + 0.5) * 2 * math.pi / 5
    ix[i], iy[i] = cx + cos(a) * r * 0.42, cy + sin(a) * r * 0.42
  end
  local pent = {}
  for i = 0, 4 do pent[#pent + 1] = ix[i]; pent[#pent + 1] = iy[i] end
  for i = 0, 4 do
    local a = -math.pi / 2 + i * 2 * math.pi / 5
    local p = (i + 4) % 5
    tri(cx + cos(a) * r, cy + sin(a) * r, ix[p], iy[p], ix[i], iy[i], col)
  end
  poly(pent, col, true)
end

-- 배경 (한 번 그려 screen_save) -------------------------------------------

local TREES = {                            -- 가운데 x, 밑 y, 배율
  { x = 354, y = 262, s = 1.0 },
  { x = 40, y = 262, s = 0.62 },
}
local lights = {}                          -- 나무 전구 (번갈아 반짝)

local function tree(tr)
  local cx, y, s = tr.x, tr.y, tr.s
  rect(floor(cx - 6 * s), floor(y - 16 * s), floor(12 * s), floor(18 * s), 1, true)
  local tiers = { { 50, 0, 52 }, { 40, 34, 46 }, { 30, 66, 42 } } -- 반폭, 밑 올림, 높이
  local top
  for i = 1, 3 do
    local w, up, hh = tiers[i][1] * s, tiers[i][2] * s, tiers[i][3] * s
    local yb = y - 12 * s - up
    tri(cx - w, yb, cx + w, yb, cx, yb - hh, 1, 2.5, 0)
    -- 가지 끝 눈
    capsule(cx - w + 6 * s, cx - w * 0.35, yb - 2, max(1, 2 * s), 0)
    capsule(cx + w * 0.3, cx + w - 8 * s, yb - 2, max(1, 2 * s), 0)
    for k = -1, 1, 2 do
      lights[#lights + 1] = { x = floor(cx + k * w * 0.45), y = floor(yb - hh * 0.3), r = max(2, floor(3 * s)) }
    end
    lights[#lights + 1] = { x = floor(cx + (i % 2 == 0 and 1 or -1) * w * 0.12), y = floor(yb - hh * 0.62), r = max(2, floor(3 * s)) }
    top = yb - hh
  end
  tr.top = top
  star(cx, top - 2, 13 * s, 0)
end

local function draw_background()
  cls(0)
  rect(0, 0, 400, 256, SKY, true)
  -- 달 (초승달)
  circ(62, 92, 17, 0, true)
  circ(70, 86, 15, SKY, true)
  -- 별
  for i = 1, 34 do
    local x, y = rnd(400), rnd(240)
    if i % 5 == 0 then
      rect(x - 2, y, 5, 1, 0, true); rect(x, y - 2, 1, 5, 0, true)
    else
      pset(x, y, 0)
    end
  end
  -- 눈 쌓인 땅 (둥근 둔덕들)
  for i = 0, 9 do
    circ(i * 44 + rnd(20), 262 + rnd(6), 18 + rnd(10), 0, true)
  end
  rect(0, 256, 400, 44, 0, true)
  for i = 1, #TREES do tree(TREES[i]) end
  screen_save()
end

-- 눈 ------------------------------------------------------------------

local function new_flake(f, top)
  f.x = rnd(420) - 10
  f.y = top and -rnd(40) or rnd(300)
  f.ph = rnd() * 6.28
  return f
end

local function init_snow()
  for i = 1, 46 do
    local f = new_flake({}, false); f.v = (0.5 + rnd() * 0.6) * K; f.r = 1
    snow_back[i] = f
  end
  for i = 1, 16 do
    local f = new_flake({}, false); f.v = (1.3 + rnd() * 0.8) * K; f.r = 2
    snow_front[i] = f
  end
end

local function step_snow(list)
  for i = 1, #list do
    local f = list[i]
    f.y = f.y + f.v
    f.ph = f.ph + 0.06 * K
    if f.y > 300 then new_flake(f, true) end
  end
end

local function draw_snow(list)
  for i = 1, #list do
    local f = list[i]
    local x, y = floor(f.x + sin(f.ph) * 6), floor(f.y)
    if f.r == 1 then rect(x, y, 2, 2, 0, true) else circ(x, y, 2, 0, true) end
  end
end

-- 음악 ------------------------------------------------------------------

local player = { parts = nil, frame = 0 }

local function music_stop()
  if player.parts then
    for _, p in ipairs(player.parts) do snd.note_off(p.part) end
  end
  player.parts = nil
end

local function music_start(i)
  music_stop()
  local s = songs[i]
  player.parts, player.frame, player.step = {}, 0, max(1, floor(fps() * s.eighth + 0.5))
  for _, p in ipairs(s.parts) do
    snd.inst(p.part, p.inst)
    player.parts[#player.parts + 1] = { part = p.part, vel = p.vel, seq = p.seq, i = 0, left = 0, on = nil }
  end
end

local function music_tick()
  local pl = player
  if not pl.parts then return end
  if pl.frame % pl.step == 0 then
    local wrap = false
    for _, p in ipairs(pl.parts) do
      if p.left <= 0 then
        if p.on then snd.note_off(p.part, p.on); p.on = nil end
        p.i = p.i + 1
        if p.i > #p.seq then p.i = 1; wrap = true end
        local ev = p.seq[p.i]
        if ev[1] then snd.note_on(p.part, ev[1], p.vel); p.on = ev[1] end
        p.left = ev[2]
      end
      p.left = p.left - 1
    end
  end
  pl.frame = pl.frame + 1
end

-- 효과 ------------------------------------------------------------------

local function buzz(ms, v)
  if vibe then vibrate(ms, v) end
end

local function say()
  bubble_i = bubble_i % #BUBBLES + 1
  bubble, bubble_t = BUBBLES[bubble_i], floor(2.4 * fps())
end

local function jump(power)
  if m.air then return end
  m.vy = -power * K
  m.air = true
  m.sq = -0.16
  snd.tone(330, 140, { wave = "tri", to = 700, vol = 0.3 })
end

local SPIN_N                         -- 한 바퀴 프레임 (init)

local function do_wave()
  m.wave = floor(1.6 * fps())
  if m.spin == 0 then m.spin = SPIN_N end
  say()
  snd.play("C6 E6 G6 C7:200", { len = 70, wave = "tri", vol = 0.25 })
  if not m.air then jump(8.5) end
end

local function drop_gift()
  if #gifts >= 6 then table.remove(gifts, 1) end
  local w = 22 + rnd(16)
  local x
  repeat x = 30 + rnd(340) until abs(x - m.x) > 70 or rnd() < 0.15
  gifts[#gifts + 1] = { x = x, y = -40, vy = 0, w = w, h = 16 + rnd(12), dark = rnd(2) == 0, bounced = false }
  snd.play("G6 D6", { len = 60, wave = "square", vol = 0.15 })
end

-- 생명주기 ----------------------------------------------------------------

function init()
  SKY, BODY, TOP, SIDE, SHADOW = gray(13), 1, gray(5), gray(10), gray(6)
  for i = 0, 16 do GR[i] = gray(i) end
  SPIN_N = floor(0.9 * fps())
  draw_background()
  init_snow()
  if music_on then music_start(song_i) end
end

local function step_molly()
  local want = 0
  if intro then
    -- 걸어 나와 가운데에서 멈추고 인사
    if m.x < 200 then want = 1 end
    if t == floor(3.4 * fps()) then do_wave() end
    if t > floor(4.6 * fps()) then intro = false end
  else
    -- B 를 누른 채 ← → = 제자리에서 돌리기 (떼면 그 방향 그대로), B 만 눌렀다 떼면 빙글 한 바퀴
    local turn = (btn("right") and 1 or 0) - (btn("left") and 1 or 0)
    if btnp("b") then m.bturn = false end
    if btn("b") and turn ~= 0 then
      m.bturn = true
      m.face = m.face + turn * 0.14 * K
    else
      want = turn
    end
    if m.bheld and not btn("b") and not m.bturn then do_wave() end
    m.bheld = btn("b")
    if btnp("a") then jump(10.5) end
    if btnp("up") then drop_gift() end
  end
  local speed = 3.4 * K
  m.vx = m.vx + (want * speed - m.vx) * (m.air and 0.12 or 0.25)
  if abs(m.vx) < 0.05 then m.vx = 0 end
  m.x = m.x + m.vx
  if not intro then
    if m.x < 70 then m.x, m.vx = 70, 0 end
    if m.x > 320 then m.x, m.vx = 320, 0 end
  end

  -- 점프 · 땅
  if m.air then
    m.vy = m.vy + 0.62 * K * K
    m.h = m.h - m.vy
    if m.h <= 0 then
      local hit = m.vy
      m.h, m.vy, m.air = 0, 0, false
      m.sqv = m.sqv + min(0.09, hit * 0.012)
      snd.tone(120, 70, { wave = "noise", vol = 0.18 })
      if hit > 8 * K then buzz(40, 0.4) end
    end
  end

  -- 걸음
  if not m.air and abs(m.vx) > 0.3 then
    m.phase = m.phase + abs(m.vx) * 0.11
  else
    m.phase = m.phase * 0.8
  end

  -- 눌림 용수철 (↓ 는 웅크리기)
  local target = 0
  if not intro and btn("down") and not m.air then target = 0.14 end
  if m.air then target = -0.06 end
  m.sqv = m.sqv + (target - m.sq) * 0.28 - m.sqv * 0.28
  m.sq = m.sq + m.sqv

  -- 모자 끝: 움직임 반대로 흔들림
  m.hatv = m.hatv + (-m.vx * 0.12 + (m.air and m.vy * 0.02 or 0) - m.hat) * 0.18 - m.hatv * 0.16
  m.hat = max(-1.2, min(1.2, m.hat + m.hatv))

  -- 몸 방향: 빙글 (B) 은 한 바퀴, 아니면 걷는 쪽으로 살짝 돌고 서 있으면 앞으로 (살랑)
  if m.spin > 0 then
    m.yaw = m.yaw + 2 * math.pi / SPIN_N
    m.spin = m.spin - 1
    if m.spin == 0 then m.yaw = m.yaw - 2 * math.pi end
  else
    -- 걸으면 걷는 쪽으로 살짝 (돌려 둔 방향은 잊음), 서 있으면 돌려 둔 방향 (m.face) 에서 살랑.
    -- 차이는 −π ~ π 로 접어서 가까운 쪽으로 돈다
    if want ~= 0 then m.face = 0 end
    local target = want ~= 0 and want * 0.55 or m.face + (m.bturn and btn("b") and 0 or sin(t * 0.035) * 0.12)
    local d = target - m.yaw
    d = math.atan(sin(d), cos(d))
    m.yaw = m.yaw + d * (m.bturn and btn("b") and 0.5 or 0.14)
  end

  -- 눈 깜빡임
  if m.blink > 0 then m.blink = m.blink - 1
  elseif rnd(floor(3.5 * fps())) == 0 then m.blink = 4 end
  if m.wave > 0 then m.wave = m.wave - 1 end
end

local function step_gifts()
  local g = 0.55 * K * K
  for i = 1, #gifts do
    local p = gifts[i]
    if p.y < GY or p.vy ~= 0 then
      p.vy = p.vy + g
      p.y = p.y + p.vy
      if p.y >= GY then
        p.y = GY
        if not p.bounced and p.vy > 3 then
          p.vy, p.bounced = -p.vy * 0.35, true
          snd.tone(180, 50, { wave = "noise", vol = 0.12 })
          buzz(30, 0.3)
        else
          p.vy = 0
        end
      end
    end
  end
end

function update()
  t = t + 1
  if intro and t > 8 and (btnp("a") or btnp("b") or btnp("left") or btnp("right") or btnp("up")) then
    intro = false
    if m.x < 120 then m.x = 120 end
    title_n = 99
  end
  if btnp("start") then
    music_on = not music_on
    if music_on then music_start(song_i) else music_stop() end
  end
  if btnp("select") then
    song_i = song_i % #songs + 1
    music_on = true
    music_start(song_i)
  end
  if t > floor(1.2 * fps()) and t % 2 == 0 and title_n < 99 then title_n = title_n + 1 end
  step_molly()
  step_gifts()
  step_snow(snow_back)
  step_snow(snow_front)
  if bubble_t > 0 then bubble_t = bubble_t - 1; if bubble_t == 0 then bubble = nil end end
  music_tick()
end

-- 몰리 (3D) ---------------------------------------------------------------
-- 몸 좌표: x 오른쪽, y 위 (몸 밑 = 0), z 앞 (보는 쪽). 몸을 y 축으로 yaw 만큼 돌리고,
-- 카메라는 PITCH 만큼 위에서 내려다본다 (정사영). 깊이 + = 보는 사람 쪽.

local PITCH = 0.24
local CP, SP = cos(PITCH), sin(PITCH)
local cyw, syw = 1, 0                  -- 이번 프레임 yaw 의 cos · sin
local OX, OY = 0, 0                    -- 몸 밑 가운데의 화면 자리
local LX, LY, LZ = -0.55, 0.78, 0.22   -- 빛 (왼쪽 위 앞)

local function P(x, y, z)
  local x1 = x * cyw + z * syw
  local z1 = -x * syw + z * cyw
  return OX + x1, OY - (y * CP - z1 * SP), z1 * CP + y * SP
end

local function depth_of(x, y, z)
  return (-x * syw + z * cyw) * CP + y * SP
end

-- 상자 하나: 보이는 면을 빛에 따라 회색으로. 꼭짓점 · 보이는 면은 BX · BY · BV 에 남는다
local BX, BY, BV = {}, {}, {}
local FACES = {                        -- 꼭짓점 넷 (아래 둘 · 위 둘 차례) + 법선
  { 4, 3, 7, 8, 0, 0, 1 },             -- 1 앞
  { 2, 1, 5, 6, 0, 0, -1 },            -- 2 뒤
  { 3, 2, 6, 7, 1, 0, 0 },             -- 3 오른쪽
  { 1, 4, 8, 5, -1, 0, 0 },            -- 4 왼쪽
  { 8, 7, 6, 5, 0, 1, 0 },             -- 5 위
  { 1, 2, 3, 4, 0, -1, 0 },            -- 6 아래
}

local function box(x0, x1, y0, y1, z0, z1, opt)
  BX[1], BY[1] = P(x0, y0, z0); BX[2], BY[2] = P(x1, y0, z0)
  BX[3], BY[3] = P(x1, y0, z1); BX[4], BY[4] = P(x0, y0, z1)
  BX[5], BY[5] = P(x0, y1, z0); BX[6], BY[6] = P(x1, y1, z0)
  BX[7], BY[7] = P(x1, y1, z1); BX[8], BY[8] = P(x0, y1, z1)
  for f = 1, 6 do
    local F = FACES[f]
    local nx, ny, nz = F[5], F[6], F[7]
    local wx, wz = nx * cyw + nz * syw, -nx * syw + nz * cyw
    BV[f] = (wz * CP + ny * SP) > 0.001 and (wx * LX + ny * LY + wz * LZ) or false
  end
  if opt.halo then                     -- 흰 테두리: 보이는 면을 3 px 키워 먼저 흰색으로
    for f = 1, 6 do
      if BV[f] then
        local F = FACES[f]
        local cx = (BX[F[1]] + BX[F[2]] + BX[F[3]] + BX[F[4]]) / 4
        local cy = (BY[F[1]] + BY[F[2]] + BY[F[3]] + BY[F[4]]) / 4
        -- 가로 · 세로로 따로 키운다 (납작한 윗면도 위아래 테두리가 생기게)
        local g = opt.halo
        for k = 1, 4 do
          local x, y = BX[F[k]], BY[F[k]]
          q4[2 * k - 1] = x + (x < cx and -g or g)
          q4[2 * k] = y + (y < cy and -g or g)
        end
        poly(q4, 0, true)
      end
    end
  end
  for f = 1, 6 do
    local b = BV[f]
    if b then
      local F = FACES[f]
      local lv = max(opt.min or 3, min(16, 16 - floor(b * 13 + 0.5) + (opt.dark or 0)))
      -- 디더 약하게: 가운데 회색 (체크 무늬) 은 쓰지 않고 거의 흰 · 거의 검정 · 검정 셋으로
      lv = lv <= 8 and 3 or (lv <= 13 and 13 or 16)
      -- 옆 · 뒤 · 위 (2 ~ 5) 는 방향과 상관없이 같은 무늬 (빛 쪽만 밝으면 왼 · 오른쪽이 달라 보여서)
      if f >= 2 and f <= 5 and opt.side then lv = opt.side end   -- 윗면 (5) 도 같게
      if f == 1 and opt.face1 then lv = opt.face1 end
      q4[1], q4[2], q4[3], q4[4] = BX[F[1]], BY[F[1]], BX[F[2]], BY[F[2]]
      q4[5], q4[6], q4[7], q4[8] = BX[F[3]], BY[F[3]], BX[F[4]], BY[F[4]]
      poly(q4, GR[lv], true)
      poly(q4, 1)
    end
  end
end

-- 앞면 위의 점 (u, v = -1 ~ 1)
local HW, HH = 56, 56
local FZ = 0                           -- 앞면에서 튀어나온 높이 (로고 층)
local function fp(u, v)
  local x, y = P(u * HW, HH + v * HH, HW + FZ)
  return x, y
end

local FC = 0                               -- 얼굴 무늬 색 (흰색)
local FEDGE = 1                            -- 얼굴 무늬 테두리
local fpoly = {}
local function face_circle(cu, cv, r, n, half, col, edge)   -- 앞면 위 원 (반지름 r 은 HW 비율), half = 위 반원만
  local k = 0
  for i = 0, n do
    local a = half and math.pi * i / n or 2 * math.pi * i / n
    if half or i < n then
      fpoly[k + 1], fpoly[k + 2] = fp(cu + cos(a) * r, cv + sin(a) * r * HW / HH)
      k = k + 2
    end
  end
  for i = k + 1, #fpoly do fpoly[i] = nil end
  poly(fpoly, col, true)
  if edge then poly(fpoly, edge) end
end

local function face_quad(u0, v0, u1, v1, col, edge)
  q4[1], q4[2] = fp(u0, v0); q4[3], q4[4] = fp(u1, v0)
  q4[5], q4[6] = fp(u1, v1); q4[7], q4[8] = fp(u0, v1)
  poly(q4, col, true)
  if edge then poly(q4, edge) end
end

local ep = {}
local function ellipse(cx, cy, rx, ry, col)
  for i = 0, 15 do
    local a = i * math.pi / 8
    ep[2 * i + 1], ep[2 * i + 2] = cx + cos(a) * rx, cy + sin(a) * ry
  end
  poly(ep, col, true)
end

local ANT = {                         -- 뿔 (밑동 0,0 에서, x − = 바깥, y − = 위)
  { 0, 0, -14, -12 }, { -14, -12, -22, -28 }, { -22, -28, -22, -42 },
  { -14, -12, -30, -14 }, { -30, -14, -36, -22 },
  { -19, -22, -8, -33 }, { -22, -33, -35, -39 },
}

local function antler(side, bx, by, wig)
  local c, s = cos(wig * side), sin(wig * side)
  for pass = 1, 2 do
    local h = pass == 1 and 4.5 or 2.6
    local col = pass == 1 and 1 or 0
    for i = 1, #ANT do
      local q = ANT[i]
      local ox0, oy0, ox1, oy1 = -side * q[1], -q[2], -side * q[3], -q[4]
      local ax0, ay0 = ox0 * c - oy0 * s, ox0 * s + oy0 * c
      local ax1, ay1 = ox1 * c - oy1 * s, ox1 * s + oy1 * c
      local sx0, sy0 = P(bx + ax0, by + ay0, 0)
      local sx1, sy1 = P(bx + ax1, by + ay1, 0)
      seg(sx0, sy0, sx1, sy1, h, col)
    end
  end
end

local function draw_shadow()
  local w = S * (1 + m.sq) * max(0.35, 0.95 - m.h / 260) * (0.75 + 0.25 * max(abs(cyw), abs(syw)) * 1.41)
  ellipse(m.x, GY - 1, w / 2, 6, SHADOW)
end

local LEGOPT = { min = 12, dark = 4, side = 16, face1 = 16 }
-- 몸 다섯 면 (앞 · 옆 · 뒤 · 위) 모두 같은 점 무늬 BODY_LV, 얼굴은 흰 무늬 + 검은 테두리 (밝은 무늬 위에서도 보이게)
local BODY_LV = 4
local FACE_LV = 8                          -- 얼굴판 (앞면) 은 조금 더 어둡게
local BODYOPT = { halo = 3, min = 4, face1 = FACE_LV, side = BODY_LV }

local function leg(lx, fy)            -- 기둥 + 납작한 발판
  -- 다리는 몸 밑 가운데 (앞뒤로도 가운데), 발판은 앞뒤로 같은 길이. 발판 위에 기둥이 서 있어 발판을 먼저
  box(lx - 9, lx + 9, fy, fy + 5, -15, 15, LEGOPT)
  box(lx - 5, lx + 5, fy + 4, 2, -5, 5, LEGOPT)
end

local function tube(ax, ay, tx, ty)   -- 모자 끝: 줄어드는 원들로 접혀 내려옴 + 방울
  for pass = 1, 2 do
    local g, col = pass == 1 and 2 or 0, pass == 1 and 0 or 1
    for i = 0, 6 do
      local u = i / 6
      local px, py = P(ax + (tx - ax) * u, ay + (ty - ay) * u + sin(u * math.pi) * 10, 0)
      circ(floor(px), floor(py), floor(12 - 6 * u) + g, col, true)
    end
  end
  local px, py = P(tx, ty, 0)
  circ(floor(px), floor(py), 11, 1, true)
  circ(floor(px), floor(py), 9, 0, true)
end

local LOGO_Z, LOGO_STEPS = 6, 2        -- 로고가 튀어나온 높이 (px) · 옆벽 겹 수

local function draw_logo(col, edge, top)
  local happy = m.air or m.wave > 0
  for side = -1, 1, 2 do
    local eu, ev = side * 0.42, 0.44
    if happy then
      local x0, y0 = fp(eu - 0.19, ev - 0.08)
      local x1, y1 = fp(eu, ev + 0.12)
      local x2, y2 = fp(eu + 0.19, ev - 0.08)
      if edge then seg(x0, y0, x1, y1, 4.4, edge); seg(x1, y1, x2, y2, 4.4, edge) end
      seg(x0, y0, x1, y1, 3.2, col); seg(x1, y1, x2, y2, 3.2, col)
    elseif m.blink > 0 then
      face_quad(eu - 0.19, ev + 0.04, eu + 0.19, ev - 0.04, col, edge)
    else
      face_circle(eu, ev, 0.19, 10, false, col, edge)
    end
  end
  face_quad(-0.66, 0.06, 0.66, -0.18, col, edge)
  for side = -1, 1, 2 do face_circle(side * 0.42, -0.66, 0.22, 8, true, col, edge) end
end

local function draw_molly()
  local sx, sy = 1 + m.sq, 1 - m.sq
  local walking = not m.air and abs(m.vx) > 0.3
  local bob = walking and abs(sin(m.phase)) * 4 or 0
  local W, H = S * sx, S * sy
  HW, HH = W / 2, H / 2
  cyw, syw = cos(m.yaw), sin(m.yaw)
  local lift = LEG + m.h + bob
  OX, OY = m.x, GY - lift * CP

  -- 다리 (먼 쪽 먼저)
  local l1, l2 = -W * 0.22, W * 0.22
  if depth_of(l1, 0, 0) > depth_of(l2, 0, 0) then l1, l2 = l2, l1 end
  for i = 1, 2 do
    local lx = i == 1 and l1 or l2
    local fy
    if m.air then fy = -LEG - 2
    else
      local up = walking and max(0, sin(m.phase) * (lx < 0 and -1 or 1)) * 7 or 0
      fy = -lift + up
    end
    leg(lx, fy)
  end

  -- 몸
  box(-HW, HW, 0, H, -HW, HW, BODYOPT)
  local front = BV[1]
  -- 산타 옷 흰 단 (옆 네 면 아래 10 %)
  for f = 1, 4 do
    if BV[f] then
      local F = FACES[f]
      local ax, ay, bx2, by2 = BX[F[1]], BY[F[1]], BX[F[2]], BY[F[2]]
      q4[1], q4[2], q4[3], q4[4] = ax, ay, bx2, by2
      q4[5], q4[6] = bx2 + (BX[F[3]] - bx2) * 0.1, by2 + (BY[F[3]] - by2) * 0.1
      q4[7], q4[8] = ax + (BX[F[4]] - ax) * 0.1, ay + (BY[F[4]] - ay) * 0.1
      poly(q4, 0, true)
      poly(q4, 1)
    end
  end

  -- 얼굴 (몰리 로고): 앞면에서 LOGO_Z 만큼 튀어나온 판. 아래층부터 검정으로 몇 겹 (옆벽) 쌓고 맨 위를 흰색으로
  if front then
    for k = 0, LOGO_STEPS do
      local top = k == LOGO_STEPS
      FZ = LOGO_Z * k / LOGO_STEPS
      draw_logo(top and FC or 1, top and FEDGE or nil, top)
    end
    FZ = 0
    face_quad(-0.14, -0.86, 0.14, -1.06, 0, 1)   -- 버클
  end

  -- 모자 · 뿔
  local rb = W * 0.31
  local b1x, b1y = P(0, H + 1, 0)
  local b2x, b2y = P(0, H + 12, 0)
  local ry = rb * SP
  local ax, ay = 4 + m.hat * 7, H + 12 + 40 * sy           -- 원뿔 꼭대기 (몸 좌표)
  local tx, ty = ax + 32 + m.hat * 18, ay - 20 + abs(m.hat) * 8
  local apx, apy = P(ax, ay, 0)
  local tip_back = depth_of(tx, ty, 0) < depth_of(ax, ay, 0) - 2
  local wig = m.wave > 0 and sin(m.wave * 0.7) * 0.35 or sin(t * 0.05) * 0.03
  local far_l = depth_of(-1, 0, 0) <= 0.01                  -- 왼쪽 뿔이 멀다

  if far_l or depth_of(-1, 0, 0) == 0 then antler(-1, -(rb + 1), H + 7, wig) end
  if not far_l or depth_of(1, 0, 0) == 0 then antler(1, rb + 1, H + 7, wig) end
  if tip_back then tube(ax, ay, tx, ty) end
  -- 원뿔: 꼭대기에서 밑 타원으로 부채꼴 (흰 테두리 먼저)
  local rc = rb * 0.86
  for pass = 1, 2 do
    local g, col = pass == 1 and 2.5 or 0, pass == 1 and 0 or 1
    for i = 0, 15 do
      local a0, a1 = i * math.pi / 8, (i + 1) * math.pi / 8
      q3[1], q3[2] = apx, apy - g
      q3[3], q3[4] = b2x + cos(a0) * (rc + g), b2y + sin(a0) * (rc * SP + g)
      q3[5], q3[6] = b2x + cos(a1) * (rc + g), b2y + sin(a1) * (rc * SP + g)
      poly(q3, col, true)
    end
  end
  if not tip_back then tube(ax, ay, tx, ty) end
  -- 흰 털 띠 (두 타원 + 사이)
  ellipse(b1x, b1y, rb + 2, ry + 2, 1); ellipse(b2x, b2y, rb + 2, ry + 2, 1)
  rect(floor(b2x - rb - 2), floor(b2y), floor(2 * rb + 5), floor(b1y - b2y) + 1, 1, true)
  ellipse(b1x, b1y, rb, ry, 0); ellipse(b2x, b2y, rb, ry, 0)
  rect(floor(b2x - rb), floor(b2y), floor(2 * rb + 1), floor(b1y - b2y) + 1, 0, true)
  -- 가까운 뿔
  if depth_of(-1, 0, 0) > 0.01 then antler(-1, -(rb + 1), H + 7, wig) end
  if depth_of(1, 0, 0) > 0.01 then antler(1, rb + 1, H + 7, wig) end
end

-- 선물 · 말풍선 · 글 -------------------------------------------------------

local function draw_gift(p)
  local x, y, w, h = floor(p.x - p.w / 2), floor(p.y - p.h), p.w, p.h
  rect(x, y, w, h, p.dark and 1 or SIDE, true)
  rect(x, y, w, h, 1)
  local cx = floor(p.x)
  rect(cx - 2, y, 4, h, 0, true)
  rect(x, y + floor(h / 2) - 2, w, 4, 0, true)
  circ(cx - 5, y - 3, 4, 0, true); circ(cx - 5, y - 3, 4, 1)
  circ(cx + 5, y - 3, 4, 0, true); circ(cx + 5, y - 3, 4, 1)
end

local TITLE = "MERRY CHRISTMAS"
local TOPT = { font = "neodgm", scale = 2, c = 0, outline = 1 }
local SOPT = { font = "neodgm", c = 0 }
local BOPT = { font = "galmuri11b", c = 1 }
local HOPT = { font = "galmuri11b", c = 1 }
local tx_pos = {}

local function draw_title()
  if #tx_pos == 0 then
    local tw = text_width(TITLE, TOPT)
    local x = (400 - tw) // 2
    for i = 1, #TITLE do
      tx_pos[i] = x + text_width(TITLE:sub(1, i - 1), TOPT)
    end
  end
  local n = min(#TITLE, title_n)
  for i = 1, n do
    local ch = TITLE:sub(i, i)
    if ch ~= " " then
      local y = 14 + floor(sin(t * 0.12 - i * 0.55) * 3)
      text(tx_pos[i], y, ch, TOPT)
    end
  end
  if title_n > #TITLE + 6 then
    local s = "즐거운 성탄절 보내세요"
    local w, h = text_width(s, SOPT)
    local x = (400 - w) // 2
    rect(x - 10, 50, w + 20, h + 6, 1, true)
    text(x, 53, s, SOPT)
  end
end

local function draw_bubble()
  if not bubble then return end
  local tw, th = text_width(bubble, BOPT)
  local bw, bh = tw + 20, th + 12
  local hx = m.x
  local by = floor(GY - LEG - m.h - S * 0.95)
  local bx
  if m.x < 200 then bx = floor(hx + S / 2 + 18) else bx = floor(hx - S / 2 - 18 - bw) end
  bx = max(4, min(396 - bw, bx))
  local ax = m.x < 200 and bx or bx + bw
  local dir = m.x < 200 and -1 or 1
  tri(ax, by + bh - 14, ax, by + bh - 4, ax + dir * 14, by + bh + 2, 0, 2, 1)
  rect(bx, by, bw, bh, 0, true)
  rect(bx, by, bw, bh, 1)
  rect(bx + 1, by + 1, bw - 2, bh - 2, 1)
  rect(ax - (dir < 0 and 0 or 2), by + bh - 13, 3, 8, 0, true)
  text(bx + 10, by + 6, bubble, BOPT)
end

local function draw_lights()
  local on = (t // floor(fps() * 0.5)) % 2
  for i = 1, #lights do
    local l = lights[i]
    if (i + on) % 2 == 0 then
      circ(l.x, l.y, l.r, 0, true)
    else
      circ(l.x, l.y, l.r, 0)
    end
  end
  -- 큰 나무 별 반짝
  local tr = TREES[1]
  local k = (t % floor(fps() * 1.2))
  if k < 6 then
    local r = 16 + k * 2
    local sx, sy = tr.x, floor(tr.top - 2)
    rect(sx - r, sy, 2 * r + 1, 1, 0, true)
    rect(sx, sy - r, 1, 2 * r + 1, 0, true)
  end
end

function draw()
  screen_load()
  draw_lights()
  draw_title()
  draw_snow(snow_back)
  for i = 1, #gifts do draw_gift(gifts[i]) end
  draw_shadow()
  draw_molly()
  draw_snow(snow_front)
  draw_bubble()
  if not intro then
    local s = "←→ 걷기  A 점프  B 빙글  B+←→ 돌리기  ↑ 선물"
    text((400 - text_width(s, HOPT)) // 2, 280, s, HOPT)
  end
end
