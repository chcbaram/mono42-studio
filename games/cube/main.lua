-- main.lua — CUBE: 정육면체 로봇이 아이소 뷰의 방을 돌려 가며 출구 발판까지 가는 1비트 블록 액션.
-- 브라우저 프로토타입 「CUBE — MONO42 블록 액션」(game.js) 과 전달 문서의 공식 · 상수를 그대로 옮겼다.
-- 조작: 십자키 이동 (화면 대각선: ↑ 오른쪽 위, → 오른쪽 아래), B 점프 (짧게 = 낮게) · 공중에서 누르고 있으면 활공,
--       A + ◀ / ▶ 방 돌리기, START 멈춤 메뉴 (계속 · 다시 하기 · 스테이지 선택).
-- 논리 60 틱/초 (화면 30 fps 한 번에 두 틱), 그림은 매 프레임 전부 다시 그린다 (화가 알고리즘).

local ART = require("art")
local STAGES = require("stages")

local W, H = 400, 300
local floor, ceil, abs, sqrt, min, max = math.floor, math.ceil, math.abs, math.sqrt, math.min, math.max
local sin, cos, pi = math.sin, math.cos, math.pi
local FONT = { font = "galmuri11" }

local function round(v) return floor(v + 0.5) end
local function sign(v) return v > 0 and 1 or (v < 0 and -1 or 0) end
local function hypot(a, b) return sqrt(a * a + b * b) end

-- 무늬: w 흰색 · l 25 % · m 50 % · d 75 % · k 검정 (런타임 Bayer 4×4, 화면 고정)
local PAT = { w = 0, f = gray(2), l = gray(4), m = gray(8), d = gray(12), k = 1 }
local B4 = { [0] = { [0] = 0, 8, 2, 10 }, { [0] = 12, 4, 14, 6 }, { [0] = 3, 11, 1, 9 }, { [0] = 15, 7, 13, 5 } }

-- ── 투영 (방 회전 각도 TH 포함) ─────────────────────────────
local S = 24
local BOX, BOY = 200, 40
local N, OX, OY, TH, CS, SN = 7, 200, 70, 0, 1, 0
local camX, camY = 0, 0
local MAXH = 3
local ROT_TICKS = 8 -- 방 돌리기 길이 (논리 틱, 화면 프레임은 절반). 도는 동안은 전부 그려 무거우므로 짧게

local function setTH(t) TH = t; CS = cos(t); SN = sin(t) end
local function rot(x, y) local c = N / 2; local dx, dy = x - c, y - c; return c + dx * CS - dy * SN, c + dx * SN + dy * CS end
local function projf(x, y, z) local a, b = rot(x, y); return OX + (a - b) * S, OY + (a + b) * S / 2 - z * S end
local function proj(x, y, z) local px, py = projf(x, y, z); return { round(px), round(py) } end
local function projr(x, y, z) local px, py = projf(x, y, z); return floor(px + 0.5), floor(py + 0.5) end -- proj 와 같은 값, 표 없이
local function depth(x, y, z) local a, b = rot(x, y); return a + b + z end

-- 볼록 다각형 채우기: 가로줄마다 (점 가운데 기준) 한 번의 line
local function fillPoly(p, k) poly(p, PAT[k], true) end -- 런타임 C (픽셀 중심 줄마다 왼쪽 ~ 오른쪽 끝)
local function ln(a, b, c) line(a[1], a[2], b[1], b[2], c or 1) end

-- ── 상자 그리기 (어떤 회전 각도에서도) ──────────────────────
-- 면: N(-y) E(+x) S(+y) W(-x). o.right / o.left = 오른쪽 · 왼쪽으로 보이는 옆면 무늬, o.top (false = 없음), o.hide, o.topEdges, o.deco
local FN = { N = { 0, -1 }, E = { 1, 0 }, S = { 0, 1 }, W = { -1, 0 } }
local FACES = { "N", "E", "S", "W" }
local function faceVis(f)
  local n = FN[f]
  local a, b = n[1] * CS - n[2] * SN, n[1] * SN + n[2] * CS
  if a + b > 0.02 then return a >= b and "R" or "L" end
  return nil
end
local function facePts(x, y, z, dx, dy, dz, f, u0, u1, v0, v1)
  u0, u1, v0, v1 = u0 or 0, u1 or 1, v0 or 0, v1 or 1
  local function P(u, v)
    if f == "E" then return proj(x + dx, y + dy * u, z + dz * v)
    elseif f == "W" then return proj(x, y + dy * (1 - u), z + dz * v)
    elseif f == "S" then return proj(x + dx * (1 - u), y + dy, z + dz * v)
    else return proj(x + dx * u, y, z + dz * v) end
  end
  return { P(u0, v0), P(u1, v0), P(u1, v1), P(u0, v1) }
