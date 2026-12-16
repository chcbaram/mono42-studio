-- main.lua — 공 굴리기: 기울기 · 진동 API 예제.
--   tilt() → x, y, z   기울기 (g). 놓은 판 = 0, 0, 1. x + = 오른쪽이 내려감, y + = 아래(사람 쪽)가 내려감
--   vibrate(ms, [세기 0~1])          진동 ms 동안
--   vibrate({켬, 끔, 켬, …}, [세기])  진동 무늬 (ms)
-- 기기를 기울여 공을 굴려 별 다섯 개를 모은다. 구멍에 빠지면 처음 자리로. 방향키로도 기울일 수 있다.
-- Studio 에서는 STATS 의 TILT 패드를 끌어 기울인다.

local FPS = fps()                    -- 초당 프레임 (cart.json)
local K = 30 / FPS                   -- 프레임마다 움직이는 양의 배율: 값은 30 fps 기준으로 적고 실제 빠르기를 맞춘다
local function fr(n) return math.max(1, math.floor(n / K + 0.5)) end -- 30 fps 기준 프레임 수 → 지금 fps 의 프레임 수

local TOP = 30                       -- 위 상태 줄 아래부터 판
local R = 7                          -- 공 반지름
local START = { x = 40, y = 60 }
local ACC, DRAG, VMAX = 0.4 * K * K, 0.97 ^ K, 7 * K -- 기울기 1 g 의 가속 · 미끄럼 · 가장 빠르게

local WALLS = {                      -- x, y, w, h
  { 90, TOP, 16, 170 },
  { 200, 110, 16, 190 },
  { 300, TOP, 16, 180 },
}
local HOLES = { { 150, 175 }, { 250, 175 }, { 360, 170 } }
local STARS = { { 40, 262 }, { 150, 70 }, { 255, 262 }, { 355, 60 }, { 355, 262 } }

local mode = "title"                 -- title · play · clear
local ball, got, falls, t, best = nil, {}, 0, 0, nil

function init()
  best = save.get("best_s")          -- 초
  local old = save.get("best")       -- 옛 기록은 30 fps 프레임 수
  if not best and old then best = old / 30 end
end

local function reset_ball()
  ball = { x = START.x, y = START.y, vx = 0, vy = 0 }
end

local function start()
  mode, got, falls, t = "play", {}, 0, 0
  reset_ball()
  snd.play("C5 G5", { len = 60 })
end

-- 공이 벽 · 판 끝에 닿았나 (공을 상자로 봄)
local function blocked(x, y)
  if x - R < 0 or x + R > 399 or y - R < TOP or y + R > 299 then return true end
  for _, w in ipairs(WALLS) do
    if x + R > w[1] and x - R < w[1] + w[3] and y + R > w[2] and y - R < w[2] + w[4] then return true end
  end
  return false
end

-- 세게 부딪힐수록 길고 세게 떤다
local function bump(v)
  local speed = v / K                -- 30 fps 기준 빠르기
  if speed > 1.2 then
    vibrate(20 + math.floor(speed * 10), math.min(1, speed / 6))
    snd.tone(90 + speed * 20, 30, { wave = "tri", vol = 0.3 })
  end
end

local function clear()
  mode = "clear"
  if not best or t / FPS < best then
    best = t / FPS
    save.set("best_s", best)
  end
  vibrate({ 60, 40, 60, 40, 200 })
  snd.play("C5 E5 G5 C6:300")
  ui.run(function()
    ui.wait(fr(20))
    if ui.menu({ "다시 하기", "처음으로" }, { cancel = false }) == 1 then start() else mode = "title" end
  end)
end

