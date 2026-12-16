-- main.lua — 피아노: 악기 API 예제 (snd.inst · snd.note_on · snd.note_off).
--   건반을 톡 · 끌기 = 연주 (끌면 손가락을 따라 음이 바뀜, 떼면 note_off)
--   ↑ ↓ 악기 바꾸기 · ← → 옥타브 · A 데모 곡 (환희의 송가, 베토벤 — 멜로디 · 베이스 · 드럼 세 파트) · B 모두 멈춤
--   위쪽 악기 이름을 톡해도 다음 악기
-- 파트: 1 = 건반 · 멜로디 (고른 악기), 2 = 베이스, 10 = 드럼 (MIDI 처럼 10 번은 드럼 세트)

local INSTS = snd.insts()
local NAMES = { "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B" }

local WK, KY, KH, BH = 28, 168, 126, 74 -- 흰 건반 폭 · 건반 위쪽 · 흰 · 검은 건반 높이
local X0 = (400 - 14 * WK) // 2
local WHITE = { 0, 2, 4, 5, 7, 9, 11 }  -- 옥타브 안 흰 건반 반음
local BLACK = { [0] = 1, [1] = 3, [3] = 6, [4] = 8, [5] = 10 } -- 흰 건반 i 오른쪽의 검은 건반

local inst_i, oct = 1, 4
local held                            -- 손가락이 누르고 있는 음
local lit = {}                        -- 음 → 남은 프레임 (데모가 친 음도 밝게)

-- 데모 곡: 음:길이 (8분음표 단위, 기본 2 = 4분음표)
local MELODY = [[
E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 E4:3 D4:1 D4:4
E4 E4 F4 G4 G4 F4 E4 D4 C4 C4 D4 E4 D4:3 C4:1 C4:4
]]
local BASS = { "C3", "G2", "C3", "G2", "C3", "G2", "G2", "C3" } -- 마디마다 (2분음표 둘)
local STEP = math.floor(fps() * 8 / 30 + 0.5) -- 8분음표 하나 (프레임): 27 fps 면 7 (약 116 bpm). 박자가 고르게 정수로

local song                            -- { events, step, t, playing }

