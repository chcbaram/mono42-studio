-- main.lua — 타이머: 게임이 아닌 앱 예제. 시계 · 포모도로 · 타이머 · 스톱워치 탭 넷.
--   ← → (또는 위 탭 톡) 탭 바꾸기 · A 시작 / 멈춤 · B 처음으로 (스톱워치는 달리는 중 = 구간)
--   ↑ ↓ 멈춰 있을 때 시간 바꾸기 · 아래 단추를 톡해도 된다
-- 포모도로 · 타이머 · 스톱워치는 다른 탭을 보는 동안에도 흐른다. 끝나면 진동 · 소리로 알린다 (아무 키나 톡 = 끄기).
-- 시계는 date() (현지 시각: 기기는 RTC, Studio 는 PC 시각, 창 없이 시험하면 2026-01-01 09:00 고정).
-- 흐르는 시간은 프레임으로 세되 (FPS 프레임 = 1초) date() 의 초와 견줘 맞춘다: 기기 화면은 초당 26.7 장이라 프레임만 세면 1 시간에
-- 약 40 초 늦는다. time() 은 실제 시각이 아니라 연 뒤 지난 시간이다.

local FPS = fps()
local TABS = { "시계", "포모도로", "타이머", "스톱워치" }
local CLOCK, POMO, TIMER, SW = 1, 2, 3, 4
local NT = #TABS
local WEEK = { "일", "월", "화", "수", "목", "금", "토" }
local PHASE = { work = "집중", short = "짧은 쉬기", long = "긴 쉬기" }
local SHORT, LONG = 5, 15            -- 쉬는 시간 (분)
local PRESETS = { 1, 3, 5, 10, 30 }  -- 타이머 바로 고르기 (분)

local tab = 1
local pomo, tm, sw
local work_min, total
local ring, ring_msg = 0, ""         -- 알림 중이면 지난 프레임 수
local hold = {}

local function minutes(m) return m * 60 * FPS end

function init()
  work_min = save.get("work", 25)
  total = save.get("total", 0)
  pomo = { phase = "work", left = minutes(work_min), full = minutes(work_min), running = false, count = 0 }
  local set = minutes(save.get("timer", 3))
  tm = { set = set, left = set, running = false }
  sw = { t = 0, running = false, laps = {} }
end

-- 시간 글 ---------------------------------------------------------------

local function clock(frames, up)     -- up: 남은 시간은 올림 (0:00 이 되는 순간이 끝)
  local s = up and (frames + FPS - 1) // FPS or frames // FPS
  local h, m = s // 3600, s // 60 % 60
  if h > 0 then return string.format("%d:%02d:%02d", h, m, s % 60) end
  return string.format("%02d:%02d", m, s % 60)
end

