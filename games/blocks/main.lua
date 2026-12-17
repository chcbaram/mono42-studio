-- main.lua — 블록 쌓기: 떨어지는 블록을 옮기고 돌려 가로줄을 채우면 그 줄이 지워진다.
--   ← → 옮기기 (누르고 있으면 계속) · ↓ 빨리 내리기
--   B 돌리기 (오른쪽) · ↑ 거꾸로 돌리기 · A 바로 떨어뜨리기 · START 멈춤
--   터치: 판 왼쪽 = 왼쪽으로, 판 오른쪽 = 오른쪽으로, 판 위 = 돌리기
-- 줄을 많이 지울수록 단계가 오르고 빨리 떨어진다. 위까지 쌓이면 끝.

local FPS = fps()                    -- 초당 프레임 (cart.json)
local function fr(n) return math.max(1, math.floor(n * FPS / 30 + 0.5)) end -- 30 fps 기준 프레임 수 → 지금 fps 의 프레임 수
local W, H, C = 10, 20, 14           -- 판 칸 수, 칸 크기 (px)
local BX, BY = 130, 10               -- 판 왼쪽 위 (화면 px)

-- 블록 일곱 가지: 칸 자리 (0부터) 와 돌리는 틀 크기 n
local PIECES = {
  { n = 4, cells = { { 0, 1 }, { 1, 1 }, { 2, 1 }, { 3, 1 } } }, -- 막대
  { n = 2, cells = { { 0, 0 }, { 1, 0 }, { 0, 1 }, { 1, 1 } } }, -- 네모
  { n = 3, cells = { { 1, 0 }, { 0, 1 }, { 1, 1 }, { 2, 1 } } }, -- ㅗ
  { n = 3, cells = { { 1, 0 }, { 2, 0 }, { 0, 1 }, { 1, 1 } } }, -- 오른 계단
  { n = 3, cells = { { 0, 0 }, { 1, 0 }, { 1, 1 }, { 2, 1 } } }, -- 왼 계단
  { n = 3, cells = { { 0, 0 }, { 0, 1 }, { 1, 1 }, { 2, 1 } } }, -- ㄴ
  { n = 3, cells = { { 2, 0 }, { 0, 1 }, { 1, 1 }, { 2, 1 } } }, -- 거꾸로 ㄴ
}
local SHADE = { 16, 12, 9, 16, 12, 9, 6 } -- 블록마다 회색 (1비트 화면이라 무늬로 구분)

-- 돌린 모양 넷을 미리 만든다: (x, y) → (n-1-y, x)
local ROT = {}
for k, p in ipairs(PIECES) do
  ROT[k] = {}
  local cells = p.cells
  for r = 1, 4 do
    ROT[k][r] = cells
    local nc = {}
    for i, c in ipairs(cells) do nc[i] = { p.n - 1 - c[2], c[1] } end
    cells = nc
  end
end

local mode = "title"                 -- title · play · pause · over
local board, cur, nxt, bag
local score, lines, level, best = 0, 0, 1, 0
local fall_t, hold = 0, {}
local clearing, clear_t = nil, 0

function init()
  best = save.get("best", 0)
end

local function next_kind()
  if not bag or #bag == 0 then        -- 일곱 개를 섞어 한 봉지씩 (같은 블록만 계속 나오지 않게)
    bag = { 1, 2, 3, 4, 5, 6, 7 }
    for i = 7, 2, -1 do
      local j = rnd(i) + 1
      bag[i], bag[j] = bag[j], bag[i]
    end
  end
  return table.remove(bag)
end

local function fits(k, r, px, py)
  for _, c in ipairs(ROT[k][r]) do
    local x, y = px + c[1], py + c[2]
    if x < 1 or x > W or y > H then return false end
    if y >= 1 and board[y][x] ~= 0 then return false end
  end
  return true
end

local function spawn()
  cur = { k = nxt, r = 1, x = 4, y = 1 }
  nxt = next_kind()
  fall_t = 0
  if not fits(cur.k, cur.r, cur.x, cur.y) then
    mode = "over"
    if score > best then
      best = score
      save.set("best", best)
    end
    vibrate(400)
    snd.play("G4 E4 C4:300", { wave = "saw", vol = 0.4 })
    ui.run(function()
      ui.wait(fr(30))
      if ui.menu({ "다시 하기", "처음으로" }, { cancel = false }) == 1 then start() else mode = "title" end
    end)
  end