local function key_name(k) return NAMES[k % 12 + 1] .. (k // 12 - 1) end

local function key_of(name)           -- "C#4" → 61
  local n, s, o = name:match("^(%a)(#?)(%d)$")
  local i = ({ C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11 })[n]
  return (tonumber(o) + 1) * 12 + i + (s == "#" and 1 or 0)
end

local function set_inst(i)
  inst_i = (i - 1) % #INSTS + 1
  snd.inst(1, INSTS[inst_i])
end

function init()
  set_inst(1)
  snd.inst(2, "bass")
  local ev, at = {}, 0
  for tok in MELODY:gmatch("%S+") do
    local n, len = tok:match("^([^:]+):?(%d*)$")
    len = tonumber(len) or 2
    ev[#ev + 1] = { at = at, key = key_of(n), len = len }
    at = at + len
  end
  song = { ev = ev, steps = at, step = -1, t = 0, playing = false, i = 1, mel = nil, bass = nil }
end

-- 데모 ------------------------------------------------------------------

local function song_stop()
  song.playing = false
  snd.note_off(1)
  snd.note_off(2)
end

local function song_start()
  song.playing, song.t, song.step, song.i = true, 0, -1, 1
end

local function song_step(s)            -- 8분음표 칸 s 가 시작될 때
  -- 멜로디: 이 칸에서 시작하는 음 (앞 음은 떼고)
  local e = song.ev[song.i]
  if e and e.at == s then
    if song.mel then snd.note_off(1, song.mel) end
    snd.note_on(1, e.key, 0.8)
    song.mel, song.i = e.key, song.i + 1
    lit[e.key] = e.len * STEP - 2
  end
  -- 베이스: 4 칸 (2분음표) 마다
  if s % 4 == 0 then
    if song.bass then snd.note_off(2, song.bass) end
    song.bass = key_of(BASS[s // 8 + 1] or "C3")
    snd.note_on(2, song.bass, 0.7)
  end
  -- 드럼: 북 0 · 4, 스네어 2 · 6, 하이햇 칸마다 (끝 마디는 심벌)
  local b = s % 8
  if s >= song.steps - 8 and b == 0 then snd.note_on(10, 49, 0.7) end
  if b == 0 or b == 4 then snd.note_on(10, 36, 1) end
  if b == 2 or b == 6 then snd.note_on(10, 38, 0.7) end
  snd.note_on(10, 42, b % 2 == 0 and 0.5 or 0.3)
end

local function song_tick()
  if not song.playing then return end
  local s = song.t // STEP
  if s ~= song.step then
    song.step = s
    if s >= song.steps then
      song_stop()
      return
    end
    song_step(s)
  end
  song.t = song.t + 1
end

-- 건반 ------------------------------------------------------------------

local function base_key() return (oct + 1) * 12 end -- 왼쪽 끝 C

-- 화면 자리 → 음 (검은 건반이 위에 있으니 먼저)
local function key_at(x, y)
  if y < KY or y >= KY + KH or x < X0 or x >= X0 + 14 * WK then return nil end
  local wi = (x - X0) // WK
  if y < KY + BH then
    local rel = (x - X0) - wi * WK
    local o, i = wi // 7, wi % 7
    if rel >= WK - 9 and BLACK[i] then return base_key() + o * 12 + BLACK[i] end
    if rel < 9 and i > 0 and BLACK[i - 1] then return base_key() + o * 12 + BLACK[i - 1] end
  end
  return base_key() + (wi // 7) * 12 + WHITE[wi % 7 + 1]
end

local function press(k)
  if k == held then return end
  if held then snd.note_off(1, held) end
  held = k
  if k then
    snd.note_on(1, k, 0.9)
    lit[k] = 4
  end
end

function update()
  if btnp("up") then set_inst(inst_i - 1) end
  if btnp("down") then set_inst(inst_i + 1) end
  if btnp("left") and oct > 1 then oct = oct - 1 end
  if btnp("right") and oct < 6 then oct = oct + 1 end
  if btnp("a") then
    if song.playing then song_stop() else song_start() end
  end
  if btnp("b") then
    song_stop()
    press(nil)
    snd.stop("notes")
  end

  local tx, ty = touch()
  local px, py = touchp()
  if px and py < 40 then set_inst(inst_i + 1) end
  if tx and ty >= KY then press(key_at(tx, ty)) else press(nil) end
  if held then lit[held] = 4 end

  song_tick()
  for k, f in pairs(lit) do
    if f <= 1 then lit[k] = nil else lit[k] = f - 1 end
  end
end

-- 그리기 ---------------------------------------------------------------

local function center(y, s, opt)
  text((400 - text_width(s, opt)) // 2, y, s, opt)
end

local function draw_keys()
  local b = base_key()
  for wi = 0, 13 do
    local k = b + (wi // 7) * 12 + WHITE[wi % 7 + 1]
    local x = X0 + wi * WK
    rect(x, KY, WK, KH, 1)
    if lit[k] then rect(x + 1, KY + 1, WK - 2, KH - 2, gray(6), true) end
    if wi % 7 == 0 then text(x + 7, KY + KH - 20, "C" .. (oct + wi // 7), { font = "galmuri9" }) end
  end
  for wi = 0, 13 do
    local i = wi % 7
    if BLACK[i] and wi < 13 then
      local k = b + (wi // 7) * 12 + BLACK[i]
      local x = X0 + wi * WK + WK - 9
      rect(x, KY, 18, BH, 1, true)
      if lit[k] then rect(x + 2, KY + 2, 14, BH - 4, gray(8), true) end
    end
  end
end

function draw()
  cls(0)
  local name = INSTS[inst_i]
  center(8, name, { scale = 2 })
  text(12, 14, "▲", { font = "galmuri11" })
  text(372, 14, "▼", { font = "galmuri11" })
  line(0, 44, 399, 44, 1)

  -- 지금 나는 음
  local on = {}
  for k in pairs(lit) do on[#on + 1] = k end
  table.sort(on)
  local s = {}
  for _, k in ipairs(on) do s[#s + 1] = key_name(k) end
  center(62, #s > 0 and table.concat(s, " ") or "-", { scale = 2 })

  local f = { font = "galmuri11" }
  text(12, 108, "옥타브 " .. oct .. "  (← →)", f)
  text(12, 128, song.playing and "A 데모 멈춤" or "A 데모 곡 (환희의 송가)", f)
  text(240, 108, "↑ ↓ 악기", f)
  text(240, 128, "B 모두 멈춤", f)
  draw_keys()
end
