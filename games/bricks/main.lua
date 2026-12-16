-- main.lua — 벽돌 깨기: 아래 판을 좌우로 움직여 공을 튕겨 위의 벽돌을 모두 깬다.
--   ← → 판 옮기기 · A (또는 ↑) 공 쏘기 · START 멈춤
--   터치: 화면을 누른 채 끌면 판이 손가락을 따라간다, 톡 = 공 쏘기
--   기울기: 기기를 기울여도 판이 움직인다
-- 판의 가장자리에 맞을수록 공이 비스듬히 튄다. 공을 놓치면 목숨 하나. 다 깨면 다음 단계 (공이 빨라짐).

local FPS = fps()                    -- 초당 프레임 (cart.json)
local K = 30 / FPS                   -- 프레임마다 움직이는 양의 배율: 값은 30 fps 기준으로 적고 실제 빠르기를 맞춘다
local function fr(n) return math.max(1, math.floor(n / K + 0.5)) end -- 30 fps 기준 프레임 수 → 지금 fps 의 프레임 수

local TOP = 26                       -- 위 상태 줄 아래부터 경기장
local PW, PH, PY = 60, 7, 278        -- 판 폭 · 두께 · 높이
local R = 3                          -- 공 반지름
local BW, BH = 36, 12                -- 벽돌 크기 (간격 2 → 10 칸 = 380 px)
local BX0, BY0 = 11, 44              -- 첫 벽돌 자리

-- 단계 지도: '#' = 한 번, '2' = 두 번 맞아야 깨짐, '.' = 없음
local STAGES = {
  { "2222222222", "##########", "##########", "##########", "##########", "##########" },
  { "2.2.2.2.2.", "##########", ".########.", "..######..", "...####...", "....##...." },
  { "2222222222", "#........#", "#.222222.#", "#.#....#.#", "#.######.#", "##########" },
}
local SHADE = { 16, 14, 12, 10, 8, 6 } -- 줄마다 회색

local mode = "title"                 -- title · play · pause · clear · over
local bricks, left, px, ball, stuck
local lives, score, stage, best = 3, 0, 1, 0
local wait = 0

function init()
  best = save.get("best", 0)
end

local function speed()
  return math.min(6, 3.5 + (stage - 1) * 0.5) * K
end