end

function start()
  board = {}
  for y = 1, H do
    board[y] = {}
    for x = 1, W do board[y][x] = 0 end
  end
  for _ = 1, frame() % 13 do rnd() end -- 판마다 블록 순서가 달라지게
  bag = nil
  score, lines, level = 0, 0, 1
  clearing, hold = nil, {}
  mode = "play"
  nxt = next_kind()
  spawn()
end

local function try_move(dx, dy)
  if fits(cur.k, cur.r, cur.x + dx, cur.y + dy) then
    cur.x, cur.y = cur.x + dx, cur.y + dy
    return true
  end
  return false
end

local function rotate(dir)
  local r = (cur.r - 1 + dir) % 4 + 1
  for _, dx in ipairs({ 0, -1, 1, -2, 2 }) do -- 벽 · 블록에 막히면 옆으로 밀어 본다
    if fits(cur.k, r, cur.x + dx, cur.y) then
      cur.r, cur.x = r, cur.x + dx
      snd.tone(700, 20, { wave = "square", vol = 0.15 })
      return
    end
  end
end

local function lock()
  for _, c in ipairs(ROT[cur.k][cur.r]) do
    local y = cur.y + c[2]
    if y >= 1 then board[y][cur.x + c[1]] = cur.k end
  end
  local full = {}
  for y = 1, H do
    local n = 0
    for x = 1, W do if board[y][x] ~= 0 then n = n + 1 end end
    if n == W then full[#full + 1] = y end
  end
  cur = nil
  if #full == 0 then
    snd.tone(160, 40, { wave = "tri", vol = 0.4 })
    spawn()
    return
  end
  clearing, clear_t = full, fr(12)
  score = score + ({ 100, 300, 500, 800 })[#full] * level
  lines = lines + #full
  level = 1 + lines // 10
  if #full == 4 then
    snd.play("C5 E5 G5 C6:200", { len = 60 })
    vibrate({ 80, 40, 80, 40, 160 })
  else
    snd.play(({ "E5:80", "E5 G5", "E5 G5 B5" })[#full], { len = 60 })
    vibrate(40 * #full, 0.6)
  end
end

local function remove_rows()
  local gone = {}
  for _, y in ipairs(clearing) do gone[y] = true end
  local rows = {}
  for y = H, 1, -1 do
    if not gone[y] then rows[#rows + 1] = board[y] end
  end
  for y = H, 1, -1 do
    local row = rows[H - y + 1]
    if not row then
      row = {}
      for x = 1, W do row[x] = 0 end
    end
    board[y] = row
  end
  clearing = nil
end

-- 누르고 있으면 8 프레임 뒤부터 2 프레임마다 다시
local function rep(k)
  if btnp(k) then
    hold[k] = 0
    return true
  end
  if btn(k) then
    hold[k] = (hold[k] or 0) + 1
    return hold[k] > 8 and hold[k] % 2 == 0
  end
  return false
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
  if mode ~= "play" then return end

  if clearing then
    clear_t = clear_t - 1
    if clear_t <= 0 then
      remove_rows()
      spawn()
    end
    return
  end
  if btnp("start") then
    mode = "pause"
    return
  end

  if rep("left") then try_move(-1, 0) end
  if rep("right") then try_move(1, 0) end
  if btnp("b") then rotate(1) end
  if btnp("up") then rotate(-1) end
  local tx, ty = touchp()
  if tx then
    if tx < BX then try_move(-1, 0)
    elseif tx >= BX + W * C then try_move(1, 0)
    else rotate(1) end
  end
  if btnp("a") then                  -- 바로 떨어뜨리기
    while try_move(0, 1) do score = score + 2 end
    vibrate(30, 0.5)
    lock()
    return
  end

  fall_t = fall_t + 1
  local soft = btn("down")
  local every = soft and 2 or fr(math.max(3, 30 - (level - 1) * 3))
  if fall_t >= every then
    fall_t = 0
    if try_move(0, 1) then
      if soft then score = score + 1 end
    else
      lock()
    end
  end
end

-- 그리기 ---------------------------------------------------------------

local function cell(x, y, k)
  rect(x, y, C - 1, C - 1, 1)
  rect(x + 1, y + 1, C - 3, C - 3, gray(SHADE[k]), true)
  if k >= 4 then rect(x + 4, y + 4, C - 9, C - 9, 0, true) end -- 속을 비워 다른 무늬로
end

local function piece(k, r, px, py)   -- 화면 px 자리에 블록 하나
  for _, c in ipairs(ROT[k][r]) do cell(px + c[1] * C, py + c[2] * C, k) end
end

local function center(x0, w, y, s, opt)
  text(x0 + (w - text_width(s, opt)) // 2, y, s, opt)
end

local function draw_board()
  rect(BX - 2, BY - 2, W * C + 3, H * C + 3, 1)
  for y = 1, H do
    for x = 1, W do
      local k = board[y][x]
      if k ~= 0 then cell(BX + (x - 1) * C, BY + (y - 1) * C, k) end
    end
  end
  if clearing and (clear_t // 2) % 2 == 0 then
    for _, y in ipairs(clearing) do rect(BX, BY + (y - 1) * C, W * C - 1, C - 1, 1, true) end
  end
  if cur then
    local gy = cur.y                  -- 떨어질 자리를 옅게
    while fits(cur.k, cur.r, cur.x, gy + 1) do gy = gy + 1 end
    for _, c in ipairs(ROT[cur.k][cur.r]) do
      local y = gy + c[2]
      if y >= 1 then rect(BX + (cur.x + c[1] - 1) * C, BY + (y - 1) * C, C - 1, C - 1, gray(6)) end
    end
    for _, c in ipairs(ROT[cur.k][cur.r]) do
      local y = cur.y + c[2]
      if y >= 1 then cell(BX + (cur.x + c[1] - 1) * C, BY + (y - 1) * C, cur.k) end
    end
  end
end

local function draw_side()
  local small = { font = "galmuri11" }
  text(12, 14, "블록 쌓기")
  local rows = { { "점수", score }, { "줄", lines }, { "단계", level }, { "최고", best } }
  for i, r in ipairs(rows) do
    local y = 50 + (i - 1) * 40
    text(12, y, r[1], small)
    text(12, y + 17, tostring(r[2]))
  end
  local rx = BX + W * C + 14
  text(rx, 14, "다음")
  rect(rx, 36, 4 * C + 8, 3 * C + 8, 1)
  local p = PIECES[nxt]
  piece(nxt, 1, rx + 4 + (4 - p.n) * C // 2, 40 + (p.n == 4 and 0 or C // 2))
  local f = { font = "galmuri9" }
  local help = { "← → 옮기기", "↓ 빨리", "B 돌리기", "↑ 거꾸로 돌리기", "A 바로 떨어짐", "START 멈춤" }
  for i, s in ipairs(help) do text(rx, 140 + (i - 1) * 16, s, f) end
end

function draw()
  cls(0)
  if mode == "title" then
    center(0, 400, 60, "블록 쌓기", { scale = 2 })
    for k = 1, 7 do piece(k, 1, 30 + (k - 1) * 50, 120) end
    center(0, 400, 180, "가로줄을 채우면 지워진다")
    center(0, 400, 204, "← → 옮기기 · B 돌리기 · A 바로 떨어짐", { font = "galmuri11" })
    if (frame() // 15) % 2 == 0 then center(0, 400, 240, "A 또는 톡 — 시작") end
    if best > 0 then center(0, 400, 270, "최고 점수 " .. best, { font = "galmuri11" }) end
    return
  end
  draw_board()
  draw_side()
  if mode == "pause" then
    rect(BX + 10, 120, W * C - 20, 40, 0, true)
    rect(BX + 10, 120, W * C - 20, 40, 1)
    center(BX, W * C, 132, "멈춤")
  elseif mode == "over" then
    rect(BX + 4, 100, W * C - 8, 50, 0, true)
    rect(BX + 4, 100, W * C - 8, 50, 1)
    center(BX, W * C, 108, "끝!")
    center(BX, W * C, 128, "점수 " .. score, { font = "galmuri11" })
  end
end