local function stopwatch(frames)
  return clock(frames) .. "." .. (frames % FPS * 10 // FPS)
end

-- 알림 ------------------------------------------------------------------

local function alarm(msg)
  ring, ring_msg = 1, msg
end

local function phase_set(p)
  pomo.phase = p
  local m = p == "work" and work_min or p == "short" and SHORT or LONG
  pomo.full, pomo.left, pomo.running = minutes(m), minutes(m), false
end

local function pomo_done()
  if pomo.phase == "work" then
    pomo.count = pomo.count + 1
    total = total + 1
    save.set("total", total)
    phase_set(pomo.count % 4 == 0 and "long" or "short")
    alarm("집중 끝! " .. PHASE[pomo.phase] .. " 시간")
  else
    phase_set("work")
    alarm("쉬기 끝! 다시 집중")
  end
end

-- 흐르기: 탭과 상관없이 셋 다 ---------------------------------------------

-- 이번 프레임에 흐른 프레임 수 (보통 1, 늦었으면 2, 빠르면 0)
local lag, last_s = 0, nil           -- 실제 시각보다 늦은 프레임 수 · 앞에서 본 초 (하루 안)
local synced = false                 -- 초가 바뀌는 순간을 한 번 봤나 (거기서부터 잰다)
local function elapsed()
  local d = date()
  if not d then return 1 end
  local s = d.hour * 3600 + d.min * 60 + d.sec
  local ds = last_s and (s - last_s) % 86400 or 0
  last_s = s
  if ds > 5 then                     -- 멈췄다 왔거나 시계를 고쳤다: 여기서부터 다시
    lag, synced = 0, false
  elseif ds > 0 then
    if synced then lag = lag + ds * FPS else lag, synced = 0, true end
  end
  -- 초가 바뀔 때 FPS 를 더하고 프레임마다 빼므로 제대로 가면 -FPS ~ 0 사이를 오간다
  local n = lag >= 3 and 2 or lag <= -2 - FPS and 0 or 1
  lag = lag - n
  return n
end

local function tick()
  local n = elapsed()
  if pomo.running then
    pomo.left = pomo.left - n
    if pomo.left <= 0 then pomo_done() end
  end
  if tm.running then
    tm.left = tm.left - n
    if tm.left <= 0 then
      tm.left, tm.running = 0, false
      alarm("타이머 끝!")
    end
  end
  if sw.running then sw.t = sw.t + n end
end

-- 입력 ------------------------------------------------------------------

local function rep(k)                -- 누르고 있으면 계속 (↑ ↓ 로 시간 바꾸기)
  if btnp(k) then
    hold[k] = 0
    return true
  end
  if btn(k) then
    hold[k] = (hold[k] or 0) + 1
    return hold[k] > 10 and hold[k] % 3 == 0
  end
  return false
end

local function click() snd.tone(1200, 15, { wave = "square", vol = 0.15 }) end

local function primary()             -- A · 왼쪽 단추
  if tab == CLOCK then return end
  click()
  if tab == POMO then
    pomo.running = not pomo.running
  elseif tab == TIMER then
    if tm.left == 0 then tm.left = tm.set end
    tm.running = not tm.running
  else
    sw.running = not sw.running
  end
end

local function secondary()           -- B · 오른쪽 단추
  if tab == CLOCK then return end
  click()
  if tab == POMO then
    phase_set(pomo.phase)
  elseif tab == TIMER then
    tm.left, tm.running = tm.set, false
  elseif sw.running then
    table.insert(sw.laps, 1, sw.t)
    if #sw.laps > 4 then table.remove(sw.laps) end
  else
    sw.t, sw.laps = 0, {}
  end
end

local function adjust(d)             -- ↑ ↓ : 멈춰 있을 때만
  if tab == POMO and not pomo.running and pomo.phase == "work" then
    work_min = math.max(5, math.min(60, work_min + d * 5))
    save.set("work", work_min)
    phase_set("work")
    click()
  elseif tab == TIMER and not tm.running then
    local m = math.max(1, math.min(99, tm.set // minutes(1) + d))
    tm.set, tm.left = minutes(m), minutes(m)
    save.set("timer", m)
    click()
  end
end

local function preset(m)
  tm.set, tm.left, tm.running = minutes(m), minutes(m), false
  save.set("timer", m)
  click()
end

function update()
  tick()

  if ring > 0 then                   -- 알림: 1초마다 진동 · 삐삐, 아무 키나 톡이면 끔 (30초 뒤 저절로)
    if (ring - 1) % FPS == 0 then
      vibrate({ 200, 100, 200 })
      snd.play("A5:80 - A5:80 - A5:80", { len = 60, vol = 0.4 })
    end
    ring = ring + 1
    local any = touchp()
    for _, k in ipairs({ "a", "b", "start", "select", "up", "down", "left", "right" }) do
      if btnp(k) then any = true end
    end
    if any or ring > 30 * FPS then
      ring = 0
      vibrate(0)
      snd.stop()
    end
    return
  end

  if btnp("left") then tab = (tab + NT - 2) % NT + 1 end
  if btnp("right") then tab = tab % NT + 1 end
  if btnp("a") or btnp("start") then primary() end
  if btnp("b") then secondary() end
  if rep("up") then adjust(1) end
  if rep("down") then adjust(-1) end

  local tx, ty = touchp()
  if tx then
    if ty < 32 then
      tab = math.min(NT, tx * NT // 400 + 1)
    elseif ty >= 248 then
      if tx < 200 then primary() else secondary() end
    elseif tab == TIMER and not tm.running and ty >= 196 and ty < 232 then
      local i = (tx - 20) // 74 + 1
      if PRESETS[i] then preset(PRESETS[i]) end
    elseif (tab == POMO or tab == TIMER) and ty >= 40 and ty < 160 then -- 큰 숫자 위아래 반쪽 = 늘리기 · 줄이기
      adjust(ty < 100 and 1 or -1)
    end
  end
end

-- 그리기 ---------------------------------------------------------------

local SMALL = { font = "galmuri11" }

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

local function big(y, s)             -- 화면에 맞는 가장 큰 배율
  for sc = 6, 2, -1 do
    local opt = { scale = sc }
    if text_width(s, opt) <= 380 then
      center(y, s, opt)
      return
    end
  end
end

local function bar(y, done, full)
  rect(50, y, 300, 10, 1)
  local w = full > 0 and math.floor(298 * done / full) or 0
  if w > 0 then rect(51, y + 1, w, 8, gray(10), true) end
end

local function button(x, label, on)
  rect(x, 250, 180, 40, 1, on)
  local w = text_width(label)
  text(x + (180 - w) // 2, 262, label, on and 0 or 1)
end

local function draw_tabs()
  for i, name in ipairs(TABS) do
    local x = (i - 1) * 400 // NT
    local w = 400 // NT
    local on = i == tab
    if on then rect(x, 0, w, 30, 1, true) end
    local tw = text_width(name)
    text(x + (w - tw) // 2, 7, name, on and 0 or 1)
    if (i == POMO and pomo.running) or (i == TIMER and tm.running) or (i == SW and sw.running) then
      circ(x + 8, 15, 3, on and 0 or 1, true) -- 흐르는 중 표시
    end
  end
  line(0, 30, 399, 30, 1)
end

local function draw_clock()
  local d = date()
  if not d then
    center(130, "시각을 모른다 (호스트가 m42_clock_set 을 안 함)", SMALL)
    return
  end
  local am = d.hour < 12 and "오전" or "오후"
  local h12 = (d.hour + 11) % 12 + 1
  center(46, string.format("%d년 %d월 %d일 %s요일", d.year, d.month, d.day, WEEK[d.wday]))
  local hm = string.format("%d:%02d", h12, d.min)
  local opt = { scale = 6 }
  local w = text_width(hm, opt)
  local sw_ = text_width(am, SMALL)
  local x = (400 - w) // 2 + sw_ // 2
  text(x - sw_ - 8, 100, am, SMALL)
  text(x, 76, hm, opt)
  bar(178, d.sec, 60)                -- 초 막대
  center(196, string.format("%02d 초", d.sec), SMALL)
  -- 다른 탭에서 흐르는 것 한눈에
  local y = 228
  local function row(s)
    center(y, s, { font = "galmuri9" })
    y = y + 16
  end
  if pomo.running then row("포모도로 " .. PHASE[pomo.phase] .. " " .. clock(pomo.left, true) .. " 남음") end
  if tm.running then row("타이머 " .. clock(tm.left, true) .. " 남음") end
  if sw.running then row("스톱워치 " .. stopwatch(sw.t)) end
end

local function draw_pomo()
  center(42, PHASE[pomo.phase] .. (pomo.phase == "work" and " " .. work_min .. "분" or ""))
  big(70, clock(pomo.left, true))
  bar(168, pomo.full - pomo.left, pomo.full)
  for i = 1, 4 do                    -- 네 번 집중하면 긴 쉬기
    local done = (pomo.count - 1) % 4 + 1 >= i and pomo.count > 0
    if pomo.count % 4 == 0 and pomo.phase ~= "long" then done = false end
    circ(170 + (i - 1) * 20, 200, 6, 1, done)
  end
  center(220, "모두 " .. total .. " 번 집중했다", SMALL)
  button(10, pomo.running and "A 멈춤" or (pomo.left < pomo.full and "A 계속" or "A 시작"), true)
  button(210, "B 처음으로", false)
  if not pomo.running and pomo.phase == "work" and pomo.left == pomo.full then
    center(150, "↑ ↓ 집중 시간", { font = "galmuri9" })
  end
end

local function draw_timer()
  center(42, "타이머 " .. clock(tm.set))
  big(70, clock(tm.left, true))
  bar(168, tm.set - tm.left, tm.set)
  if not tm.running then
    for i, m in ipairs(PRESETS) do
      local x = 20 + (i - 1) * 74
      local on = tm.set == minutes(m)
      rect(x, 196, 66, 34, 1, on)
      local s = m .. "분"
      text(x + (66 - text_width(s)) // 2, 205, s, on and 0 or 1)
    end
  end
  button(10, tm.running and "A 멈춤" or ((tm.left > 0 and tm.left < tm.set) and "A 계속" or "A 시작"), true)
  button(210, "B 처음으로", false)
end

local function draw_sw()
  big(56, stopwatch(sw.t))
  for i, t in ipairs(sw.laps) do
    local s = string.format("구간 %d   %s", #sw.laps - i + 1 + 0, stopwatch(t))
    center(150 + (i - 1) * 22, s, SMALL)
  end
  button(10, sw.running and "A 멈춤" or (sw.t > 0 and "A 계속" or "A 시작"), true)
  button(210, sw.running and "B 구간" or "B 지우기", false)
end

function draw()
  cls(0)
  draw_tabs()
  if tab == CLOCK then draw_clock()
  elseif tab == POMO then draw_pomo()
  elseif tab == TIMER then draw_timer()
  else draw_sw() end
  if ring > 0 then                   -- 알림: 깜빡이는 상자
    local on = (ring // 8) % 2 == 0
    rect(40, 90, 320, 100, on and 1 or 0, true)
    rect(40, 90, 320, 100, 1)
    rect(44, 94, 312, 92, on and 0 or 1)
    center(118, ring_msg, { c = on and 0 or 1 })
    center(150, "아무 키나 톡 — 끄기", { font = "galmuri11", c = on and 0 or 1 })
  end
end