end
-- 빠른 길 (TH = 0, 한 칸 정육면체): 면 모양이 늘 같으므로 미리 만든 면 스프라이트를 찍는다 (문서 「이식 메모」).
-- 기준점 = 앞 위 모서리 T2 = proj(x+1, y+1, z+1). 모서리 상대 좌표 (S = 24):
local C0 = { T0 = { 0, -24 }, T1 = { 24, -12 }, T2 = { 0, 0 }, T3 = { -24, -12 }, B1 = { 24, 12 }, B2 = { 0, 24 }, B3 = { -24, 12 } }
local FACE_POLY = {
  T = { C0.T0, C0.T1, C0.T2, C0.T3 },
  E = { C0.B1, C0.B2, C0.T2, C0.T1 },   -- 오른쪽으로 보이는 면
  S = { C0.B2, C0.B3, C0.T3, C0.T2 },   -- 왼쪽으로 보이는 면
}
local PCH = { w = "o", f = ":", l = ":", m = "+", d = "%", k = "#" }
local faceSpr = {}
local function polySprite(key, p, k) -- 볼록 사각형 p (정수 상대 좌표) 를 무늬 k 로 채운 스프라이트 — poly 채우기와 같은 점
  local s = faceSpr[key]
  if s then return s end
  local x0, x1, y0, y1 = 1e9, -1e9, 1e9, -1e9
  for _, q in ipairs(p) do x0 = min(x0, q[1]); x1 = max(x1, q[1]); y0 = min(y0, q[2]); y1 = max(y1, q[2]) end
  local rows = {}
  for y = y0, y1 do
    local py = y + 0.5
    local xl, xr = 1e9, -1e9
    for i = 1, 4 do
      local a, b = p[i], p[i % 4 + 1]
      if (a[2] <= py and b[2] > py) or (b[2] <= py and a[2] > py) then
        local x = a[1] + (py - a[2]) * (b[1] - a[1]) / (b[2] - a[2])
        xl = min(xl, x); xr = max(xr, x)
      end
    end
    local r = {}
    for x = x0, x1 do r[#r + 1] = (x >= ceil(xl - 0.5) and x <= floor(xr - 0.5)) and PCH[k] or "." end
    rows[#rows + 1] = table.concat(r)
  end
  s = { name = "f" .. key, ox = x0, oy = y0, rows = rows }
  sprite(s.name, rows)
  faceSpr[key] = s
  return s
end
local function faceSprite(f, k) return polySprite(f .. k, FACE_POLY[f], k) end
-- 윗면 안쪽 사각형 (u, v 0 ~ 1 의 s ~ 1 − s) — 기준점 T2 상대. proj 의 반올림과 같다 (정수 + 상대값 반올림)
local function insetSprite(sv, k)
  local p = {}
  for _, uv in ipairs({ { sv, sv }, { 1 - sv, sv }, { 1 - sv, 1 - sv }, { sv, 1 - sv } }) do
    local u, v = uv[1], uv[2]
    p[#p + 1] = { floor((u - v) * S + 0.5), floor((u + v - 2) * S / 2 + 0.5) }
  end
  return polySprite("in" .. sv .. k, p, k)
end
local FAST_VIS_E, FAST_VIS_S, FAST_VIS_ES = { "E" }, { "S" }, { "E", "S" }
local function cube0(x, y, z, o)
  local hide = o.hide
  local px, py = projf(x + 1, y + 1, z + 1)
  px, py = round(px), round(py)
  local showE = o.right and not (hide and hide.E)
  local showS = o.left and not (hide and hide.S)
  local hasTop = o.top and not (hide and hide.T)
  if not (showE or showS or hasTop) then return end
  local s
  if showE then s = faceSprite("E", o.right); spr(s.name, px + s.ox, py + s.oy) end
  if showS then s = faceSprite("S", o.left); spr(s.name, px + s.ox, py + s.oy) end
  if hasTop then s = faceSprite("T", o.top); spr(s.name, px + s.ox, py + s.oy) end
  if o.deco then o.deco(showE and showS and FAST_VIS_ES or showE and FAST_VIS_E or showS and FAST_VIS_S or {}) end
  local T0x, T0y, T1x, T1y, T3x, T3y = px, py - 24, px + 24, py - 12, px - 24, py - 12
  if showE then   -- B1 B2 T2 T1
    line(px + 24, py + 12, px, py + 24, 1); line(px, py + 24, px, py, 1)
    line(px, py, T1x, T1y, 1); line(T1x, T1y, px + 24, py + 12, 1)
  end
  if showS then   -- B2 B3 T3 T2
    line(px, py + 24, px - 24, py + 12, 1); line(px - 24, py + 12, T3x, T3y, 1)
    line(T3x, T3y, px, py, 1); line(px, py, px, py + 24, 1)
  end
  if hasTop then
    local te = o.topEdges
    if not te or te.N then line(T0x, T0y, T1x, T1y, 1) end
    if not te or te.E then line(T1x, T1y, px, py, 1) end
    if not te or te.S then line(px, py, T3x, T3y, 1) end
    if not te or te.W then line(T3x, T3y, T0x, T0y, 1) end
  end
end

local EMPTY = {}
-- 상자 꼭짓점 8 개 (i, j, k = x · y · z 쪽 0 / 1 → 번호 1 + i + 2j + 4k) 를 한 번씩만 투영해 면마다 나눠 쓴다
local CBX, CBY = {}, {}
local CB_FACE = { E = { 2, 4, 8, 6 }, W = { 3, 1, 5, 7 }, S = { 4, 3, 7, 8 }, N = { 1, 2, 6, 5 } } -- facePts 의 네 점 순서
local CB_TOP = { 5, 6, 8, 7 }
local CQ = { {}, {}, {}, {} }        -- 보이는 면 점 (8 개씩)
local CT = {}                        -- 윗면 점
local CVF, CVK = {}, {}              -- 보이는 면 이름 · 무늬
local VIS = {}                       -- 이번 프레임 면 방향 (visBegin)
local function cbPts(t, idx)
  for m = 1, 4 do local c = idx[m]; t[2 * m - 1], t[2 * m] = CBX[c], CBY[c] end
  return t
end
local function cuboid(x, y, z, dx, dy, dz, o)
  if TH == 0 and dx == 1 and dy == 1 and dz == 1 then return cube0(x, y, z, o) end
  local hide = o.hide or EMPTY
  local n = 0
  for fi = 1, 4 do
    local f = FACES[fi]
    if not hide[f] then
      local sd = VIS[f]
      if sd then
        local k = (sd == "R") and o.right or o.left
        if k then n = n + 1; CVF[n], CVK[n] = f, k end
      end
    end
  end
  local hasTop = o.top and not hide.T
  if n == 0 and not hasTop then return end
  for c = 1, 8 do
    local i, j, k = (c - 1) & 1, ((c - 1) >> 1) & 1, (c - 1) >> 2
    local px, py = projf(i == 1 and x + dx or x, j == 1 and y + dy or y, k == 1 and z + dz or z)
    CBX[c], CBY[c] = floor(px + 0.5), floor(py + 0.5)
  end
  for m = 1, n do poly(cbPts(CQ[m], CB_FACE[CVF[m]]), PAT[CVK[m]], true) end
  local T = cbPts(CT, CB_TOP)
  if hasTop then poly(T, PAT[o.top], true) end
  if o.deco then local fs = {}; for m = 1, n do fs[m] = CVF[m] end; o.deco(fs) end
  for m = 1, n do poly(CQ[m], 1) end
  if hasTop then
    local te = o.topEdges
    if not te or te.N then line(T[1], T[2], T[3], T[4], 1) end
    if not te or te.E then line(T[3], T[4], T[5], T[6], 1) end
    if not te or te.S then line(T[5], T[6], T[7], T[8], 1) end
    if not te or te.W then line(T[7], T[8], T[1], T[2], 1) end
  end
end
local function facePt(x, y, z, dx, dy, dz, f, u, v) -- facePts 의 한 점 (표 없이)
  local px, py
  if f == "E" then px, py = projf(x + dx, y + dy * u, z + dz * v)
  elseif f == "W" then px, py = projf(x, y + dy * (1 - u), z + dz * v)
  elseif f == "S" then px, py = projf(x + dx * (1 - u), y + dy, z + dz * v)
  else px, py = projf(x + dx * u, y, z + dz * v) end
  return floor(px + 0.5), floor(py + 0.5)
end
local function fline(x, y, z, dx, dy, dz, f, u0, v0, u1, v1)
  local ax, ay = facePt(x, y, z, dx, dy, dz, f, u0, v0)
  local bx, by = facePt(x, y, z, dx, dy, dz, f, u1, v1)
  line(ax, ay, bx, by, 1)
end
local FD = {}
local function fdecal(x, y, z, dx, dy, dz, f, u0, u1, v0, v1, k) -- facePts 를 채운다 (표를 새로 만들지 않고)
  FD[1], FD[2] = facePt(x, y, z, dx, dy, dz, f, u0, v0)
  FD[3], FD[4] = facePt(x, y, z, dx, dy, dz, f, u1, v0)
  FD[5], FD[6] = facePt(x, y, z, dx, dy, dz, f, u1, v1)
  FD[7], FD[8] = facePt(x, y, z, dx, dy, dz, f, u0, v1)
  poly(FD, PAT[k], true)
end

-- ── 글자 · 상자 ──────────────────────────────────────────────
local function textW(s) return (text_width(s, FONT)) end
local function txt(s, x, y, c) text(x, y, s, { font = "galmuri11", c = c or 1 }) end
local function txtBig(s, x, y, c) text(x, y, s, { font = "galmuri11", c = c or 1, scale = 2 }) end
local function rbox(x0, y0, x1, y1, fill, dbl)
  rect(x0 + 1, y0 + 1, x1 - x0 - 1, y1 - y0 - 1, fill or 0, true)
  line(x0 + 2, y0, x1 - 2, y0, 1); line(x0 + 2, y1, x1 - 2, y1, 1)
  line(x0, y0 + 2, x0, y1 - 2, 1); line(x1, y0 + 2, x1, y1 - 2, 1)
  pset(x0 + 1, y0 + 1, 1); pset(x1 - 1, y0 + 1, 1); pset(x0 + 1, y1 - 1, 1); pset(x1 - 1, y1 - 1, 1)
  if dbl then
    line(x0 + 3, y0 + 2, x1 - 3, y0 + 2, 1); line(x0 + 3, y1 - 2, x1 - 3, y1 - 2, 1)
    line(x0 + 2, y0 + 3, x0 + 2, y1 - 3, 1); line(x1 - 2, y0 + 3, x1 - 2, y1 - 3, 1)
  end
end
local function tab(s, x, y)
  local w = textW(s)
  rect(x, y, w + 10, 16, 1, true)
  pset(x, y, 0); pset(x + w + 9, y, 0)
  txt(s, x + 5, y + 1, 0)
  return w + 10
end

-- ── 그림 (주인공 8 장 · 배터리): art.lua 의 잉크 · 마스크 → 1 px 흰 테두리 붙은 스프라이트 ─
local HS = {}
local HSAMP = nil -- 가림 검사 표본
local HMASK = nil -- 주인공 마스크 점: k * 2 + 가장자리 (k = y * HMW + x)
local HMW = 34
do
  local B64 = {}
  local abc = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
  for i = 1, 64 do B64[abc:byte(i)] = i - 1 end
  local function bits(s, n)
    local bytes, acc, nb = {}, 0, 0
    for i = 1, #s do
      local v = B64[s:byte(i)]
      if v then
        acc = ((acc << 6) | v) & 0xffff; nb = nb + 6
        if nb >= 8 then nb = nb - 8; bytes[#bytes + 1] = (acc >> nb) & 255 end
      end
    end
    local o = {}
    for i = 0, n - 1 do o[i] = ((bytes[(i >> 3) + 1] or 0) >> (7 - (i & 7))) & 1 end
    return o
  end
  local function make(name, d)
    local w, h = d.w, d.h
    local ink, m = bits(d.ink, w * h), bits(d.mask, w * h)
    local rows = {}
    for y = 0, h - 1 do
      local r = {}
      for x = 0, w - 1 do
        local k = y * w + x
        local ch = "."
        if m[k] == 1 then ch = ink[k] == 1 and "#" or "o"
        else
          for j = -1, 1 do for i = -1, 1 do
            local X, Y = x + i, y + j
            if X >= 0 and Y >= 0 and X < w and Y < h and m[Y * w + X] == 1 then ch = "o" end
          end end
        end
        r[#r + 1] = ch
      end
      rows[#rows + 1] = table.concat(r)
    end
    sprite(name, rows)
    -- 가려짐 윤곽용: 마스크 점 목록 (주인공 8 장은 마스크가 같아 한 벌) + 장마다 잉크 글 ("1" = 검정)
    local inks = {}
    for k = 0, w * h - 1 do inks[k + 1] = ink[k] == 1 and "1" or "0" end
    local sp = { w = w, h = h, ink = table.concat(inks) }
    if not HMASK and w == HMW then
      HMASK = {}
      for y = 0, h - 1 do for x = 0, w - 1 do
        local k = y * w + x
        if m[k] == 1 then
          local edge = x == 0 or y == 0 or x == w - 1 or y == h - 1 or m[k - 1] ~= 1 or m[k + 1] ~= 1 or m[k - w] ~= 1 or m[k + w] ~= 1
          HMASK[#HMASK + 1] = k * 2 + (edge and 1 or 0) -- 점 하나 = 정수 하나 (표로 두면 120 KB)
        end
      end end
    end
    HS[name] = sp
    collectgarbage()
  end
  for k, d in pairs(ART.hero) do make(k, d) end
  ART = nil
  -- 가려졌을 때 윤곽: 가장자리는 체크 무늬, 안쪽은 성긴 흰 점 (스프라이트 한 장, 마스크 밖은 투명)
  do
    local hh = (HMASK[#HMASK] >> 1) // HMW + 1
    local g = {}
    for y = 0, hh - 1 do g[y] = {} for x = 0, HMW - 1 do g[y][x] = "." end end
    for _, e in ipairs(HMASK) do
      local k = e >> 1
      local x, y = k % HMW, k // HMW
      if e & 1 == 1 then g[y][x] = ((x + y) & 1 == 1) and "o" or "#"
      elseif (x + y) % 4 == 0 and y & 1 == 0 then g[y][x] = "o" end
    end
    local rows = {}
    for y = 0, hh - 1 do rows[#rows + 1] = table.concat(g[y], "", 0, HMW - 1) end
    sprite("xray", rows)
    -- 가림 검사 표본: 마스크 점 9 개에 하나 (dx, dy, 잉크 위치)
    HSAMP = {}
    for i = 1, #HMASK, 9 do local k = HMASK[i] >> 1; HSAMP[#HSAMP + 1] = { k % HMW, k // HMW, k + 1 } end
  end
  HMASK = nil
  -- 출구 빛기둥: 폭 19 · 높이 61, 대각선 점 (lx + ly + 위상) % 7 == 0 을 아래 · 가운데일수록 많이. 위상 7 장
  local seed = 7
  for ph = 0, 6 do
    local rows = {}
    for ly = 0, 60 do
      local r = {}
      for lx = 0, 18 do
        local ch = "."
        if (lx + ly + ph) % 7 == 0 then
          seed = (seed * 1103515245 + 12345) & 0x7fffffff
          local w, t = 1 - abs(lx - 9) / 9, (60 - ly) / 60
          if w > 0 and (seed >> 8) / 8388608 < w * (1 - t) then ch = "#" end
        end
        r[#r + 1] = ch
      end
      rows[#rows + 1] = table.concat(r)
    end
    sprite("beam" .. ph, rows)
  end
  -- 배터리 셀: 손 도트 앞면 + 깊이 (art_battery.lua, battery3d.py 가 만든다). 1 = 기본, 2 ~ 5 = 반짝임
  local BAT = require("art_battery")
  for i, rows in ipairs(BAT) do sprite("battery" .. i, rows) end
  HS.battery = { w = #BAT[1][1], h = #BAT[1], n = #BAT }
end

-- ── 소리 (문서의 「남은 결정」: 짧은 효과음만 — 바꾸기 쉽게 한곳에) ─
local function sfx(kind)
  if kind == "jump" then snd.tone(520, 60, { wave = "square", vol = 0.25, to = 780 })
  elseif kind == "cell" then snd.play("E6:50 B6:90", { wave = "square", vol = 0.3 })
  elseif kind == "clear" then snd.play("C5:90 E5:90 G5:90 C6:220", { wave = "square", vol = 0.3 })
  elseif kind == "fall" then snd.tone(400, 300, { wave = "tri", vol = 0.3, to = 120 })
  elseif kind == "rot" then snd.tone(220, 80, { wave = "tri", vol = 0.2, to = 330 })
  elseif kind == "push" then snd.tone(110, 70, { wave = "noise", vol = 0.2 })
  end
end

-- ── 상태 ─────────────────────────────────────────────────────
local st, Hm, crates, lifts, cells, sws, gates, crumbles, exit, hero, parts, sdust
local tick, phase, phaseT, msg, msgT, rotA, cellsGot, lastSafe
local staticCache = nil -- 정적 목록 (render, 세계 좌표). 높이 지도가 바뀌면 (load · remap) 버린다
local resetWorld       -- 정적 블록 목록 (WORLD) 버리기 — 그리기 쪽에서 정한다
local stageIdx, totalCells = 1, 0
local jumpPrev = false
local prevFoot, idleT = nil, 0
local R0, HH = 0.34, 0.74
local keys = {}
local camUpdate

local function load(i)
  staticCache = nil
  resetWorld()
  stageIdx = i; st = STAGES[i]; N = #st.h
  MAXH = 0
  Hm = {}
  for x = 0, N - 1 do
    Hm[x] = {}
    for y = 0, N - 1 do
      local c = st.h[y + 1]:sub(x + 1, x + 1)
      local v = (c == ".") and 0 or tonumber(c)
      Hm[x][y] = v
      if v > MAXH then MAXH = v end
    end
  end
  crates, lifts, cells, sws, gates, crumbles = {}, {}, {}, {}, {}, {}
  for _, c in ipairs(st.crates or {}) do crates[#crates + 1] = { x = c[1], y = c[2], z = Hm[c[1]][c[2]], ox = 0, oy = 0, oz = 0, push = 0 } end
  for _, l in ipairs(st.lifts or {}) do lifts[#lifts + 1] = { x = l[1], y = l[2], base = l[3], top = l[4], z = l[3], t = 0 } end
  for _, c in ipairs(st.cells or {}) do cells[#cells + 1] = { x = c[1] + 0.5, y = c[2] + 0.5, z = c[3] or Hm[c[1]][c[2]], got = false } end
  for _, s in ipairs(st.sw or {}) do sws[#sws + 1] = { x = s[1], y = s[2], g = s[3] + 1, on = false } end
  for _, g in ipairs(st.gates or {}) do gates[#gates + 1] = { x = g[1][1], y = g[1][2], h = g[2], cur = g[2] } end
  for _, c in ipairs(st.crumble or {}) do crumbles[#crumbles + 1] = { x = c[1], y = c[2], z = c[3], state = "ok", t = 0 } end
  exit = { x = st.exit[1], y = st.exit[2] }
  local sx, sy = st.start[1], st.start[2]
  hero = { x = sx + 0.5, y = sy + 0.5, z = Hm[sx][sy], vx = 0, vy = 0, vz = 0, ground = true, fx = 1, fy = 0,
    batt = st.batt or 0, hover = false, coy = 0, jbuf = 0, sq = 0, blink = 0, idle = 0, moving = false }
  lastSafe = { x = hero.x, y = hero.y, z = hero.z }
  parts, sdust = {}, {}
  prevFoot = nil; idleT = 0; tick = 0; phase = "intro"
  setTH(0); camUpdate(true); phaseT = 0; msg = st.hint; msgT = 0; rotA = nil; cellsGot = 0
end

-- ── 회전 ─────────────────────────────────────────────────────
local function remap(d) -- 세계를 90도 돌려 다시 배치 (d = +1: TH = +90도와 같은 모습)
  staticCache = nil
  resetWorld()
  local function Rc(x, y) if d > 0 then return N - 1 - y, x else return y, N - 1 - x end end
  local function Rp(x, y) if d > 0 then return N - y, x else return y, N - x end end
  local nH = {}
  for x = 0, N - 1 do nH[x] = {} end
  for x = 0, N - 1 do for y = 0, N - 1 do local a, b = Rc(x, y); nH[a][b] = Hm[x][y] end end
  Hm = nH
  for _, list in ipairs({ crates, lifts, sws, gates, crumbles, { exit } }) do
    for _, o in ipairs(list) do o.x, o.y = Rc(o.x, o.y) end
  end
  for _, list in ipairs({ cells, { hero, lastSafe }, parts }) do
    for _, o in ipairs(list) do o.x, o.y = Rp(o.x, o.y) end
  end
  for _, o in ipairs(sdust) do o.wx, o.wy = Rp(o.wx, o.wy) end
  for _, p in ipairs(parts) do if d > 0 then p.vx, p.vy = -p.vy, p.vx else p.vx, p.vy = p.vy, -p.vx end end
  if d > 0 then hero.fx, hero.fy = -hero.fy, hero.fx else hero.fx, hero.fy = hero.fy, -hero.fx end
  if d > 0 then hero.vx, hero.vy = -hero.vy, hero.vx else hero.vx, hero.vy = hero.vy, -hero.vx end
end

camUpdate = function(snap)
  local a, b = rot(hero.x, hero.y)
  local tx, ty = (a - b) * S, BOY + (a + b) * S / 2 - hero.z * S - 170
  local minX, maxX, minY0, maxY0 = 1e9, -1e9, 1e9, -1e9
  for _, c in ipairs({ { 0, 0 }, { N, 0 }, { N, N }, { 0, N } }) do
    local p, q = rot(c[1], c[2])
    local sx, sy = (p - q) * S, BOY + (p + q) * S / 2
    minX = min(minX, sx); maxX = max(maxX, sx); minY0 = min(minY0, sy); maxY0 = max(maxY0, sy)
  end
  minX = minX - 8; maxX = maxX + 8
  local minY, maxY = minY0 - max(3, MAXH - 1) * S - 30, maxY0 + 12
  local half = W / 2
  if maxX - minX <= W then tx = (minX + maxX) / 2 else tx = max(minX + half, min(maxX - half, tx)) end
  if maxY - minY <= H then ty = (minY + maxY) / 2 - H / 2 else ty = max(minY, min(maxY - H, ty)) end
  if snap then camX, camY = tx, ty else camX = camX + (tx - camX) * 0.12; camY = camY + (ty - camY) * 0.12 end
  OX = round(BOX - camX); OY = round(BOY - camY)
end
local function rotate(d) if phase == "play" and not rotA then rotA = { d = d, t = 0 }; sfx("rot") end end

-- ── 충돌 ─────────────────────────────────────────────────────
local function gateH(g) return ceil(g.cur - 0.02) end
local function solid(ix, iy, iz, ignoreCrate)
  if ix < 0 or iy < 0 or ix >= N or iy >= N then return true end
  if iz < 0 then return false end
  if iz < Hm[ix][iy] then return true end
  for _, c in ipairs(crates) do if c ~= ignoreCrate and c.x == ix and c.y == iy and c.z == iz then return true end end
  for _, g in ipairs(gates) do if g.x == ix and g.y == iy and iz < Hm[ix][iy] + gateH(g) then return true end end
  for _, c in ipairs(crumbles) do
    if c.x == ix and c.y == iy and c.z - 1 == iz and c.state ~= "gone" and c.state ~= "fall" then return true end
  end
  return false
end
local function hitLift(x, y, z)
  for _, l in ipairs(lifts) do
    if x + R0 > l.x and x - R0 < l.x + 1 and y + R0 > l.y and y - R0 < l.y + 1 and z < l.z - 0.005 then return l end
  end
  return nil
end
local function collides(x, y, z)
  for ix = floor(x - R0), floor(x + R0 - 1e-6) do
    for iy = floor(y - R0), floor(y + R0 - 1e-6) do
      for iz = floor(z), floor(z + HH - 1e-6) do if solid(ix, iy, iz) then return true end end
    end
  end
  return hitLift(x, y, z) ~= nil
end
local function topAt(ix, iy, below) -- (ix, iy) 칸에서 below 이하 가장 높은 윗면
  if ix < 0 or iy < 0 or ix >= N or iy >= N then return -9 end
  local b = -9
  local function cand(v) if v <= below + 0.01 and v > b then b = v end end
  if Hm[ix][iy] > 0 then cand(Hm[ix][iy]) end
  for _, k in ipairs(crates) do if k.x == ix and k.y == iy then cand(k.z + 1) end end
  for _, g in ipairs(gates) do if g.x == ix and g.y == iy and g.cur > 0.01 then cand(Hm[ix][iy] + g.cur) end end
  for _, k in ipairs(crumbles) do
    if k.x == ix and k.y == iy and (k.state == "ok" or k.state == "shake") then cand(k.z) end
  end
  for _, l in ipairs(lifts) do if l.x == ix and l.y == iy then cand(l.z) end end
  return b
end
local CORNERS = { { -1, -1 }, { 1, -1 }, { 1, 1 }, { -1, 1 }, { 0, 0 } }
local function supportTop(x, y, z)
  local b = -9
  for _, o in ipairs(CORNERS) do b = max(b, topAt(floor(x + o[1] * R0), floor(y + o[2] * R0), z)) end
  return b
end

-- ── 입자 ─────────────────────────────────────────────────────
local function puff(x, y, z, a, vx, vy, life)
  parts[#parts + 1] = { x = x, y = y, z = z, a = a, vx = vx, vy = vy, vz = 0, age = 0, life = life, kind = "dust" }
end
local function spark(x, y, z, vx, vy, vz, life)
  parts[#parts + 1] = { x = x, y = y, z = z, vx = vx, vy = vy, vz = vz, age = 0, life = life, kind = "spark" }
end

-- ── 갱신 ─────────────────────────────────────────────────────
local function smooth(k) return k * k * (3 - 2 * k) end
local function stepWorld()
  for _, l in ipairs(lifts) do
    local oz = l.z
    l.t = l.t + 1
    local p = (l.t % 320) / 320
    local f = p < 0.2 and 0 or p < 0.5 and smooth((p - 0.2) / 0.3) or p < 0.7 and 1 or 1 - smooth((p - 0.7) / 0.3)
    l.z = l.base + (l.top - l.base) * f
    if hero.ground and floor(hero.x) == l.x and floor(hero.y) == l.y and abs(hero.z - oz) < 0.06 then
      local dz = l.z - oz
      if dz ~= 0 then
        local save = l.z; l.z = oz
        local free = not collides(hero.x, hero.y, hero.z + dz)
        l.z = save
        if free then hero.z = hero.z + dz end
      end
    end
  end
  for _, c in ipairs(crates) do
    c.ox = c.ox * 0.72; c.oy = c.oy * 0.72
    if abs(c.ox) < 0.01 then c.ox = 0 end
    if abs(c.oy) < 0.01 then c.oy = 0 end
    if c.oz > 0 then c.oz = max(0, c.oz - 0.14); if c.oz == 0 then puff(c.x + 0.5, c.y + 0.5, c.z, 0.9, 0, 0, 12) end end
  end
  for _, s in ipairs(sws) do
    local top = Hm[s.x][s.y]
    local on = false
    for _, c in ipairs(crates) do if c.x == s.x and c.y == s.y and c.z == top then on = true end end
    if hero.ground and floor(hero.x) == s.x and floor(hero.y) == s.y and abs(hero.z - top) < 0.06 then on = true end
    s.on = on
  end
  for gi, g in ipairs(gates) do
    local open = false
    for _, s in ipairs(sws) do if s.g == gi and s.on then open = true end end
    local target = open and 0 or g.h
    if g.cur > target then g.cur = max(target, g.cur - 0.08)
    elseif g.cur < target then
      local blocked = floor(hero.x) == g.x and floor(hero.y) == g.y
      if not blocked then g.cur = min(target, g.cur + 0.08) end
    end
  end
  for _, c in ipairs(crumbles) do
    local on = hero.ground and abs(hero.z - c.z) < 0.06 and floor(hero.x) == c.x and floor(hero.y) == c.y
    if c.state == "ok" and on then c.state = "shake"; c.t = 0
    elseif c.state == "shake" then
      c.t = c.t + 1
      if c.t > 28 then c.state = "fall"; c.t = 0; puff(c.x + 0.5, c.y + 0.5, c.z - 1, 0.9, 0, 0, 14) end
    elseif c.state == "fall" then
      c.t = c.t + 1
      if c.t > 24 then c.state = "gone"; c.t = 0 end
    elseif c.state == "gone" then
      c.t = c.t + 1
      local inside = hero.x + R0 > c.x and hero.x - R0 < c.x + 1 and hero.y + R0 > c.y and hero.y - R0 < c.y + 1
        and hero.z < c.z + 0.1 and hero.z + HH > c.z - 1
      if c.t > 200 and not inside then c.state = "ok"; c.t = 0 end
    end
  end
end

local function tryPush(dx, dy)
  local fx, fy = floor(hero.x + dx * (R0 + 0.06)), floor(hero.y + dy * (R0 + 0.06))
  local c
  for _, k in ipairs(crates) do
    if k.x == fx and k.y == fy and abs(k.z - hero.z) < 0.06 and k.ox == 0 and k.oy == 0 and k.oz == 0 then c = k; break end
  end
  if not c then return false end
  c.push = c.push + 1
  if c.push < 9 then return true end
  c.push = 0
  local tx, ty = c.x + dx, c.y + dy
  if solid(tx, ty, c.z, c) then return true end
  for _, l in ipairs(lifts) do if l.x == tx and l.y == ty then return true end end
  c.x = tx; c.y = ty; c.ox = -dx; c.oy = -dy
  local z = c.z
  while z > 0 and not solid(tx, ty, z - 1, c) do z = z - 1 end
  if z < c.z then
    c.oz = c.z - z; c.z = z
    if Hm[tx][ty] == 0 and z == 0 then msg = "다리가 생겼다!"; msgT = 90 end
  end
  puff(tx + 0.5 - dx * 0.5, ty + 0.5 - dy * 0.5, c.z, 0.6, 0, 0, 10)
  sfx("push")
  return true
end

local function heroFoot() local cx, cy = projf(hero.x, hero.y, hero.z); return cx, cy + R0 * S end
local function emitScreenDust()
  local fx, fy = heroFoot()
  local mx, my = 0, 0
  if prevFoot then mx, my = fx - prevFoot[1], fy - prevFoot[2] end
  prevFoot = { fx, fy }
  local sp = hypot(mx, my)
  if hero.ground and sp > 0.4 then
    idleT = 0
    if tick % 3 == 0 then
      local bx, by = -mx / sp, -my / sp
      local side = ((tick // 3) % 2 == 1) and 1 or -1
      local wv = hypot(hero.vx, hero.vy); if wv == 0 then wv = 1 end
      local wbx, wby = -hero.vx / wv, -hero.vy / wv
      local wx, wy = hero.x + wbx * R0 - wby * side * R0, hero.y + wby * R0 + wbx * side * R0
      local ex, ey = projf(wx, wy, hero.z)
      sdust[#sdust + 1] = { wx = wx, wy = wy, wz = hero.z, x = ex + (rnd() * 2 - 1), y = ey - 1 + (rnd() - 0.5),
        vx = bx * (0.6 + rnd() * 0.5) + (-by) * side * 0.35, vy = by * (0.6 + rnd() * 0.5) + bx * side * 0.2 - 0.15,
        a = 0.75 + rnd() * 0.2, age = 0, life = 12, idle = false }
    end
  elseif hero.ground then
    idleT = idleT + 1
    if idleT > 20 and idleT % 10 == 0 then
      for _ = 1, 3 do
        local ang = -0.25 + rnd() * (pi + 0.5)
        local c, sn = cos(ang), sin(ang)
        local cx0, cy0 = projf(hero.x, hero.y, hero.z)
        sdust[#sdust + 1] = { wx = hero.x + (c - sn) * 0.3, wy = hero.y + (c + sn) * 0.3, wz = hero.z,
          x = cx0 + c * (10 + rnd() * 5), y = cy0 - 1 + sn * (4 + rnd() * 3), vx = c * 0.6, vy = sn * 0.3 - 0.04,
          a = 0.5 + rnd() * 0.18, age = 0, life = 10, idle = true }
      end
    end
  else
    idleT = 0
  end
end

local function stepParts()
  local keep = {}
  for _, d in ipairs(sdust) do d.age = d.age + 0.2; if d.age < d.life then keep[#keep + 1] = d end end
  sdust = keep
  keep = {}
  for _, p in ipairs(parts) do
    p.age = p.age + 1; p.x = p.x + p.vx; p.y = p.y + p.vy; p.z = p.z + (p.vz or 0)
    if p.kind == "jet" and p.z < p.floor then
      p.z = p.floor; p.vz = 0; p.vx = (rnd() - 0.5) * 0.03; p.vy = (rnd() - 0.5) * 0.03
    end
    if p.age < p.life then keep[#keep + 1] = p end
  end
  parts = keep
end

local function stepHero(jPress, jumpNow)
  local mx, my = 0, 0
  if keys.up then my = my - 1 end
  if keys.down then my = my + 1 end
  if keys.left then mx = mx - 1 end
  if keys.right then mx = mx + 1 end
  if mx ~= 0 and my ~= 0 then mx = mx * 0.7071; my = my * 0.7071 end
  hero.moving = (mx ~= 0 or my ~= 0)
  if hero.moving then
    if abs(mx) >= abs(my) then hero.fx = sign(mx); hero.fy = 0 else hero.fx = 0; hero.fy = sign(my) end
    hero.idle = 0
  else
    hero.idle = hero.idle + 1
  end
  local MAX, acc = 0.062, hero.ground and 0.28 or 0.12
  hero.vx = hero.vx + (mx * MAX - hero.vx) * acc
  hero.vy = hero.vy + (my * MAX - hero.vy) * acc
  if abs(hero.vx) < 0.001 then hero.vx = 0 end
  if abs(hero.vy) < 0.001 then hero.vy = 0 end
  local pushing = false
  for _, ax in ipairs({ "x", "y" }) do
    local d = ax == "x" and hero.vx or hero.vy
    if d ~= 0 then
      local nx = ax == "x" and hero.x + d or hero.x
      local ny = ax == "y" and hero.y + d or hero.y
      local l = hitLift(nx, ny, hero.z)
      if not collides(nx, ny, hero.z) then
        hero.x, hero.y = nx, ny
      elseif hero.ground and l and l.z - hero.z <= 0.3 and not collides(nx, ny, l.z) then
        hero.z = l.z; hero.x, hero.y = nx, ny
      else
        if hero.ground and (ax == "x" and mx ~= 0 or ax == "y" and my ~= 0) then
          pushing = tryPush(ax == "x" and sign(d) or 0, ax == "y" and sign(d) or 0) or pushing
        end
        if ax == "x" then hero.vx = 0 else hero.vy = 0 end
      end
    end
  end
  if not pushing then for _, c in ipairs(crates) do c.push = max(0, c.push - 1) end end
  -- 점프: 코요테 타임 + 입력 버퍼 + 가변 높이
  if hero.ground then hero.coy = 6 elseif hero.coy > 0 then hero.coy = hero.coy - 1 end
  if jPress then hero.jbuf = 6 elseif hero.jbuf > 0 then hero.jbuf = hero.jbuf - 1 end
  if hero.jbuf > 0 and hero.coy > 0 then
    hero.vz = 0.205; hero.ground = false; hero.coy = 0; hero.jbuf = 0; hero.sq = 0.22
    for i = 0, 3 do
      local a = i / 4 * 6.28 + 0.4
      puff(hero.x + cos(a) * 0.3, hero.y + sin(a) * 0.3, hero.z, 0.55, cos(a) * 0.012, sin(a) * 0.012, 9)
    end
    sfx("jump")
  end
  if not jumpNow and hero.vz > 0.07 then hero.vz = hero.vz * 0.6 end
  hero.vz = hero.vz - 0.0145
  hero.hover = false
  if st.hover and jumpNow and hero.vz < 0 and not hero.ground and hero.batt > 0 then
    hero.vz = max(hero.vz, -0.02); hero.batt = max(0, hero.batt - 0.5); hero.hover = true
    if tick % 3 == 0 then
      local sz = supportTop(hero.x, hero.y, hero.z)
      parts[#parts + 1] = { x = hero.x + (rnd() - 0.5) * 0.3, y = hero.y + (rnd() - 0.5) * 0.3, z = hero.z - 0.05,
        vx = 0, vy = 0, vz = -0.03, a = 0.7, age = 0, life = 12, kind = "jet", floor = sz }
    end
  end
  local nz = hero.z + hero.vz
  if collides(hero.x, hero.y, nz) then
    if hero.vz < 0 then
      local top = floor(nz) + 1
      local l = hitLift(hero.x, hero.y, nz)
      if l then top = max(top, l.z) end
      local st2 = supportTop(hero.x, hero.y, hero.z + 0.01)
      if st2 > -9 and st2 <= hero.z + 0.01 then top = max(min(top, hero.z), st2) end
      top = min(top, hero.z)
      if not hero.ground and hero.vz < -0.1 then
        hero.sq = -0.28
        for i = 0, 5 do
          local a = i / 6 * 6.28
          puff(hero.x + cos(a) * 0.32, hero.y + sin(a) * 0.32, top, 0.75, cos(a) * 0.022, sin(a) * 0.022, 12)
        end
      end
      hero.z = top; hero.ground = true
    end
    hero.vz = 0
  else
    hero.z = nz; hero.ground = false
  end
  if hero.ground then
    if not hero.moving and st.hover and hero.batt < 100 then hero.batt = min(100, hero.batt + 0.12) end
    local ix, iy = floor(hero.x), floor(hero.y)
    if Hm[ix] and Hm[ix][iy] and abs(Hm[ix][iy] - hero.z) < 0.06 and Hm[ix][iy] > 0 then
      local special = false
      for _, c in ipairs(crumbles) do if c.x == ix and c.y == iy then special = true end end
      for _, l in ipairs(lifts) do if l.x == ix and l.y == iy then special = true end end
      if not special then lastSafe = { x = ix + 0.5, y = iy + 0.5, z = hero.z } end
    end
  end
  hero.sq = hero.sq * 0.78
  if abs(hero.sq) < 0.01 then hero.sq = 0 end
  emitScreenDust()
  if hero.blink > 0 then hero.blink = hero.blink - 1 elseif hero.idle > 60 and rnd() < 0.006 then hero.blink = 10 end
  -- 셀, 출구, 추락
  for _, c in ipairs(cells) do
    if not c.got and hypot(c.x - hero.x, c.y - hero.y) < 0.6 and abs(c.z + 0.3 - (hero.z + 0.35)) < 0.75 then
      c.got = true; cellsGot = cellsGot + 1
      if st.hover then hero.batt = 100 end
      msg = st.hover and "배터리 셀 획득! 에너지 가득" or "배터리 셀 획득!"; msgT = 80
      for i = 0, 9 do local a = i / 10 * 6.28; spark(c.x, c.y, c.z + 0.4, cos(a) * 0.03, sin(a) * 0.03, 0.02, 16) end
      sfx("cell")
    end
  end
  if hero.ground and floor(hero.x) == exit.x and floor(hero.y) == exit.y and abs(hero.z - Hm[exit.x][exit.y]) < 0.06 then
    phase = "clear"; phaseT = 0; hero.x = exit.x + 0.5; hero.y = exit.y + 0.5
    sfx("clear")
  end
  if hero.z < -2.5 then phase = "fall"; phaseT = 0; msg = "떨어졌다! 다시 해 보자"; msgT = 80; sfx("fall") end
end

-- 논리 한 틱 (1/60 초)
local function step()
  tick = tick + 1
  camUpdate(false)
  local jumpNow = keys.jump
  local jPress = jumpNow and not jumpPrev
  jumpPrev = jumpNow
  if phase == "intro" then
    phaseT = phaseT + 1
    if phaseT > 70 or (phaseT > 20 and jPress) then phase = "play"; msgT = 240 end
    stepWorld(); return
  end
  if phase == "clear" then
    phaseT = phaseT + 1
    hero.z = hero.z + min(0.06, phaseT * 0.002)
    if tick % 2 == 0 then spark(hero.x + (rnd() - 0.5) * 0.6, hero.y + (rnd() - 0.5) * 0.6, hero.z, 0, 0, 0.03, 20) end
    stepParts()
    if phaseT > 70 then phase = "card"; phaseT = 0 end
    return
  end
  if phase == "card" then
    phaseT = phaseT + 1
    if phaseT > 30 and jPress then
      totalCells = totalCells + cellsGot
      if stageIdx < #STAGES then load(stageIdx + 1) else phase = "end"; phaseT = 0 end
    end
    return
  end
  if phase == "end" then
    phaseT = phaseT + 1
    if phaseT > 60 and jPress then totalCells = 0; load(1) end
    return
  end
  if phase == "fall" then
    phaseT = phaseT + 1
    stepParts()
    if phaseT == 30 then
      hero.x, hero.y, hero.z = lastSafe.x, lastSafe.y, lastSafe.z + 0.01
      hero.vx, hero.vy, hero.vz = 0, 0, 0
      hero.ground = true
      hero.batt = st.hover and max(hero.batt, 30) or 0
    end
    if phaseT > 44 then phase = "play" end
    return
  end
  if rotA then
    rotA.t = rotA.t + 1
    local n = ROT_TICKS
    local k = rotA.t / n
    local e = k < 0.5 and 2 * k * k or 1 - ((-2 * k + 2) ^ 2) / 2
    setTH(rotA.d * pi / 2 * e)
    if rotA.t >= n then setTH(0); remap(rotA.d); rotA = nil end
    return
  end
  stepWorld()
  stepHero(jPress, jumpNow)
  stepParts()
  if msgT > 0 then msgT = msgT - 1 end
end

-- ── 그리기 ───────────────────────────────────────────────────
-- 먼지 덩어리: {cx, cy, rx, ry, a} 를 모았다가 fog 한 번 (C 가 밀도를 더해 8×8 Bayer · 결 잡음으로 찍는다)
local FOG, nFog = {}, 0
local function densAdd(cx, cy, rx, ry, amp)
  FOG[nFog + 1], FOG[nFog + 2], FOG[nFog + 3], FOG[nFog + 4], FOG[nFog + 5] = cx, cy, rx, ry, amp
  nFog = nFog + 5
end
local function addDust(p)
  local f = p.age / p.life
  local cx, cy = projf(p.x, p.y, p.z)
  local jet = p.kind == "jet"
  local rx = jet and 2 + 4 * f or 3 + 10 * f ^ 0.7
  local lift = (p.kind == "dust") and 0.5 * p.age * p.age * 0.02 or 0
  densAdd(cx, cy - lift, rx, rx * 0.55, p.a * (1 - f) ^ 1.4)
end
local function addSDust(p)
  local f = p.age / p.life
  local cx, cy = p.x + p.vx * p.age, p.y + p.vy * p.age - 0.036 * p.age * p.age
  local rx = p.idle and 2 + 4 * f ^ 0.7 or 3 + 7 * f ^ 0.7
  local pulse = p.idle and (((tick // 40) % 2 == 0) and 1.25 or 0.8) or 1
  densAdd(cx, cy, rx, rx * 0.55, p.a * (1 - f) ^ 1.4 * pulse)
end
local FOG_OPT = { jitter = 0.35, max = 0.9 }
local function flushDust()
  if nFog == 0 then return end
  for i = #FOG, nFog + 1, -1 do FOG[i] = nil end
  fog(FOG, FOG_OPT)
  nFog = 0
end
local function drawSpark(p)
  local q = proj(p.x, p.y, p.z)
  local x, y = q[1], q[2]
  local s = p.age < p.life * 0.5 and 2 or 1
  line(x - s, y, x + s, y, 1); line(x, y - s, x, y + s, 1)
end

local function heroDir()
  local a, b = hero.fx * CS - hero.fy * SN, hero.fx * SN + hero.fy * CS
  if abs(a) >= abs(b) then return a > 0 and "SE" or "NW" end
  return b > 0 and "SW" or "NE"
end
local heroSnap = nil
local heroAfter = false -- 주인공을 그린 뒤 무엇이든 더 그렸나 (아니면 가려질 수 없다 → 검사 생략)
local function heroXray() -- 블록에 가려지면 체크 무늬 윤곽으로 위치를 보여 준다
  if not heroSnap then return end
  if not heroAfter then heroSnap = nil; return end
  local ink, x0, y0 = heroSnap.sp.ink, heroSnap.x0, heroSnap.y0
  local byte = string.byte
  -- 바뀐 점 비율은 마스크 점 아홉 개에 하나만 보고 어림한다 (Lua 명령 절약)
  local hid, tot = 0, 0
  for _, q in ipairs(HSAMP) do
    local X, Y = x0 + q[1], y0 + q[2]
    if X >= 0 and Y >= 0 and X < W and Y < H then
      tot = tot + 1
      if pget(X, Y) ~= byte(ink, q[3]) - 48 then hid = hid + 1 end
    end
  end
  if tot > 0 and hid / tot > 0.25 then spr("xray", x0, y0) end
  heroSnap = nil
end
local function drawHero()
  -- 공중에 떴을 때만 그림자 (높이 읽기용)
  local stz = supportTop(hero.x, hero.y, hero.z + 0.01)
  if stz > -9 and hero.z - stz > 0.12 and phase ~= "clear" then
    local cx, cy = projf(hero.x, hero.y, stz)
    local k = max(0.4, 1 - (hero.z - stz) * 0.22)
    local rx, ry = 13 * k, 6.5 * k
    for yy = floor(cy - ry), floor(cy + ry) do
      local t = 1 - ((yy + 0.5 - cy) / ry) ^ 2
      if t >= 0 then
        local hw = rx * sqrt(t)
        local xa, xb = ceil(cx - hw - 0.5), floor(cx + hw - 0.5)
        if xa <= xb then line(xa, yy, xb, yy, PAT.m) end
      end
    end
  end
  local name = heroDir() .. "_" .. (hero.blink > 0 and "blink" or "open")
  local sp = HS[name]
  local fx, fy = heroFoot()
  local lift = (hero.ground and not hero.moving and idleT > 8) and 1 + ((idleT // 40) % 2) or 1
  local x0, y0 = round(fx - sp.w / 2), round(fy) - sp.h + 1 - lift
  spr(name, x0, y0)
  heroSnap = { sp = sp, x0 = x0, y0 = y0 }
  heroAfter = false
  if hero.hover then for i = -3, 3 do if (tick + i) % 2 == 0 then pset(round(fx + i * 2), round(fy + 2), 1) end end end
end
local function drawCell(c)
  if c.got then return end
  local it = HS.battery
  local bob = sin(tick / 12 + c.x) * 0.08
  local px, py = projf(c.x, c.y, c.z + 0.15 + bob)
  local x0, y0 = round(px - it.w / 2), round(py) - it.h
  local t = (tick + floor(c.x * 13 + c.y * 7)) % 90 -- 셀마다 다른 때에 반짝인다
  local f = t < 4 * (it.n - 1) and 2 + t // 4 or 1
  spr("battery" .. f, x0, y0)
  if t < 12 then
    local sx, sy, r = x0 + it.w - 1, y0 + 2, t < 6 and 2 or 1
    line(sx - r, sy, sx + r, sy, 1); line(sx, sy - r, sx, sy + r, 1)
  end
end

local function iris(r) -- 화면 가운데 원 밖을 검게
  local cx, cy = 200, 150
  for y = 0, H - 1 do
    local dy = y - cy
    if dy * dy > r * r then line(0, y, W - 1, y, 1)
    else
      local hw = sqrt(r * r - dy * dy)
      local xa, xb = ceil(cx - hw), floor(cx + hw)
      if xa > 0 then line(0, y, xa - 1, y, 1) end
      if xb < W - 1 then line(xb + 1, y, W - 1, y, 1) end
    end
  end
end

local function hud()
  tab(stageIdx .. "  " .. st.name, 6, 6)
  local cs = "배터리 셀 " .. cellsGot .. "/" .. #cells
  tab(cs, W - textW(cs) - 16, 6)
  if st.hover then
    rbox(6, 26, 96, 40, 0)
    txt("에너지", 10, 26)
    local bx, bw = 50, 40
    local fill = round(bw * hero.batt / 100)
    if fill > 0 then rect(bx, 30, fill, 7, hero.batt < 25 and PAT.m or 1, true) end
    line(bx - 1, 29, bx + bw, 29, 1); line(bx - 1, 37, bx + bw, 37, 1)
    pset(bx - 1, 33, 1); pset(bx + bw, 33, 1)
  end
  if phase == "play" and msgT > 0 then
    local tw = textW(msg)
    local x0 = round(200 - tw / 2) - 10
    rbox(x0, 268, x0 + tw + 20, 290, 0, true)
    txt(msg, x0 + 10, 271)
  end
  if phase == "intro" then
    iris(min(260, phaseT * 9))
    if phaseT < 60 then
      local t1, t2 = "스테이지 " .. stageIdx, st.name
      local w = max(textW(t1), textW(t2) * 2) + 40
      rbox(200 - w // 2, 106, 200 + w // 2, 176, 0, true)
      txt(t1, 200 - textW(t1) // 2, 113)
      txtBig(t2, 200 - textW(t2), 133)
    end
  end
  if phase == "fall" and phaseT < 30 and phaseT > 12 then iris(max(0, 260 - phaseT * 14)) end
  if phase == "clear" and phaseT > 40 then iris(max(0, 260 - (phaseT - 40) * 10)) end
  if phase == "card" or phase == "end" then
    cls(1)
    local big = phase == "end" and "모든 스테이지 클리어!" or "스테이지 클리어!"
    txtBig(big, 200 - textW(big), 104, 0)
    local s2
    if phase == "end" then
      local all = 0
      for _, s in ipairs(STAGES) do all = all + #s.cells end
      s2 = "모은 셀 " .. totalCells .. " / " .. all
    else
      s2 = "셀 " .. cellsGot .. " / " .. #cells
    end
    txt(s2, 200 - textW(s2) // 2, 146, 0)
    if (tick >> 5) % 2 == 0 then
      local s3 = phase == "end" and "B: 처음부터" or "B: 다음 스테이지"
      txt(s3, 200 - textW(s3) // 2, 190, 0)
    end
  end
end

-- 화면에 보일 수 있는 칸 기둥의 y 범위 (x 마다). TH = 0 이면 식으로 바로, 돌 때는 방 전체.
-- 화면 x = OX + (x - y)·S,  화면 y = OY + (x + y + 1)·S/2 − z·S  →  x − y 와 x + y 의 범위로 자른다.
local function colRange(x)
  if TH ~= 0 then return 0, N - 1 end
  local dlo, dhi = floor((-2 * S - OX) / S), ceil((W + 2 * S - OX) / S)
  local slo, shi = floor((-3 * S - OY) * 2 / S - 1), ceil((H + 3 * S - OY + MAXH * S) * 2 / S - 1)
  return max(0, x - dhi, slo - x), min(N - 1, x - dlo, shi - x)
end

-- 그릴 것마다 화면 범위 (x0, y0, x1, y1) — 정적 배경 캐시에서 다시 그릴 곳을 고른다. 넉넉하게 (테두리 · 장식 포함).
local function cellBB(x, y, z0, z1) -- 바닥 한 칸 (x, y) ~ (x + 1, y + 1), 높이 z0 ~ z1 인 상자
  local px, top = projf(x + 0.5, y + 0.5, z1)
  local _, bot = projf(x + 0.5, y + 0.5, z0)
  return { px - S - 2, top - S / 2 - 2, px + S + 2, bot + S / 2 + 2 }
end
local function cellItemBB(c)
  local it = HS.battery
  local px, py = projf(c.x, c.y, c.z + 0.15)
  return { px - it.w / 2 - 4, py - it.h - 6, px + it.w / 2 + 5, py + 4 }
end
local function heroBB()
  local fx, fy = heroFoot()
  local b = { fx - 20, fy - 42, fx + 20, fy + 5 }
  local stz = supportTop(hero.x, hero.y, hero.z + 0.01)
  if stz > -9 then
    local cx, cy = projf(hero.x, hero.y, stz)
    b[1] = min(b[1], cx - 15); b[2] = min(b[2], cy - 8); b[3] = max(b[3], cx + 15); b[4] = max(b[4], cy + 8)
  end
  return b
end

-- ── 정적 배경 ────────────────────────────────────────────────
-- 움직이지 않는 것: 바깥 벽 · 구덩이 · 고정 블록 (스위치 · 출구 무늬 포함).
-- 블록마다 그리기 정보 (가려진 면 · 윗 테두리 · 장식) 는 방 모양이 바뀔 때 (load · remap) 한 번만 만든다 (WORLD).
-- 프레임마다는 보이는지 · 깊이만 본다 — 방이 도는 동안 · 캐시를 다시 만들 때 Lua 명령과 새 표를 아낀다.

-- 격자점 투영 캐시: 정수 (x, y) 마다 화면 X (반올림) · z = 0 의 Y (반올림 전). 높이 z 의 Y = round(Y0 − z·S).
-- proj 와 같은 식 · 같은 순서라 값이 점 하나까지 같다. TH · OX · OY 가 바뀌면 다시 (vbegin).
local VX, VY0, VSt = {}, {}, {}
local vstamp, vTH, vOX, vOY = 0, nil, nil, nil
local function vbegin()
  if TH ~= vTH or OX ~= vOX or OY ~= vOY then vstamp = vstamp + 1; vTH, vOX, vOY = TH, OX, OY end
end
-- 방 전체 격자점 (−1 ~ N + 1) 을 한 번에 (도는 중: 칸마다 vcol 을 부르지 않게). rot · round 와 같은 식이라 값도 같다.
local function vfillAll()
  local c = N / 2
  for x = -1, N + 1 do
    local dx = x - c
    local ax, bx = c + dx * CS, c + dx * SN
    local kx = (x + 2) * 64 + 2
    for y = -1, N + 1 do
      local dy = y - c
      local a, b = ax - dy * SN, bx + dy * CS
      local k = kx + y
      VX[k] = floor(OX + (a - b) * S + 0.5); VY0[k] = OY + (a + b) * S / 2; VSt[k] = vstamp
    end
  end
end
local function vcol(x, y) -- 열쇠 (캐시에 채워 둔다)
  local k = (x + 2) * 64 + y + 2
  if VSt[k] ~= vstamp then
    local a, b = rot(x, y)
    VX[k] = round(OX + (a - b) * S); VY0[k] = OY + (a + b) * S / 2; VSt[k] = vstamp
  end
  return k
end

-- 이번 프레임 면 방향 (faceVis 를 블록마다 부르지 않게) — VIS 는 cuboid 위에
local FACEBIT = { N = 1, E = 2, S = 4, W = 8 }
local VISM = 0 -- 이번 프레임 보이는 옆면 비트
local function visBegin()
  VISM = 0
  for _, f in ipairs(FACES) do local v = faceVis(f); VIS[f] = v; if v then VISM = VISM | FACEBIT[f] end end
end

-- 한 칸 정육면체 (정수 자리) — cuboid · cube0 과 같은 그림, 꼭짓점은 캐시에서, 면 테두리는 poly 외곽선 한 번
local FP = { {}, {}, {} }          -- 보이는 면 점 (8 개씩)
local TP = {}                      -- 윗면 점
local VF, VFL = {}, {}             -- 보이는 면 이름 · 장식에 넘기는 목록
local FACE_CI = { N = { 1, 2 }, E = { 2, 3 }, S = { 3, 4 }, W = { 4, 1 } } -- 면 = 기둥 c1 → c2 (아래 CX · CB · CT 번호)
local CX, CB, CT4 = {}, {}, {}
-- 서 있는 방, 장식 없는 블록 한 칸을 통째로 스프라이트 한 장 (49×49, 기준점 T2 가 가운데) 으로 — 아래 TH = 0 길과 같은 점:
-- 면 스프라이트 (원점이 4 의 배수만큼 떨어져 회색 무늬도 같다) 를 겹치고, 윤곽 · 윗 테두리는 C line 과 같은 Bresenham.
-- 모양 (무늬 · 보이는 면 · 윗 테두리) 마다 하나, o (같은 모양끼리 나눠 쓰는 표) 에 기억한다.
local cubeS, compSprite
do -- (메인 청크의 지역 변수 한도 200 을 넘지 않게 블록 안에)
local COMP, nComp = {}, 0
compSprite = function(o)
  local hide = o.hide or EMPTY
  local showE = o.right and not hide.E
  local showS = o.left and not hide.S
  local hasTop = o.top and not hide.T
  if not (showE or showS or hasTop) then o.cs = false; return false end
  local te = o.topEdges
  local tN, tE, tS, tW = not te or te.N, not te or te.E, not te or te.S, not te or te.W
  local key = (showE and o.right or "-") .. (showS and o.left or "-") .. (hasTop and o.top or "-")
    .. (hasTop and ((tN and 8 or 0) + (tE and 4 or 0) + (tS and 2 or 0) + (tW and 1 or 0)) or "") .. (o.win and "w" or "")
  local cs = COMP[key]
  if cs == nil then
    local G, DOTS = {}, string.rep(".", 49)
    for r = 1, 49 do G[r] = DOTS end
    local function put(sp) -- 스프라이트 줄 겹치기 (볼록이라 줄마다 '.' 아닌 한 토막, '.' 은 투명)
      for r, row in ipairs(sp.rows) do
        local a = row:find("[^.]")
        if a then
          local b = #row - (row:reverse():find("[^.]")) + 1
          local gr, c0 = sp.oy + r + 24, sp.ox + 24 + a -- G 줄 · 시작 칸 (1 부터)
          local g = G[gr]
          G[gr] = g:sub(1, c0 - 1) .. row:sub(a, b) .. g:sub(c0 + b - a + 1)
        end
      end
    end
    local function seg(x0, y0, x1, y1) -- m42_line 과 같은 점
      local dx, sx = abs(x1 - x0), x0 < x1 and 1 or -1
      local dy, sy = -abs(y1 - y0), y0 < y1 and 1 or -1
      local err = dx + dy
      while true do
        local g, c = G[y0 + 25], x0 + 25
        G[y0 + 25] = g:sub(1, c - 1) .. "#" .. g:sub(c + 1)
        if x0 == x1 and y0 == y1 then break end
        local e2 = 2 * err
        if e2 >= dy then err = err + dy; x0 = x0 + sx end
        if e2 <= dx then err = err + dx; y0 = y0 + sy end
      end
    end
    if showE then put(faceSprite("E", o.right)) end
    if showS then put(faceSprite("S", o.left)) end
    if hasTop then put(faceSprite("T", o.top)) end
    if o.win then -- 벽 창 (fdecal u 0.3 ~ 0.7, v 0.25 ~ 0.75, 검정): 면 위 점을 T2 상대로 (proj 반올림과 같다)
      local function wp(f, u, v)
        if f == "E" then return { floor((1 - u) * S + 0.5), floor((u - 1) * S / 2 - (v - 1) * S + 0.5) } end
        return { floor(-u * S + 0.5), floor(-u * S / 2 - (v - 1) * S + 0.5) }
      end
      for _, f in ipairs({ "E", "S" }) do
        if (f == "E" and showE) or (f == "S" and showS) then
          put(polySprite("win" .. f, { wp(f, 0.3, 0.25), wp(f, 0.7, 0.25), wp(f, 0.7, 0.75), wp(f, 0.3, 0.75) }, "k"))
        end
      end
    end
    if showE then seg(24, 12, 0, 24); seg(0, 24, 0, 0); seg(0, 0, 24, -12); seg(24, -12, 24, 12) end
    if showS then seg(0, 24, -24, 12); seg(-24, 12, -24, -12); seg(-24, -12, 0, 0); seg(0, 0, 0, 24) end
    if hasTop then
      if tN then seg(0, -24, 24, -12) end
      if tE then seg(24, -12, 0, 0) end
      if tS then seg(0, 0, -24, -12) end
      if tW then seg(-24, -12, 0, -24) end
    end
    local rows = G
    nComp = nComp + 1
    cs = "cb" .. nComp
    sprite(cs, rows)
    COMP[key] = cs
  end
  o.cs = cs
  return cs
end

cubeS = function(x, y, z, o)
  local hide = o.hide or EMPTY
  if TH == 0 and (not o.deco or o.win) then
    local cs = o.cs
    if cs == nil then cs = compSprite(o) end
    if cs then
      local kc = vcol(x + 1, y + 1)
      spr(cs, VX[kc] - 24, floor(VY0[kc] - (z + 1) * S + 0.5) - 24)
    end
    return
  end
  if TH == 0 then
    -- cube0 과 같다 (면 스프라이트)
    local showE = o.right and not hide.E
    local showS = o.left and not hide.S
    local hasTop = o.top and not hide.T
    if not (showE or showS or hasTop) then return end
    local kc = vcol(x + 1, y + 1)
    local px, py = VX[kc], floor(VY0[kc] - (z + 1) * S + 0.5)
    local s
    if showE then s = faceSprite("E", o.right); spr(s.name, px + s.ox, py + s.oy) end
    if showS then s = faceSprite("S", o.left); spr(s.name, px + s.ox, py + s.oy) end
    if hasTop then s = faceSprite("T", o.top); spr(s.name, px + s.ox, py + s.oy) end
    if o.deco then o.deco(showE and showS and FAST_VIS_ES or showE and FAST_VIS_E or showS and FAST_VIS_S or EMPTY) end
    local T0x, T0y, T1x, T1y, T3x, T3y = px, py - 24, px + 24, py - 12, px - 24, py - 12
    local p = FP[1]
    if showE then p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8] = px + 24, py + 12, px, py + 24, px, py, T1x, T1y; poly(p, 1) end
    if showS then p[1], p[2], p[3], p[4], p[5], p[6], p[7], p[8] = px, py + 24, px - 24, py + 12, T3x, T3y, px, py; poly(p, 1) end
    if hasTop then
      local te = o.topEdges
      if not te or te.N then line(T0x, T0y, T1x, T1y, 1) end
      if not te or te.E then line(T1x, T1y, px, py, 1) end
      if not te or te.S then line(px, py, T3x, T3y, 1) end
      if not te or te.W then line(T3x, T3y, T0x, T0y, 1) end
    end
    return
  end
  -- 도는 중 (cuboid 와 같다)
  local n = 0
  for fi = 1, 4 do
    local f = FACES[fi]
    if not hide[f] then
      local s = VIS[f]
      if s then
        local k = (s == "R") and o.right or o.left
        if k then n = n + 1; VF[n] = f; VFL[n] = k end
      end
    end
  end
  local hasTop = o.top and not hide.T
  if n == 0 and not hasTop then return end
  -- 기둥 네 개 (x, y) (x+1, y) (x+1, y+1) (x, y+1) 의 화면 X · 아래 Y · 위 Y 를 한 번씩만 (// 1 = floor, 명령 하나)
  local zb, zt = z * S, (z + 1) * S
  -- 네 기둥 열쇠: buildStatic 이 격자점을 이번 프레임 캐시에 모두 채워 두었다 (vfillAll, vcol 과 같은 열쇠)
  local k1 = (x + 2) * 64 + y + 2
  local k2, k3, k4 = k1 + 64, k1 + 65, k1 + 1
  local y1, y2, y3, y4 = VY0[k1], VY0[k2], VY0[k3], VY0[k4]
  CX[1], CX[2], CX[3], CX[4] = VX[k1], VX[k2], VX[k3], VX[k4]
  CB[1], CB[2], CB[3], CB[4] = (y1 - zb + 0.5) // 1, (y2 - zb + 0.5) // 1, (y3 - zb + 0.5) // 1, (y4 - zb + 0.5) // 1
  CT4[1], CT4[2], CT4[3], CT4[4] = (y1 - zt + 0.5) // 1, (y2 - zt + 0.5) // 1, (y3 - zt + 0.5) // 1, (y4 - zt + 0.5) // 1
  for i = 1, n do
    local c = FACE_CI[VF[i]]
    local c1, c2 = c[1], c[2]
    local p = FP[i]
    p[1], p[2], p[3], p[4] = CX[c1], CB[c1], CX[c2], CB[c2]
    p[5], p[6], p[7], p[8] = CX[c2], CT4[c2], CX[c1], CT4[c1]
    poly(p, PAT[VFL[i]], true)
  end
  if hasTop then
    TP[1], TP[2], TP[3], TP[4] = CX[1], CT4[1], CX[2], CT4[2]
    TP[5], TP[6], TP[7], TP[8] = CX[3], CT4[3], CX[4], CT4[4]
    poly(TP, PAT[o.top], true)
  end
  if o.deco then
    local fs = {}
    for i = 1, n do fs[i] = VF[i] end
    o.deco(fs)
  end
  for i = 1, n do poly(FP[i], 1) end
  if hasTop then
    local te = o.topEdges
    if not te or te.N then line(TP[1], TP[2], TP[3], TP[4], 1) end
    if not te or te.E then line(TP[3], TP[4], TP[5], TP[6], 1) end
    if not te or te.S then line(TP[5], TP[6], TP[7], TP[8], 1) end
    if not te or te.W then line(TP[7], TP[8], TP[1], TP[2], 1) end
  end
end
end
local function drawStatic(it) cubeS(it.x, it.y, it.z, it.o) end
local function drawPit(it)
  local x, y, z = it.x, it.y, -0.6
  if TH == 0 then -- 윗면 스프라이트 (무늬가 화면이 아니라 칸에 붙는다 → 카메라를 밀어도 같은 그림)
    local kc = vcol(x + 1, y + 1)
    local s = faceSprite("T", "d")
    spr(s.name, VX[kc] + s.ox, floor(VY0[kc] - z * S + 0.5) + s.oy)
    return
  end
  local ka, kb, kc, kd = vcol(x, y), vcol(x + 1, y), vcol(x + 1, y + 1), vcol(x, y + 1)
  local zs = z * S
  TP[1], TP[2] = VX[ka], floor(VY0[ka] - zs + 0.5)
  TP[3], TP[4] = VX[kb], floor(VY0[kb] - zs + 0.5)
  TP[5], TP[6] = VX[kc], floor(VY0[kc] - zs + 0.5)
  TP[7], TP[8] = VX[kd], floor(VY0[kd] - zs + 0.5)
  poly(TP, PAT.d, true)
end

local WORLD = nil -- { walls = { W = {...}, N =, E =, S = }, pits = {...}, cols = { [x] = { 블록 ... } } }
local WH = 3      -- 바깥 벽 높이
local WGEN = 0 -- 방 모양 세대 (load · remap 마다) — 정적 목록 열쇠에
-- 방 모양이 바뀌면 (load · remap) 옛 블록 표 · 정적 목록은 버리고 한 번 모아 치운다: 새 표를 만들 때 옛 것과 겹쳐
-- 힙 최고가 GC 때를 따라 흔들리지 않게 (도는 동안 쓰레기가 적으면 GC 가 늦게 돌아 900 KB 를 넘었다)
-- 옛 블록 표는 버리지 않고 모아 두었다가 새 방에 다시 쓴다 (방을 돌릴 때마다 수백 개 — 쓰레기가 한 번에 200 KB 넘게 생겨 힙 최고가 튀었다)
local IPOOL, nIPOOL = {}, 0
local function recycle(list) for _, it in ipairs(list) do nIPOOL = nIPOOL + 1; IPOOL[nIPOOL] = it end end
local function newItem(x, y, z, o, f, top, hide, pit)
  local it
  if nIPOOL > 0 then it = IPOOL[nIPOOL]; IPOOL[nIPOOL] = nil; nIPOOL = nIPOOL - 1 else it = {} end
  it.x, it.y, it.z, it.o, it.f, it.top, it.hide, it.pit = x, y, z, o, f, top, hide, pit
  return it
end
resetWorld = function()
  if WORLD then
    for _, l in pairs(WORLD.walls) do recycle(l) end
    recycle(WORLD.pits)
    for _, l in pairs(WORLD.cols) do recycle(l) end
  end
  WORLD = nil; WGEN = WGEN + 1
end
local function buildWorld()
  local w = { walls = {}, pits = {}, cols = {} }
  local WO = {} -- 창 없는 벽 그리기 정보 (높이마다 하나)
  -- 바깥 벽: z = 1 줄에 한 칸 걸러 검은 창
  for _, side in ipairs({ "W", "N", "E", "S" }) do
    local list = {}
    for i = -1, N do
      local wx = side == "W" and -1 or side == "E" and N or i
      local wy = side == "N" and -1 or side == "S" and N or i
      local skip = (side == "W" or side == "E") and (i < 0 or i >= N)
      if not skip then
        for z = 0, WH - 1 do
          local o
          if z == 1 and (i + 100) % 2 == 0 then
            o = { top = false, left = "l", right = "l", hide = { T = true }, win = true,
              deco = function(vis) for _, f in ipairs(vis) do fdecal(wx, wy, z, 1, 1, 1, f, 0.3, 0.7, 0.25, 0.75, "k") end end }
          else
            o = WO[z]
            if not o then o = { top = z == WH - 1 and "w" or false, left = "l", right = "l", hide = { T = z < WH - 1 } }; WO[z] = o end
          end
          list[#list + 1] = newItem(wx, wy, z, o, drawStatic)
        end
      end
    end
    w.walls[side] = list
  end
  -- 구덩이 · 고정 블록
  local swAt = {}
  for _, s in ipairs(sws) do swAt[s.x * 64 + s.y] = s end
  -- 가림 · 윗 테두리 · 그리기 정보 표는 같은 모양끼리 나눠 쓴다 (읽기만 한다) — 명령 · 메모리 절약
  local HIDE, TE, OS = {}, {}, {}
  for x = 0, N - 1 do
    local col = {}
    local HmW, HmX, HmE = Hm[x - 1], Hm[x], Hm[x + 1] -- 방 밖 = 높이 0
    for y = 0, N - 1 do
      local hgt = HmX[y]
      if hgt == 0 then w.pits[#w.pits + 1] = newItem(x, y, nil, nil, drawPit, nil, nil, true) end
      -- occ(…, z) = z < 이웃 높이
      local hE, hW = x + 1 < N and HmE[y] or 0, x > 0 and HmW[y] or 0
      local hS, hN = y + 1 < N and HmX[y + 1] or 0, y > 0 and HmX[y - 1] or 0
      -- 가장 낮은 이웃보다 아래 블록은 옆면이 다 가려지고 윗면도 없다 (탑 안쪽) — 거기서부터 본다
      local z0 = min(hE, hW, hS, hN, hgt - 1)
      for z = max(z0, 0), hgt - 1 do
        local top = z + 1 >= hgt
        local oE, oW, oS, oN = z < hE, z < hW, z < hS, z < hN
        -- 모든 면이 늘 가려진 블록 (탑 안쪽) 은 넣지 않는다
        if top or not (oE and oW and oS and oN) then
          local hk = (top and 16 or 0) + (oE and 8 or 0) + (oW and 4 or 0) + (oS and 2 or 0) + (oN and 1 or 0)
          local hide = HIDE[hk]
          if not hide then
            hide = { T = not top, E = oE, W = oW, S = oS, N = oN,
              m = (oN and 0 or 1) + (oE and 0 or 2) + (oS and 0 or 4) + (oW and 0 or 8) } -- 안 가린 옆면 비트 (FACEBIT)
            HIDE[hk] = hide
          end
          local tN, tE, tS, tW = not oN or z + 1 < hN, not oE or z + 1 < hE, not oS or z + 1 < hS, not oW or z + 1 < hW
          local tk = (tN and 8 or 0) + (tE and 4 or 0) + (tS and 2 or 0) + (tW and 1 or 0)
          local te = TE[tk]
          if not te then te = { N = tN, E = tE, S = tS, W = tW }; TE[tk] = te end
          local sw = (z == hgt - 1) and swAt[x * 64 + y] or nil
          local isExit = exit.x == x and exit.y == y and z == hgt - 1
          local scratch = (x * 7 + y * 3 + z) % 5 == 0
          local deco = nil
          if top and (sw or isExit or scratch) then
            deco = function()
              if sw and TH == 0 then
                local sp, q = insetSprite(0.2, sw.on and "m" or "k"), proj(x + 1, y + 1, z + 1)
                spr(sp.name, q[1] + sp.ox, q[2] + sp.oy)
              elseif sw then
                local s = 0.2
                fillPoly({ proj(x + s, y + s, z + 1), proj(x + 1 - s, y + s, z + 1), proj(x + 1 - s, y + 1 - s, z + 1), proj(x + s, y + 1 - s, z + 1) }, sw.on and "m" or "k")
              elseif isExit then
                for _, s in ipairs({ 0.12, 0.26, 0.38 }) do
                  local p = { proj(x + s, y + s, z + 1), proj(x + 1 - s, y + s, z + 1), proj(x + 1 - s, y + 1 - s, z + 1), proj(x + s, y + 1 - s, z + 1) }
                  for i = 1, 4 do ln(p[i], p[i % 4 + 1]) end
                end
              else
                local q = proj(x + 0.3, y + 0.6, z + 1)
                line(q[1], q[2], q[1] + 3, q[2] + 1, 1)
              end
            end
          end
          local o
          if deco then o = { top = top and "w" or false, right = "m", left = "l", hide = hide, topEdges = te, deco = deco }
          else
            local ok = hk * 16 + tk
            o = OS[ok]
            if not o then o = { top = top and "w" or false, right = "m", left = "l", hide = hide, topEdges = te }; OS[ok] = o end
          end
          col[#col + 1] = newItem(x, y, z, o, drawStatic, top, hide)
        end
      end
    end
    w.cols[x] = col
  end
  WORLD = w
end

-- 방이 도는 동안 이번 프레임에 그릴 정적인 것 (화면 안) 을 push(nil, 깊이, 그리기, 인자) 로.
local function buildStatic(push)
  if not WORLD then buildWorld() end
  vbegin(); visBegin()
  vfillAll() -- cubeS 가 쓰는 격자점 전부
  -- 바깥 벽: 지금 화면에서 먼 쪽 두 변
  local OUT = { W = { -1, 0 }, N = { 0, -1 }, E = { 1, 0 }, S = { 0, 1 } }
  for _, side in ipairs({ "W", "N", "E", "S" }) do
    local o = OUT[side]
    local a, b = o[1] * CS - o[2] * SN, o[1] * SN + o[2] * CS
    if a + b <= -0.02 then
      local list = WORLD.walls[side]
      local onCol = nil -- 칸 (wx, wy) 마다 한 번: 화면 안인가 · 깊이 바탕
      local cx, cy, cab, cpx, cq0
      for _, it in ipairs(list) do
        if it.x ~= cx or it.y ~= cy then
          cx, cy = it.x, it.y
          local p, q = rot(cx + 0.5, cy + 0.5)
          cab = p + q
          cpx, cq0 = OX + (p - q) * S, OY + (p + q) * S / 2
          local qy = cq0 - 1.5 * S
          onCol = cpx > -2 * S and cpx < W + 2 * S and qy > -4 * S and qy < H + 3 * S
        end
        if onCol then
          local z = it.z
          push(nil, cab + z + 0.5, drawStatic, it)
        end
      end
    end
  end
  -- 구덩이 바닥 (깊은 어둠)
  for _, it in ipairs(WORLD.pits) do
    local x, y = it.x, it.y
    local ya, yb = colRange(x)
    if y >= ya and y <= yb then
      local p, q = rot(x + 0.5, y + 0.5)
      local cpx, cq = OX + (p - q) * S, OY + (p + q) * S / 2 - -0.6 * S
      if cpx > -2 * S and cpx < W + 2 * S and cq > -3 * S and cq < H + 3 * S then
        local bridged = false
        for _, c in ipairs(crates) do if c.x == x and c.y == y and c.z == 0 then bridged = true end end
        if not bridged then
          push(nil, p + q + -1, drawPit, it)
        end
      end
    end
  end
  -- 고정 블록
  for x = 0, N - 1 do
    local ya, yb = colRange(x)
    local cy, cpx, cq0, cab, colOn = nil
    for _, it in ipairs(WORLD.cols[x]) do
      local y = it.y
      if y >= ya and y <= yb then
        if y ~= cy then
          cy = y
          local p, q = rot(x + 0.5, y + 0.5)
          cab = p + q
          cpx, cq0 = OX + (p - q) * S, OY + (p + q) * S / 2
          -- 기둥째 화면 밖이면 건너뛴다
          colOn = not (cpx < -2 * S or cpx > W + 2 * S or cq0 < -3 * S or cq0 - Hm[x][y] * S > H + 3 * S)
        end
        if colOn then
          local any = it.top or (it.hide.m & VISM) ~= 0
          local z = it.z
          local qz = cq0 - (z + 0.5) * S
          if any and cpx > -2 * S and cpx < W + 2 * S and qz > -3 * S and qz < H + 3 * S then
            push(nil, cab + (z + 0.5), drawStatic, it)
          end
        end
      end
    end
  end
end

local CRT = {} -- 상자 윗면 안쪽 사각형 점
-- 움직이는 것: 출구 빛 · 문 · 무너지는 발판 · 리프트 · 상자 · 배터리 · 먼지 · 불꽃 · 주인공.
-- push(범위, 깊이, 그리기, 주차 열쇠, 깊이 z) — 주차 열쇠가 있으면 지금 가만히 있는 것: 그 열쇠 (모습) 가 그대로인 동안
-- 배경에 같이 그려 두고 다시 그리지 않는다. 회색 poly 무늬도 세상에 붙어 있어 (render 의 pattern_origin) 카메라가 움직여도 그대로.
local function buildDynamic(push)
  -- 출구 빛기둥: 위로 60 px 점묘
  do
    local z0 = Hm[exit.x][exit.y]
    local bq = proj(exit.x + 0.5, exit.y + 0.5, z0)
    push({ bq[1] - 11, bq[2] - 62, bq[1] + 11, bq[2] + 1 }, depth(exit.x + 0.5, exit.y + 0.5, z0 + 0.2), function()
      local q = proj(exit.x + 0.5, exit.y + 0.5, z0)
      local cx, cy = q[1], q[2]
      local hgt = 60
      spr("beam" .. (cx - 9 + cy - hgt + (tick >> 1)) % 7, cx - 9, cy - hgt)
      for k = 0, 3 do local ph = ((tick + k * 15) % 60) / 60; pset(cx - 6 + k * 4, round(cy - ph * hgt), 1) end
    end)
  end
  -- 문
  for gi, g in ipairs(gates) do
    local z0 = Hm[g.x][g.y]
    if g.cur > 0.01 then
      push(cellBB(g.x, g.y, z0, z0 + g.cur), depth(g.x + 0.5, g.y + 0.5, z0 + g.cur / 2), function()
        cuboid(g.x, g.y, z0, 1, 1, g.cur, { top = "m", right = "d", left = "m", deco = function(vis)
          for _, f in ipairs(vis) do for u = 0.25, 0.75, 0.25 do fline(g.x, g.y, z0, 1, 1, g.cur, f, u, 0, u, 1) end end
        end })
      end, "g" .. gi .. ":" .. g.cur)
    end
  end
  -- 무너지는 발판
  for ci, c in ipairs(crumbles) do
    if c.state ~= "gone" then
      local dz = c.state == "fall" and c.t * c.t * 0.006 or 0
      local jx = c.state == "shake" and (((tick >> 1) % 2 == 1) and 0.04 or -0.04) or 0
      push(cellBB(c.x, c.y, c.z - 1 - dz, c.z - dz), depth(c.x + 0.5, c.y + 0.5, c.z - 0.5 - dz), function()
        cuboid(c.x + jx, c.y, c.z - 1 - dz, 1, 1, 1, { top = c.state == "fall" and "m" or "w", right = "m", left = "l", deco = function()
          local X, Y, Z = c.x + jx, c.y, c.z - dz
          local mx, my = projr(X + 0.45, Y + 0.5, Z) -- 금: 가운데에서 세 갈래
          local ax, ay = projr(X + 0.2, Y + 0.3, Z); line(ax, ay, mx, my, 1)
          ax, ay = projr(X + 0.4, Y + 0.8, Z); line(mx, my, ax, ay, 1)
          ax, ay = projr(X + 0.8, Y + 0.45, Z); line(mx, my, ax, ay, 1)
        end })
      end, c.state == "ok" and "k" .. ci or nil)
    end
  end
  -- 리프트: 가는 기둥 + 두께 0.3 발판
  for li, l in ipairs(lifts) do
    push(cellBB(l.x, l.y, min(Hm[l.x][l.y], l.z - 0.3), l.z), depth(l.x + 0.5, l.y + 0.5, l.z - 0.15), function()
      local base = Hm[l.x][l.y]
      cuboid(l.x + 0.42, l.y + 0.42, base, 0.16, 0.16, max(0.01, l.z - 0.3 - base), { top = false, left = "k", right = "k" })
      cuboid(l.x, l.y, l.z - 0.3, 1, 1, 0.3, { top = "w", left = "k", right = "d" })
    end, "l" .. li .. ":" .. l.z)
  end
  -- 상자
  for ci, c in ipairs(crates) do
    local X, Y, Z = c.x + c.ox, c.y + c.oy, c.z + c.oz
    push(cellBB(X, Y, Z, Z + 1), depth(c.x + 0.5, c.y + 0.5, c.z + 0.5) + 0.01, function()
      cuboid(X, Y, Z, 1, 1, 1, { top = "w", left = "l", right = "m", deco = function(vis)
        for _, f in ipairs(vis) do
          fline(X, Y, Z, 1, 1, 1, f, 0.12, 0.12, 0.88, 0.88)
          fline(X, Y, Z, 1, 1, 1, f, 0.12, 0.88, 0.88, 0.12)
        end
        local p = CRT
        p[1], p[2] = projr(X + 0.16, Y + 0.16, Z + 1); p[3], p[4] = projr(X + 0.84, Y + 0.16, Z + 1)
        p[5], p[6] = projr(X + 0.84, Y + 0.84, Z + 1); p[7], p[8] = projr(X + 0.16, Y + 0.84, Z + 1)
        poly(p, PAT.w, true)
        poly(p, 1)
      end })
    end, (c.ox == 0 and c.oy == 0 and c.oz == 0) and "c" .. ci .. ":" .. X .. "," .. Y .. "," .. Z or nil)
  end
  for _, c in ipairs(cells) do push(cellItemBB(c), depth(c.x, c.y, c.z + 0.4), function() drawCell(c) end) end
  -- 주인공 깊이: 서 있는 방 (TH = 0) 에서는 칸으로 — 발 높이 h 아래 블록 (앞 칸 · 앞 대각선 칸 바닥까지, 깊이 ≤ 칸 + h + 2.5) 보다
  -- 뒤에, 발 높이 이상 앞 블록 (깊이 ≥ 칸 + h + 2.5) 보다 앞에 그린다. 깊이가 같으면 블록 z 로 (hz = h − 0.5, drawMerged).
  -- 가운데 깊이 + 0.45 로 하면 칸 안 자리에 따라 발 아래 앞 바닥 윗면이 주인공 아랫부분을 덮었다.
  local hk, hz = depth(hero.x, hero.y, hero.z) + 0.45, nil
  if TH == 0 then
    local a, b = rot(hero.x, hero.y)
    local h = floor(hero.z + 0.01)
    hk, hz = floor(a) + floor(b) + h + 2.5, h - 0.5
  end
  -- 먼지: 주인공 뒤 · 앞 두 묶음, 묶음마다 밀도장 한 장으로 모아 한 번에 디더
  do
    local hd = depth(hero.x, hero.y, hero.z) -- 앞 · 뒤 나누기는 실제 깊이로, 그리는 깊이는 주인공 (hk) 바로 앞 · 뒤
    local groups = { {}, {} }
    for _, p in ipairs(parts) do
      if p.kind ~= "spark" then
        local d = depth(p.x, p.y, p.z)
        local g = groups[d < hd and 1 or 2]
        local cx, cy = projf(p.x, p.y, p.z)   -- 범위는 addDust 와 같은 식 (반지름 최대 13, 떠오름 lift)
        if p.kind == "dust" then cy = cy - 0.5 * p.age * p.age * 0.02 end
        g[#g + 1] = { d = d, f = function() addDust(p) end, b = { cx - 17, cy - 11, cx + 17, cy + 12 } }
      end
    end
    for _, p in ipairs(sdust) do
      local d = depth(p.wx, p.wy, p.wz)
      local g = groups[d < hd and 1 or 2]
      local cx, cy = p.x + p.vx * p.age, p.y + p.vy * p.age - 0.036 * p.age * p.age
      g[#g + 1] = { d = d, f = function() addSDust(p) end, b = { cx - 14, cy - 9, cx + 15, cy + 10 } }
    end
    for gi, g in ipairs(groups) do
      if #g > 0 then
        local k = -1e9
        local gb = { 1e9, 1e9, -1e9, -1e9 }
        for _, e in ipairs(g) do
          if e.d > k then k = e.d end
          gb[1] = min(gb[1], e.b[1]); gb[2] = min(gb[2], e.b[2]); gb[3] = max(gb[3], e.b[3]); gb[4] = max(gb[4], e.b[4])
        end
        k = k + 0.1
        push(gb, gi == 1 and min(k, hk - 0.01) or max(k, hk + 0.01), function()
          for _, e in ipairs(g) do e.f() end
          flushDust()
        end)
      end
    end
  end
  for _, p in ipairs(parts) do if p.kind == "spark" then local q = proj(p.x, p.y, p.z); push({ q[1] - 4, q[2] - 4, q[1] + 4, q[2] + 4 }, depth(p.x, p.y, p.z) + 0.2, function() drawSpark(p) end) end end
  if phase ~= "fall" or phaseT >= 30 or phaseT % 4 < 2 then push(heroBB(), hk, drawHero, nil, hz) end
end

-- 정적 배경 캐시: 방이 서 있으면 (TH = 0) 정적 목록 (세계 좌표 = OX, OY 가 0 일 때의 화면 좌표, 그리는 순서) 을
-- 스위치 · 구덩이를 메운 상자 · 방 모양이 그대로인 동안 한 번만 만들고, 32 px 칸 (GRID) 으로 나눠 둔다.
-- 배경 화면 한 장 (screen_save) 은 카메라가 정수 점만큼 움직이면 screen_load(dx, dy) 로 밀고 드러난 띠만 그린다
-- (정적 그림은 모두 정수 좌표 · 스프라이트 무늬라 밀어도 점 하나까지 같다).
-- 그 위에 움직이는 것들의 범위만 clip 해서 (정적 + 움직이는 것) 을 깊이 순서로 다시 그린다 → 전체를 그린 것과 같다.
local function staticKey()
  local t = { WGEN }
  for _, s in ipairs(sws) do t[#t + 1] = s.on and 1 or 0 end
  for _, c in ipairs(crates) do if c.z == 0 then t[#t + 1] = c.x * 64 + c.y end end
  return table.concat(t, ",")
end
local function bbHit(a, b) return a[1] <= b[3] and b[1] <= a[3] and a[2] <= b[4] and b[2] <= a[4] end
-- 깊이 k, 같으면 z (정적 = 블록 z, 구덩이 −1 · 움직이는 것 = kz, 없으면 정적 다음), 같으면 넣은 순 — drawMerged 와 같은 순서.
-- 깊이 (x + y + z) 가 같은 블록끼리는 화면에서 겹치지 않아 z 로 줄 세워도 그림은 같다.
local ZDYN = 1e9
local function tieZ(t) if t.kz then return t.kz end local a = t.a; return a and a.z or -1 end
local function byK(a, b)
  if a.k ~= b.k then return a.k < b.k end
  local za, zb = tieZ(a), tieZ(b)
  if za ~= zb then return za < zb end
  return a.i < b.i
end

local render
;(function() -- 배경 · 영역 다시 그리기 (메인 청크의 지역 변수 한도 200 을 넘지 않게 함수 안에)
local saveOX, saveOY = nil, nil -- 둔 배경 화면의 카메라 (nil = 없음)
local SLgen = 0
-- 정적 목록: WORLD 의 벽 · 구덩이 · 블록을 그리는 순서 j 로, 항목마다 값은 j 로 찾는 배열에 (블록 표에 칸을 더하지 않는다 —
-- 표마다 해시가 두 배로 자라며 옛 것이 쓰레기가 되어 방을 돌린 뒤 힙이 200 KB 넘게 튀었다). 배열은 다시 쓴다.
-- SIT 항목 · SK 깊이 · SZ z (구덩이 −1) · SY0 · SY1 세계 세로 범위 · SS 통스프라이트 이름 (없으면 false) · SWX · SWY 그 자리
local SIT, SK, SZ, SY0, SY1, SS, SWX, SWY = {}, {}, {}, {}, {}, {}, {}, {}
local function buildStaticList(key)
  if not WORLD then buildWorld() end
  SLgen = SLgen + 1
  local gen = SLgen
  -- buildStatic 과 같은 것 · 같은 넣는 순서 (먼 벽 W · N, 메우지 않은 구덩이, 보이는 면이 있는 블록).
  -- 깊이 k 는 0.5 의 배수라 2k 칸 · 그 안 z 칸 (구덩이 = −1) 에 넣는 순서대로 담으면 (깊이, z, 넣은 순) 정렬 (byK) 과 같다.
  local bk, bz, lo, hi = {}, {}, 1e9, -1e9
  local function add(it, q)
    local zi = (it.z or -1) + 2
    local b = bk[q]
    if not b then b = {}; bk[q] = b; bz[q] = 0; if q < lo then lo = q end; if q > hi then hi = q end end
    local l = b[zi]
    if not l then l = {}; b[zi] = l; if zi > bz[q] then bz[q] = zi end end
    l[#l + 1] = it
  end
  -- 서 있는 방에서 블록 (x, y, z) 은 (x+1, y+1, z+1) 블록과 화면 자리 (육각형) 가 똑같고 그 뒤에 있다 → 그 칸이 z + 2 이상 높으면 늘 안 보인다
  local function behind(it)
    local fx, fy = it.x + 1, it.y + 1
    return fx >= 0 and fy >= 0 and fx < N and fy < N and Hm[fx][fy] >= it.z + 2
  end
  for _, side in ipairs({ "W", "N" }) do
    for _, it in ipairs(WORLD.walls[side]) do if not behind(it) then add(it, (it.x + it.y + 1 + it.z) * 2 + 1) end end
  end
  for _, it in ipairs(WORLD.pits) do
    local bridged = false
    for _, c in ipairs(crates) do if c.x == it.x and c.y == it.y and c.z == 0 then bridged = true end end
    if not bridged then add(it, (it.x + it.y) * 2) end
  end
  for x = 0, N - 1 do
    for _, it in ipairs(WORLD.cols[x]) do
      local hide = it.hide
      if (it.top or not hide.E or not hide.S) and not behind(it) then add(it, (it.x + it.y + 1 + it.z) * 2 + 1) end
    end
  end
  -- 그리는 순서 · 대각선 (d = x − y) 목록. 항목마다 세계 세로 범위 (y0w ~ y1w) 와, 통스프라이트로 그릴 수 있으면 그 이름 · 자리
  local n, DG = 0, {}
  local pitS = faceSprite("T", "d")
  for q = lo, hi do
    local b = bk[q]
    for zi = 1, b and bz[q] or 0 do
    local l = b[zi]
    if l then
      for m = 1, #l do
        local it = l[m]
        n = n + 1; SIT[n] = it; SK[n] = q / 2
        local x, y = it.x, it.y
        local d, s1 = x - y, (x + y + 1) * S / 2
        if it.pit then
          local cq = s1 - -0.6 * S
          SZ[n], SY0[n], SY1[n] = -1, cq - S / 2 - 2, cq + S / 2 + 2
          SS[n], SWX[n], SWY[n] = pitS.name, d * S + pitS.ox, (x + y + 2) * S / 2 + 14 + pitS.oy -- drawPit 과 같은 자리
        else
          local z, o = it.z, it.o
          SZ[n], SY0[n], SY1[n] = z, s1 - (z + 1) * S - S / 2 - 2, s1 - z * S + S / 2 + 2
          local cs = false
          if not o.deco or o.win then cs = o.cs; if cs == nil then cs = compSprite(o) end end
          SS[n], SWX[n], SWY[n] = cs, d * S - 24, (x + y + 2) * S / 2 - (z + 1) * S - 24 -- cubeS 와 같은 자리
        end
        local g = DG[d]
        if not g then g = {}; DG[d] = g end
        g[#g + 1] = n
      end
    end
    end
  end
  for _, A in ipairs({ SIT, SK, SZ, SY0, SY1, SS, SWX, SWY }) do for m = #A, n + 1, -1 do A[m] = nil end end
  staticCache = { key = key, gen = gen, dg = DG }
  saveOX = nil
end
-- 화면 사각형 r 에 닿고 깊이 kmin 이상인 정적 항목 순번을 그리는 순서로 out 에 (개수를 돌려준다).
-- 범위 (OX = OY = 0): 가로 (x − y)·S ± (S + 2), 세로 y0w ~ y1w. 사각형에 걸치는 대각선 (d = x − y) 목록만 본다.
local QOUT, DL = {}, {}
local function queryStatic(r, kmin, out)
  local DG = staticCache.dg
  local x0, y0, x1, y1 = r[1] - OX, r[2] - OY, r[3] - OX, r[4] - OY
  local n = 0
  for d = ceil((x0 - S - 2) / S), floor((x1 + S + 2) / S) do
    local l = DG[d]
    if l then
      for m = 1, #l do
        local j = l[m]
        if SY0[j] <= y1 and y0 <= SY1[j] and SK[j] >= kmin then n = n + 1; out[n] = j end
      end
    end
  end
  for m = #out, n + 1, -1 do out[m] = nil end
  table.sort(out)
  return n
end
-- 사각형 r 안: 정적 (깊이 kmin 이상) 과 list (움직이는 것 · 주차한 것, 깊이 순 nd 개) 를 합쳐 가며 그린다.
-- 깊이가 같으면 정적 먼저 (먼저 넣은 것). clip 은 부르는 쪽이.
local function drawMerged(r, kmin, list, nd)
  local ns = queryStatic(r, kmin, QOUT)
  local a, b = 1, 1
  while a <= ns or b <= nd do
    if heroSnap then heroAfter = true end
    local j, d = a <= ns and QOUT[a], b <= nd and list[b]
    local sk = j and SK[j]
    if j and (not d or sk < d.k or (sk == d.k and SZ[j] < d.kz)) then
      local sn = SS[j]
      if sn then spr(sn, SWX[j] + OX, SWY[j] + OY) else local it = SIT[j]; it.f(it) end
      a = a + 1
    else d.f(d.a); b = b + 1 end
  end
end
local PARK, PL = {}, {} -- 이번 프레임 주차한 것 (깊이 순) · 사각형에 닿는 것
local function drawBg(r) -- 배경 = 정적 전부 + 주차한 것
  local nd = 0
  for _, p in ipairs(PARK) do if bbHit(p.b, r) then nd = nd + 1; PL[nd] = p end end
  for m = #PL, nd + 1, -1 do PL[m] = nil end
  drawMerged(r, -1e9, PL, nd)
end
local function bgRect(b) -- 화면 사각형 b 의 배경을 새로 (흰색에서)
  local r = { max(0, floor(b[1])), max(0, floor(b[2])), min(W - 1, ceil(b[3])), min(H - 1, ceil(b[4])) }
  if r[1] > r[3] or r[2] > r[4] then return end
  clip(r[1], r[2], r[3] - r[1] + 1, r[4] - r[2] + 1)
  rect(r[1], r[2], r[3] - r[1] + 1, r[4] - r[2] + 1, 0, true)
  drawBg(r)
end
local SCREEN = { 0, 0, W - 1, H - 1 }
local sigPrev = {}  -- 앞 프레임의 주차 열쇠
local parkPrev = {} -- 둔 배경에 그려 둔 주차한 것: 열쇠 → 세계 범위 (OX = OY = 0)
local function staticBackground()
  local key = staticKey()
  if not staticCache or staticCache.key ~= key then buildStaticList(key) end
  local cur = {}
  for _, p in ipairs(PARK) do local b = p.b; cur[p.sig] = { b[1] - OX, b[2] - OY, b[3] - OX, b[4] - OY } end
  local dx, dy = saveOX and OX - saveOX, saveOY and OY - saveOY
  if not dx or abs(dx) >= W // 2 or abs(dy) >= H // 2 then
    cls(0)
    drawBg(SCREEN)
  else
    -- 바뀐 주차 (빠진 것은 옛 자리, 새로 든 것은 새 자리)
    local moved = dx ~= 0 or dy ~= 0
    local dirty = {}
    for sig, wb in pairs(parkPrev) do if not cur[sig] then dirty[#dirty + 1] = wb end end
    for sig, wb in pairs(cur) do if not parkPrev[sig] then dirty[#dirty + 1] = wb end end
    if not moved and #dirty == 0 then screen_load(); parkPrev = cur; return end
    if moved then
      -- 밀고 드러난 띠만
      screen_load(dx, dy)
      if dx ~= 0 then
        local r = dx > 0 and { 0, 0, dx - 1, H - 1 } or { W + dx, 0, W - 1, H - 1 }
        clip(r[1], r[2], r[3] - r[1] + 1, r[4] - r[2] + 1); drawBg(r)
      end
      if dy ~= 0 then
        local r = dy > 0 and { 0, 0, W - 1, dy - 1 } or { 0, H + dy, W - 1, H - 1 }
        clip(r[1], r[2], r[3] - r[1] + 1, r[4] - r[2] + 1); drawBg(r)
      end
    else
      screen_load()
    end
    for _, wb in ipairs(dirty) do bgRect({ wb[1] + OX, wb[2] + OY, wb[3] + OX, wb[4] + OY }) end
    clip()
  end
  screen_save()
  saveOX, saveOY = OX, OY
  parkPrev = cur
end

local RK, RF, RA = {}, {}, {} -- 도는 중 그릴 것: 정렬 열쇠 · 그리기 · 인자 (프레임마다 다시 쓴다)
render = function()
  vbegin(); visBegin()
  -- 세상의 회색 무늬 (poly · fog · 그림자) 를 화면이 아니라 세상에 붙인다: 화면을 밀어 되살려도 (screen_load(dx, dy)) 이어진다
  pattern_origin(OX, OY)
  if TH ~= 0 or rotA then
    -- 도는 중: 전부 그린다
    saveOX = nil
    cls(0)
    -- 깊이 순 (같으면 넣은 순 — 도는 중에는 깊이가 실수라 같은 것이 드물다): 열쇠 = floor(깊이 · 2^20) · 4096 + 순번 을
    -- 정수 배열로 C 정렬 (비교 함수 · 항목마다 표 없이)
    local n = 0
    local function push(b, k, f, a) n = n + 1; RK[n] = floor(k * 1048576) * 4096 + n; RF[n] = f; RA[n] = a end
    buildStatic(push, false)
    buildDynamic(function(b, k, f) push(b, k, f) end)
    for m = #RK, n + 1, -1 do RK[m] = nil end
    heroSnap = nil
    table.sort(RK)
    for m = 1, n do local j = RK[m] % 4096; if heroSnap then heroAfter = true end; RF[j](RA[j]) end
  else
    local dyn, n, seen = {}, 0, {}
    for m = #PARK, 1, -1 do PARK[m] = nil end
    buildDynamic(function(b, k, f, sig, kz)
      n = n + 1
      local it = { k = k, i = 100000 + n, f = f, b = b, sig = sig, kz = kz or ZDYN }
      -- 주차는 앞 프레임에도 같은 열쇠 (모습) 였던 것만 — 움직이는 리프트 · 문은 열쇠가 매번 바뀌어 그냥 움직이는 것으로
      if sig then seen[sig] = true end
      if sig and sigPrev[sig] then PARK[#PARK + 1] = it else dyn[#dyn + 1] = it end
    end)
    sigPrev = seen
    if #PARK > 1 then table.sort(PARK, byK) end
    heroSnap = nil
    staticBackground()
    -- 다시 그릴 곳: 움직이는 것들의 범위, 겹치면 합친다
    local regs = {}
    for _, d in ipairs(dyn) do
      local b = d.b
      local r = { max(0, floor(b[1])), max(0, floor(b[2])), min(W - 1, ceil(b[3])), min(H - 1, ceil(b[4])) }
      if r[1] <= r[3] and r[2] <= r[4] then regs[#regs + 1] = r end
    end
    local merged = true
    while merged do
      merged = false
      for a = 1, #regs do
        for c = #regs, a + 1, -1 do
          local A, C = regs[a], regs[c]
          if A and C and bbHit(A, C) then
            A[1] = min(A[1], C[1]); A[2] = min(A[2], C[2]); A[3] = max(A[3], C[3]); A[4] = max(A[4], C[4])
            table.remove(regs, c); merged = true
          end
        end
      end
    end
    -- 영역 안은 이미 배경 (정적 + 주차한 것) 이다. 그 위에 움직이는 것 + 그것보다 앞 (깊이 k 가 큰) 정적 · 주차한 것만
    -- 순서대로 — 그리기는 모두 덮어쓰기라 점마다 마지막에 그린 것이 남고, 가장 뒤 움직이는 것보다 뒤의 것은 마지막이 될 수 없다.
    for _, r in ipairs(regs) do
      local nd, kmin = 0, 1e9
      for _, it in ipairs(dyn) do
        if bbHit(it.b, r) then nd = nd + 1; DL[nd] = it; if it.k < kmin then kmin = it.k end end
      end
      for _, p in ipairs(PARK) do
        if p.k >= kmin and bbHit(p.b, r) then nd = nd + 1; DL[nd] = p end
      end
      for m = #DL, nd + 1, -1 do DL[m] = nil end
      if nd > 1 then table.sort(DL, byK) end
      clip(r[1], r[2], r[3] - r[1] + 1, r[4] - r[2] + 1)
      drawMerged(r, kmin, DL, nd)
    end
    clip()
  end
  heroXray()
  pattern_origin() -- HUD · 메뉴는 화면에
  hud()
end
end)()

-- ── 멈춤 메뉴 (START) ────────────────────────────────────────
local menu = nil   -- { sel = 1, stage = n }
local MENU = { "계속", "다시 하기", "스테이지" }
local function drawMenu()
  local x0, y0, x1, y1 = 120, 92, 280, 196
  rbox(x0, y0, x1, y1, 0, true)
  txt("멈춤", 200 - textW("멈춤") // 2, y0 + 8)
  for i, s in ipairs(MENU) do
    local label = s
    if i == 3 then label = "◀ 스테이지 " .. menu.stage .. " ▶" end
    local y = y0 + 30 + (i - 1) * 22
    txt(label, x0 + 30, y)
    if menu.sel == i then circ(x0 + 18, y + 8, 3, 1, true) end
  end
end
local function menuInput()
  if btnp("up") then menu.sel = (menu.sel - 2) % #MENU + 1 end
  if btnp("down") then menu.sel = menu.sel % #MENU + 1 end
  if menu.sel == 3 then
    if btnp("left") then menu.stage = (menu.stage - 2) % #STAGES + 1 end
    if btnp("right") then menu.stage = menu.stage % #STAGES + 1 end
  end
  if btnp("a") then
    if menu.sel == 2 then load(stageIdx)
    elseif menu.sel == 3 then totalCells = 0; load(menu.stage) end
    menu = nil
  elseif btnp("b") or btnp("start") then
    menu = nil
  end
  if not menu then jumpPrev = true end   -- 메뉴를 닫은 B 가 점프가 되지 않게
end

-- ── 생명주기 ─────────────────────────────────────────────────
function init()
  collectgarbage("incremental", 120, 400)   -- 매 프레임 그릴 목록 · 꼭짓점 표가 생겼다 버려진다 — 젊은 것을 자주 치운다
  load(1)
end

function update()
  if menu then menuInput(); return end
  if btnp("start") then menu = { sel = 1, stage = stageIdx }; return end
  local rotHeld = btn("a")
  if rotHeld then
    if btnp("left") then rotate(1) elseif btnp("right") then rotate(-1) end
  end
  keys.up = not rotHeld and btn("up")
  keys.down = not rotHeld and btn("down")
  keys.left = not rotHeld and btn("left")
  keys.right = not rotHeld and btn("right")
  keys.jump = btn("b")
  step(); step()     -- 논리 60 틱 = 화면 30 fps 한 번에 두 틱
end

function draw()
  render()
  if menu then drawMenu() end
end
