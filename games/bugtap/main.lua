-- main.lua — 버그 잡기: 터치 API 예제.
--   touch()  → x, y   화면에 닿아 있는 동안 (안 닿았으면 nil)
--   touchp() → x, y   이번 프레임에 막 닿았을 때 한 번 (톡 누르기)
--   touchr() → x, y   이번 프레임에 막 뗐을 때 한 번 (마지막 자리)
-- 구멍에서 버그가 잠깐 나온다. 톡 눌러 잡는다. 방향키로 고르고 A 로 잡아도 된다.
-- 끝나면 ui.menu 가 나온다 — 메뉴 항목도 톡 눌러 고를 수 있다.

local COLS, ROWS = 5, 3
local CW, CH = 72, 72          -- 구멍 칸 크기
local X0, Y0 = 20, 36          -- 첫 칸 자리
local FPS = fps()                    -- 초당 프레임 (cart.json)
local K = 30 / FPS                   -- 프레임마다 움직이는 양의 배율: 값은 30 fps 기준으로 적고 실제 빠르기를 맞춘다
local function fr(n) return math.max(1, math.floor(n / K + 0.5)) end -- 30 fps 기준 프레임 수 → 지금 fps 의 프레임 수
local PLAY = 30 * FPS          -- 30 초

sprite("bug", [[
  ...#......#...
  ....#....#....
  .....####.....
  ...########...
  ..##oo##oo##..
  ..##o#####o#..
  #.##########.#
  .############.
  ..####::####..
  #.###:##:###.#
  .############.
  ..####::####..
  #.##########.#
  ...########...
  ....######....
]])

local mode = "title"           -- title · play · over
local bugs, fx = {}, {}        -- bugs[칸 번호] = { t = 남은 프레임 }, fx = 잡은 · 놓친 표시
local score, left, best, cur, spawn, keys = 0, 0, 0, 8, 0, false

local function cell_xy(i)
  local c, r = (i - 1) % COLS, (i - 1) // COLS
  return X0 + c * CW, Y0 + r * CH
end

local function cell_at(x, y)
  if x < X0 or y < Y0 then return nil end
  local c, r = (x - X0) // CW, (y - Y0) // CH
  if c >= COLS or r >= ROWS then return nil end
  return r * COLS + c + 1
end

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

function init()
  best = save.get("best", 0)
end

local function start()
  mode, score, left, bugs, fx, cur, spawn = "play", 0, PLAY, {}, {}, 8, fr(15)
  snd.play("C5 E5 G5", { len = 60 })
end

-- 칸 i 를 (x, y) 에서 내리쳤다. 버그가 있으면 잡는다.
local function whack(i, x, y)
  if i and bugs[i] then
    bugs[i] = nil
    score = score + 1
    fx[#fx + 1] = { x = x, y = y, t = fr(12), s = "탁!" }
    snd.play("A5:30 E6:60")
  else
    fx[#fx + 1] = { x = x, y = y, t = fr(6), s = "·" }
    snd.tone(120, 40, { wave = "noise", vol = 0.25 })
  end
end

local function finish()
  mode, bugs, fx = "over", {}, {}
  if score > best then
    best = score
    save.set("best", best)
  end
  snd.play("G5 E5 C5:240")
  ui.run(function()
    ui.wait(fr(20))
    if ui.menu({ "다시 하기", "처음으로" }, { cancel = false }) == 1 then start() else mode = "title" end
  end)
end

function update()
  if mode == "title" then
    if touchp() or btnp("a") or btnp("start") then start() end
    return
  end
  if mode ~= "play" then return end

  -- 버그가 나온다: 시간이 갈수록 자주 · 짧게
  left = left - 1
  spawn = spawn - 1
  if spawn <= 0 then
    local i = rnd(COLS * ROWS) + 1
    if not bugs[i] then bugs[i] = { t = fr(18 + rnd(15) + 24 * left // PLAY) } end
    spawn = fr(6 + rnd(8) + 14 * left // PLAY)
  end
  for i, b in pairs(bugs) do
    b.t = b.t - 1
    if b.t <= 0 then bugs[i] = nil end
  end

  -- 터치: 톡 누른 자리의 칸
  local tx, ty = touchp()
  if tx then
    keys = false
    local i = cell_at(tx, ty)
    if i then cur = i end
    whack(i, tx, ty)
  end

  -- 버튼: 방향키로 칸 고르기, A 로 내리치기
  local c = (cur - 1) % COLS
  if btnp("left") and c > 0 then cur, keys = cur - 1, true end
  if btnp("right") and c < COLS - 1 then cur, keys = cur + 1, true end
  if btnp("up") and cur > COLS then cur, keys = cur - COLS, true end
  if btnp("down") and cur <= COLS * (ROWS - 1) then cur, keys = cur + COLS, true end
  if btnp("a") then
    keys = true
    local x, y = cell_xy(cur)
    whack(cur, x + CW // 2, y + CH // 2)
  end

  for i = #fx, 1, -1 do
    fx[i].t = fx[i].t - 1
    if fx[i].t <= 0 then table.remove(fx, i) end
  end
  if left <= 0 then finish() end
end

local function draw_title()
  center(56, "버그 잡기", { scale = 2 })
  spr("bug", 200 - 21, 110, { scale = 3 })
  if (frame() // 15) % 2 == 0 then center(186, "화면을 톡 눌러 시작") end
  center(214, "방향키 + A 로도 할 수 있다", { font = "galmuri11" })
  center(250, "최고 기록  " .. best .. " 마리", { font = "galmuri11" })
end

local function draw_play()
  text(10, 8, "잡은 버그 " .. score)
  local t = "남은 시간 " .. (left + FPS - 1) // FPS
  text(390 - text_width(t), 8, t)
  line(0, 30, 399, 30, 1)
  for i = 1, COLS * ROWS do
    local x, y = cell_xy(i)
    if bugs[i] then spr("bug", x + (CW - 28) // 2, y + CH - 44, { scale = 2 }) end
    rect(x + 8, y + CH - 18, CW - 16, 10, gray(8), true)    -- 구멍 (버그 다리 앞에)
    if keys and i == cur then rect(x + 2, y + 2, CW - 4, CH - 4, 1) end
  end
  for _, f in ipairs(fx) do
    text(f.x - 10, f.y - 24, f.s, { outline = 0 })
  end
  -- 지금 닿아 있는 자리 (손가락 대신 원)
  local x, y = touch()
  if x then circ(x, y, 9, 1) end
  text(10, 278, "버그를 톡! 누르세요", { font = "galmuri11" })
end

function draw()
  cls(0)
  if mode == "title" then
    draw_title()
    return
  end
  draw_play()
  if mode == "over" then
    rect(110, 70, 180, 60, 0, true)
    rect(110, 70, 180, 60, 1)
    center(82, "끝!  " .. score .. " 마리")
    center(104, "최고 " .. best .. " 마리", { font = "galmuri11" })
  end
end