function update()
  if mode == "title" then
    if btnp("a") or btnp("start") or touchp() then start() end
    return
  end
  if mode ~= "play" then return end
  t = t + 1

  -- 기울기: 방향키를 누르고 있으면 그쪽으로, 아니면 tilt()
  local gx, gy = tilt()
  local kx = (btn("right") and 1 or 0) - (btn("left") and 1 or 0)
  local ky = (btn("down") and 1 or 0) - (btn("up") and 1 or 0)
  if kx ~= 0 or ky ~= 0 then gx, gy = kx * 0.6, ky * 0.6 end

  ball.vx = (ball.vx + gx * ACC) * DRAG
  ball.vy = (ball.vy + gy * ACC) * DRAG
  local s = math.sqrt(ball.vx * ball.vx + ball.vy * ball.vy)
  if s > VMAX then
    ball.vx, ball.vy = ball.vx * VMAX / s, ball.vy * VMAX / s
  end

  -- 가로 · 세로 따로 움직여 벽에서 튕긴다
  local nx = ball.x + ball.vx
  if blocked(nx, ball.y) then
    bump(math.abs(ball.vx))
    ball.vx = -ball.vx * 0.4
  else
    ball.x = nx
  end
  local ny = ball.y + ball.vy
  if blocked(ball.x, ny) then
    bump(math.abs(ball.vy))
    ball.vy = -ball.vy * 0.4
  else
    ball.y = ny
  end

  for i, st in ipairs(STARS) do
    if not got[i] and math.abs(ball.x - st[1]) < 12 and math.abs(ball.y - st[2]) < 12 then
      got[i] = true
      vibrate(40, 0.6)
      snd.play("E6:40 A6:80")
    end
  end
  for _, h in ipairs(HOLES) do
    local dx, dy = ball.x - h[1], ball.y - h[2]
    if dx * dx + dy * dy < 9 * 9 then
      falls = falls + 1
      vibrate({ 150, 80, 150 })
      snd.play("G4 D4 G3:200", { wave = "saw" })
      reset_ball()
    end
  end
  local n = 0
  for i = 1, #STARS do if got[i] then n = n + 1 end end
  if n == #STARS then clear() end
end

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

local function secs(s)
  return string.format("%.1f", s)
end

local function draw_board()
  local n = 0
  for i = 1, #STARS do if got[i] then n = n + 1 end end
  text(10, 8, "별 " .. n .. "/" .. #STARS)
  center(8, "시간 " .. secs(t / FPS))
  local f = "빠짐 " .. falls
  text(390 - text_width(f), 8, f)
  line(0, TOP - 1, 399, TOP - 1, 1)
  for _, w in ipairs(WALLS) do rect(w[1], w[2], w[3], w[4], gray(12), true) end
  for _, h in ipairs(HOLES) do
    circ(h[1], h[2], 13, gray(6), true)
    circ(h[1], h[2], 10, 1, true)
  end
  for i, st in ipairs(STARS) do
    if not got[i] then text(st[1] - 8, st[2] - 9, "★") end
  end
  circ(ball.x, ball.y, R, 1, true)
  pset(ball.x - 2, ball.y - 3, 0)
  pset(ball.x - 3, ball.y - 2, 0)
end

function draw()
  cls(0)
  if mode == "title" then
    center(50, "공 굴리기", { scale = 2 })
    circ(200, 130, 16, 1, true)
    circ(194, 124, 3, 0, true)
    center(176, "기기를 기울여 공을 굴린다")
    center(200, "별 다섯 개를 모으면 끝 · 방향키도 된다", { font = "galmuri11" })
    if (frame() // 15) % 2 == 0 then center(236, "A 또는 톡 — 시작") end
    if best then center(266, "최고 기록 " .. secs(best) .. " 초", { font = "galmuri11" }) end
    return
  end
  draw_board()
  if mode == "clear" then
    rect(110, 80, 180, 56, 0, true)
    rect(110, 80, 180, 56, 1)
    center(90, "다 모았다!  " .. secs(t / FPS) .. " 초")
    center(112, "최고 " .. secs(best) .. " 초", { font = "galmuri11" })
  end
end
