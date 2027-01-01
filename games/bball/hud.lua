-- hud.lua — 전광판: 점수 숫자 (큰 글과 같은 서체) · 일곱 조각 시계 · 비스듬한 판 · 단추 그림이 든 안내. 경기 · 미니 게임 · 결과가 같이 쓴다.
local G = require("glyphs") -- words.lua 가 수 하나로 바꿔 둔 것: 폭 | 왼쪽 + 64 << 8 | 위 << 16
local floor, min, max = math.floor, math.min, math.max
local H = {}
local WHITE, INK = { font = "galmuri11", c = 0 }, { font = "galmuri11", c = 1 }
H.WHITE, H.INK = WHITE, INK

-- 글을 높이 cy 를 가운데로 놓는다. 이 글꼴은 지정한 y 에서 3 ~ 13 줄에 그려진다 (가운데 8.5) — 상자 안에는 늘 이것으로. al: 없음 = x 가운데 · -1 = x 부터 · 1 = x 까지
function H.label(s, x, cy, st, al)
  if al ~= -1 then
    local w = text_width(s, st)
    x = x - (al == 1 and w or w // 2)
  end
  text(x, cy - (st.scale == 2 and 17 or 9), s, st)
end
local label = H.label

local T = {}
local function quad(x0, y0, x1, y1, x2, y2, x3, y3, c, line)
  T[1], T[2], T[3], T[4], T[5], T[6], T[7], T[8] = x0, y0, x1, y1, x2, y2, x3, y3
  poly(T, c, not line)
end
-- 비스듬한 판 (평행사변형). dark = 검은 판, 아니면 흰 판에 검은 테
function H.plate(x0, x1, y, h, dark)
  local k = h // 4
  quad(x0 + k, y, x1 + k, y, x1, y + h, x0, y + h, dark and 1 or 0)
  if not dark then
    quad(x0 + k, y, x1 + k, y, x1, y + h, x0, y + h, 1, true)
    line(x0, y + h + 1, x1, y + h + 1)
  end
end

-- 점수 숫자 (높이 약 34). x = 왼쪽 끝 (right 면 오른쪽 끝). pop = 1 → 0: 막 바뀐 숫자는 튀어 오른다
function H.width(n)
  local w = 0
  for c in tostring(n):gmatch("%d") do w = w + (G["s" .. c] & 255) + 1 end
  return w
end
function H.num(n, x, y, right, pop)
  n = tostring(n)
  if right then x = x - H.width(n) end
  local up = pop and pop > 0 and floor(math.sin(pop * 3.14) * 12) or 0
  for c in n:gmatch("%d") do
    c = "s" .. c
    local g = G[c]
    spr(c, x + (g >> 8 & 255) - 64, y + (g >> 16) - up)
    x = x + (g & 255) + 1
  end
  return x
end

-- 일곱 조각 숫자 (14 × 24). 조각: 위 · 오른위 · 오른아래 · 아래 · 왼아래 · 왼위 · 가운데
local SEG = { [0] = 63, 6, 91, 79, 102, 109, 125, 7, 127, 111 }
function H.led(n, x, y, c)
  n = tostring(n)
  for i = 1, #n do
    local s = SEG[n:byte(i) - 48]
    if s then
      if s & 1 > 0 then rect(x + 2, y, 10, 3, c, true) end
      if s & 2 > 0 then rect(x + 11, y + 2, 3, 9, c, true) end
      if s & 4 > 0 then rect(x + 11, y + 13, 3, 9, c, true) end
      if s & 8 > 0 then rect(x + 2, y + 21, 10, 3, c, true) end
      if s & 16 > 0 then rect(x, y + 13, 3, 9, c, true) end
      if s & 32 > 0 then rect(x, y + 2, 3, 9, c, true) end
      if s & 64 > 0 then rect(x + 2, y + 10, 10, 3, c, true) end
    end
    x = x + 18
  end
end
-- 가운데 시계 상자. 마지막 몇 초 (hot) 는 흑백을 뒤집어 깜빡인다
function H.clock(n, hot)
  quad(166, 0, 234, 0, 226, 36, 174, 36, 1)
  quad(169, 0, 231, 0, 224, 33, 176, 33, 0, true)
  if hot then quad(171, 0, 229, 0, 222, 31, 178, 31, 0) end
  n = tostring(n)
  H.led(n, 200 - #n * 9 + 2, 5, hot and 1 or 0)
end

function H.ball(x, y, r) -- 공 그림: 공격하는 쪽
  circ(x, y, r, 0, true) circ(x, y, r, 1)
  line(x - r, y, x + r, y) line(x, y - r, x, y + r)
end

-- 필살 막대: 비스듬한 열 칸. 오른쪽 팀은 오른쪽에서부터 찬다
function H.cells(x, y, v, right)
  local w = floor(v * 10 + 0.001) * 9
  local a = right and x + 90 - w or x
  quad(x + 2, y, x + 92, y, x + 90, y + 8, x, y + 8, 0)
  if w > 0 then quad(a + 2, y, a + w + 2, y, a + w, y + 8, a, y + 8, 1) end
  quad(x + 2, y, x + 92, y, x + 90, y + 8, x, y + 8, 1, true)
  for i = 9, 81, 9 do line(x + i + 2, y + 1, x + i, y + 7, x + i > a and x + i < a + w and 0 or 1) end
end

-- 작은 꼬리표: 검은 비스듬한 판에 흰 글. x = 가운데
function H.tag(s, x, y, light)
  local w = text_width(s, WHITE)
  x = floor(max(4, min(388 - w, x - w / 2)))
  H.plate(x - 7, x + w + 3, y, 16, not light)
  label(s, x, y + 8, light and INK or WHITE, -1)
end

-- 맨 아래 안내. [A] 처럼 쓰면 둥근 단추로, [SELECT] 처럼 길면 알약 모양으로 그린다
local function key_w(k) return #k < 2 and 14 or text_width(k, WHITE) + 10 end
function H.tip(s)
  local w = text_width((s:gsub("%[%u+%]", "")), INK)
  for k in s:gmatch("%[(%u+)%]") do w = w + key_w(k) + 3 end
  local x = 200 - w // 2
  H.plate(x - 12, x + w + 8, 278, 19, false)
  for pre, key in (s .. "[]"):gmatch("([^%[]*)%[(%u*)%]") do
    if pre ~= "" then label(pre, x, 288, INK, -1) x = x + text_width(pre, INK) end
    if key ~= "" then
      local w = key_w(key)
      circ(x + 7, 287, 7, 1, true)
      if w > 14 then rect(x + 7, 280, w - 14, 15, 1, true) circ(x + w - 7, 287, 7, 1, true) end
      label(key, x + w // 2, 288, WHITE)
      x = x + w + 3
    end
  end
end
return H