local function build()
  bricks, left = {}, 0
  local map = STAGES[(stage - 1) % #STAGES + 1]
  for r, row in ipairs(map) do
    for c = 1, #row do
      local ch = row:sub(c, c)
      if ch ~= "." then
        local hp = ch == "2" and 2 or 1
        bricks[#bricks + 1] = { x = BX0 + (c - 1) * (BW + 2), y = BY0 + (r - 1) * (BH + 2), hp = hp, row = r }
        left = left + 1
      end
    end
  end
end

local function serve()
  stuck = true
  ball = { x = px + PW / 2, y = PY - R - 1, vx = 0, vy = 0 }
end

function start()
  lives, score, stage = 3, 0, 1
  px = (400 - PW) // 2
  build()
  serve()
  mode = "play"
end

local function launch()
  stuck = false
  local s = speed()
  ball.vx, ball.vy = s * 0.5, -s * 0.866 -- 60° 위로
  snd.tone(880, 30, { wave = "square", vol = 0.2 })
end

-- 공 상자에 닿은 벽돌 (없으면 nil)
local function hit_brick()
  for _, b in ipairs(bricks) do
    if b.hp > 0 and ball.x + R > b.x and ball.x - R < b.x + BW and ball.y + R > b.y and ball.y - R < b.y + BH then
      return b
    end
  end
end

local function knock(b)
  b.hp = b.hp - 1
  if b.hp == 0 then
    left = left - 1
    score = score + (b.row == 1 and 20 or 10)
    snd.tone(300 + (7 - b.row) * 80, 40, { wave = "square", vol = 0.25 })
    vibrate(20, 0.4)
  else
    snd.tone(200, 40, { wave = "tri", vol = 0.4 })
  end
end

local function game_over()
  mode = "over"
  if score > best then
    best = score
    save.set("best", best)
  end
  snd.play("E4 C4 A3:300", { wave = "saw", vol = 0.4 })
  ui.run(function()
    ui.wait(fr(30))
    if ui.menu({ "다시 하기", "처음으로" }, { cancel = false }) == 1 then start() else mode = "title" end
  end)
end

local function move_ball()
  local s = math.max(math.abs(ball.vx), math.abs(ball.vy))
  local n = math.ceil(s / 2)          -- 잘게 나눠 움직여 벽돌을 뚫고 지나가지 않게
  for _ = 1, n do
    -- 가로
    ball.x = ball.x + ball.vx / n
    if ball.x - R < 0 then ball.x, ball.vx = R, math.abs(ball.vx) end
    if ball.x + R > 399 then ball.x, ball.vx = 399 - R, -math.abs(ball.vx) end
    local b = hit_brick()
    if b then
      ball.x = ball.x - ball.vx / n
      ball.vx = -ball.vx
      knock(b)
    end
    -- 세로
    ball.y = ball.y + ball.vy / n
    if ball.y - R < TOP then ball.y, ball.vy = TOP + R, math.abs(ball.vy) end
    b = hit_brick()
    if b then
      ball.y = ball.y - ball.vy / n
      ball.vy = -ball.vy
      knock(b)
    end
    -- 판: 가운데에서 먼 곳에 맞을수록 비스듬히 (최대 60°)
    if ball.vy > 0 and ball.y + R >= PY and ball.y + R <= PY + PH + 4
        and ball.x >= px - R and ball.x <= px + PW + R then
      local rel = math.max(-1, math.min(1, (ball.x - (px + PW / 2)) / (PW / 2)))
      local a = rel * math.rad(60) + (rnd() - 0.5) * math.rad(6) -- 조금 흔들어 같은 길만 돌지 않게
      local sp = speed()
      ball.vx, ball.vy = sp * math.sin(a), -sp * math.cos(a)
      ball.y = PY - R
      snd.tone(520, 25, { wave = "tri", vol = 0.3 })
      vibrate(15, 0.3)
    end
    if ball.y - R > 300 then
      lives = lives - 1
      vibrate({ 120, 60, 120 })
      snd.play("C4 G3:200", { wave = "saw", vol = 0.4 })
      if lives == 0 then game_over() else serve() end
      return
    end
    if left == 0 then
      mode, wait = "clear", fr(60)
      vibrate({ 60, 40, 60, 40, 200 })
      snd.play("C5 E5 G5 C6:300", { len = 80 })
      return
    end
  end
end

function update()
  if mode == "title" then
    if btnp("a") or btnp("start") or touchp() then start() end
    return
  end
  if mode == "pause" then
    if btnp("start") or touchp() then mode = "play" end
    return
  end
  if mode == "clear" then
    wait = wait - 1
    if wait <= 0 then
      stage = stage + 1
      build()
      serve()
      mode = "play"
    end
    return
  end
  if mode ~= "play" then return end
  if btnp("start") then
    mode = "pause"
    return
  end

  -- 판 옮기기: 방향키 · 터치 (손가락을 따라감) · 기울기
  local dx = ((btn("right") and 1 or 0) - (btn("left") and 1 or 0)) * 7 * K
  local gx = tilt()
  if math.abs(gx) > 0.05 then dx = dx + gx * 14 * K end
  px = px + dx
  local tx = touch()
  if tx then px = tx - PW / 2 end
  px = math.max(0, math.min(400 - PW, px))

  if stuck then
    ball.x = px + PW / 2
    if btnp("a") or btnp("up") or touchp() then launch() end
    return
  end
  move_ball()
end

-- 그리기 ---------------------------------------------------------------

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

local function draw_field()
  text(10, 6, "점수 " .. score)
  center(6, "단계 " .. stage)
  local h = string.rep("♥", lives)
  text(390 - text_width(h), 6, h)
  line(0, TOP - 1, 399, TOP - 1, 1)
  for _, b in ipairs(bricks) do
    if b.hp > 0 then
      if b.hp == 2 then
        rect(b.x, b.y, BW, BH, 1, true)
        rect(b.x + 3, b.y + 3, BW - 6, BH - 6, 0)
      else
        rect(b.x, b.y, BW, BH, gray(SHADE[b.row]), true)
        rect(b.x, b.y, BW, BH, 1)
      end
    end
  end
  rect(px, PY, PW, PH, 1, true)
  line(px + 2, PY + 1, px + PW - 3, PY + 1, 0)
  circ(ball.x, ball.y, R, 1, true)
end

function draw()
  cls(0)
  if mode == "title" then
    center(50, "벽돌 깨기", { scale = 2 })
    for c = 0, 7 do rect(80 + c * 30, 110, 28, 10, gray(SHADE[c % 6 + 1]), true) end
    circ(200, 150, 4, 1, true)
    rect(170, 176, 60, 7, 1, true)
    center(200, "판을 움직여 공을 튕겨 벽돌을 깬다")
    center(222, "← → · 끌기 · 기울이기 / A · 톡 = 공 쏘기", { font = "galmuri11" })
    if (frame() // 15) % 2 == 0 then center(250, "A 또는 톡 — 시작") end
    if best > 0 then center(276, "최고 점수 " .. best, { font = "galmuri11" }) end
    return
  end
  draw_field()
  if stuck and mode == "play" then center(200, "A 또는 톡 — 공 쏘기", { font = "galmuri11" }) end
  if mode == "pause" then
    rect(140, 150, 120, 36, 0, true)
    rect(140, 150, 120, 36, 1)
    center(160, "멈춤")
  elseif mode == "clear" then
    rect(110, 150, 180, 40, 0, true)
    rect(110, 150, 180, 40, 1)
    center(162, "단계 " .. stage .. " 깼다!")
  elseif mode == "over" then
    rect(120, 140, 160, 50, 0, true)
    rect(120, 140, 160, 50, 1)
    center(148, "끝!")
    center(168, "점수 " .. score, { font = "galmuri11" })
  end
end
