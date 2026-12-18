-- songs.lua — 캐럴 (저작권이 끝난 곡, 음은 직접 적음).
-- 음 글: "이름:길이" (길이 = 8분음표 수, 생략하면 1), "-" = 쉼표, 숫자 = MIDI 번호 (드럼), "|" = 마디 (읽기용).
-- 파트: 1 = 멜로디, 2 = 베이스, 10 = 드럼 (36 북 · 38 스네어 · 42 하이햇).
-- 파트마다 길이 합이 같아야 함께 돈다.

local SEMI = { C = 0, D = 2, E = 4, F = 5, G = 7, A = 9, B = 11 }

local function key_of(n)
  local l, s, o = n:match("^(%a)([#b]?)(%-?%d)$")
  if not l then return tonumber(n) end
  local k = (tonumber(o) + 1) * 12 + SEMI[l]
  if s == "#" then k = k + 1 elseif s == "b" then k = k - 1 end
  return k
end

local function parse(s)
  local out = {}
  for tok in s:gmatch("%S+") do
    if tok ~= "|" then
      local n, len = tok:match("^([^:]+):?(%d*)$")
      out[#out + 1] = { n ~= "-" and key_of(n) or false, tonumber(len) or 1 }
    end
  end
  return out
end

local function rep(s, n) return (s .. " "):rep(n) end

local function total(seq)
  local n = 0
  for i = 1, #seq do n = n + seq[i][2] end
  return n
end

-- 징글벨 (J. Pierpont, 1857) 후렴 16 마디, 4/4
local JB_A = [[
E5:2 E5:2 E5:4 | E5:2 E5:2 E5:4 | E5:2 G5:2 C5:3 D5:1 | E5:8 |
F5:2 F5:2 F5:3 F5:1 | F5:2 E5:2 E5:2 E5:1 E5:1 |
]]
local JB_MEL = JB_A .. "E5:2 D5:2 D5:2 E5:2 | D5:4 G5:4 |" .. JB_A .. "G5:2 G5:2 F5:2 D5:2 | C5:8"
local C_, F_, G_, D_ = "C3:2 G2:2 C3:2 G2:2 ", "F2:2 C3:2 F2:2 C3:2 ", "G2:2 D3:2 G2:2 D3:2 ", "D3:2 A2:2 D3:2 A2:2 "
local JB_BASS = rep(C_, 4) .. F_ .. C_ .. D_ .. G_ .. rep(C_, 4) .. F_ .. C_ .. G_ .. C_
local JB_DRUM = rep("36 42 38 42 36 42 38 42", 15) .. "36:2 38:2 49:4"

-- We Wish You a Merry Christmas (영국 민요) 8 마디, 3/4 — 못갖춘마디 4분음표 하나로 시작
local WW_MEL = [[
D4:2 | G4:2 G4:1 A4:1 G4:1 F#4:1 | E4:2 C4:2 E4:2 | A4:2 A4:1 B4:1 A4:1 G4:1 |
F#4:2 D4:2 D4:2 | B4:2 B4:1 C5:1 B4:1 A4:1 | G4:2 E4:2 D4:1 D4:1 | E4:2 A4:2 F#4:2 | G4:4
]]
local WW_BASS = "-:2 G2:6 C3:6 A2:6 D3:6 E3:6 A2:6 D3:6 G2:4"
local WW_DRUM = "-:2 " .. rep("36:2 42:2 42:2", 7) .. "36:2 49:2"

local songs = {
  {
    name = "Jingle Bells", eighth = 0.24,
    parts = {
      { part = 1, inst = "bell", vel = 0.75, seq = parse(JB_MEL) },
      { part = 2, inst = "bass", vel = 0.6, seq = parse(JB_BASS) },
      { part = 10, inst = "drums", vel = 0.45, seq = parse(JB_DRUM) },
    },
  },
  {
    name = "We Wish You a Merry Christmas", eighth = 0.24,
    parts = {
      { part = 1, inst = "epiano", vel = 0.75, seq = parse(WW_MEL) },
      { part = 2, inst = "bass", vel = 0.6, seq = parse(WW_BASS) },
      { part = 10, inst = "drums", vel = 0.4, seq = parse(WW_DRUM) },
    },
  },
}

for _, s in ipairs(songs) do
  local n = total(s.parts[1].seq)
  for _, p in ipairs(s.parts) do
    if total(p.seq) ~= n then log("song %s part %d: %d / %d", s.name, p.part, total(p.seq), n) end
  end
end

return songs
