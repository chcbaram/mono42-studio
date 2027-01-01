-- words.lua — 화면 가운데 큰 글. 글자 그림 (glyphs.lua) 을 하나씩 놓아 튀어 들어오게 한다.
local G = require("glyphs")
local floor, sin, min, max, abs = math.floor, math.sin, math.min, math.max, math.abs
local function rep(c, n) return c:rep(n == "" and 1 or tonumber(n)) end
for c, g in pairs(G) do -- 풀어서 스프라이트 (이름 = 그 글자) 로. 글과 표는 버리고 나아갈 폭 · 왼쪽 · 위만 수 하나로 남긴다
  sprite(c, (g[4]:gsub("([^%d\n])(%d*)", rep)))
  G[c] = g[1] | g[2] + 64 << 8 | g[3] << 16
end

local W = {}
W.H = 62
local cache, cs = {}, nil -- 마지막 글의 글자 자리 { 스프라이트, x, y, … }
local L = {}

-- 글 s 를 가운데 (cx, 오른쪽 끝을 넘으면 왼쪽으로 민다) · 글자 윗줄 y 에. age = 나온 뒤 초, left = 남은 초 (없으면 계속), kind: 1 = 좋은 일 (올라가는 글 · 속도선) · 2 = 나쁜 일 (처지는 글, 위에서 떨어진다) · 0 = 그냥
function W.draw(s, cx, y, age, left, kind)
  local rise = kind == 2 and 2 or -3
  if cs ~= s .. kind then
    cs = s .. kind
    for i = #cache, 1, -1 do cache[i] = nil end
    local x, n = 0, 0
    for _, c in utf8.codes(s) do
      c = utf8.char(c)
      local g = G[c]
      if g then
        cache[#cache + 1], cache[#cache + 2], cache[#cache + 3] = c, x + (g >> 8 & 255) - 64, (g >> 16) + n * rise
        x, n = x + (g & 255) + 1, n + 1
      else x = x + 16 end
    end
    L.w, L.top = x, n * rise
  end
  local x0, y0 = min(floor(cx - L.w / 2), 390 - L.w), y + (rise < 0 and -L.top or 0)
  local out = left and left < 0.13 and (0.13 - left) / 0.13 or 0 -- 나갈 때
  if kind == 1 and age > 0.16 and out == 0 then -- 속도선: 두 프레임마다 흔들린다
    local r = floor(age * 14)
    for i = 0, 8 do
      local v = (i * 37 + r * 53) % 50
      local yy, t = y0 + 5 + i * 6, 1 + (i * 7 + r) % 3
      local a = x0 + (i * 5 + r * 3) % 12
      L[1], L[2], L[3], L[4], L[5], L[6] = a, yy - t, a, yy + t, a - 24 - v, yy + 3 + v // 8
      poly(L, 1, true)
      a = x0 + L.w + 8 - (i * 3 + r * 5) % 10
      yy = yy + L.top + 4
      L[1], L[2], L[3], L[4], L[5], L[6] = a, yy - t, a, yy + t, a + 26 + (v * 3) % 50, yy - 3 - v // 8
      poly(L, 1, true)
    end
  end
  for i = 1, #cache, 3 do
    local t = age - (i // 3) * 0.035 -- 글자마다 한 프레임씩 늦게
    if t >= 0 then
      local dx, dy = 0, 0
      if kind == 2 then
        local u = min(1, t / 0.34)
        dy = -floor(70 * (1 - u) * abs(sin(1.5708 + u * 4.7))) -- 떨어져서 두 번 튄다
        dy = dy + floor(out * 30)
      else
        local u = min(1, t / 0.2)
        dx = floor(((1 - u) ^ 2 * 150) - sin(u * 3.1416) * 7) -- 오른쪽에서 날아와 조금 지나쳤다 돌아온다
        dx = dx - floor(out * out * 260)
      end
      spr(cache[i], x0 + cache[i + 1] + dx, y0 + cache[i + 2] + dy)
    end
  end
end

return W
