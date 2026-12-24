-- main.lua — CUBE: 정육면체 로봇이 아이소 뷰의 방을 돌려 가며 출구 발판까지 가는 1비트 블록 액션.
-- 브라우저 프로토타입 「CUBE — MONO42 블록 액션」(game.js) 과 전달 문서의 공식 · 상수를 그대로 옮겼다.
-- 조작: 십자키 이동 (화면 대각선: ↑ 오른쪽 위, → 오른쪽 아래), B 점프 (짧게 = 낮게) · 공중에서 누르고 있으면 활공,
--       A + ◀ / ▶ 방 돌리기, START 멈춤 메뉴 (계속 · 다시 하기 · 스테이지 선택).
-- 논리는 한 프레임에 두 틱 (27 fps → 54 틱/초). 상수는 모두 60 틱/초 기준으로 적고 K 로 실제 빠르기를 맞춘다.

local ART = require("art")
local STAGES = require("stages")

local W, H = 400, 300
local floor, ceil, abs, sqrt, min, max = math.floor, math.ceil, math.abs, math.sqrt, math.min, math.max
local sin, cos, pi = math.sin, math.cos, math.pi
local byte = string.byte
local FONT = { font = "galmuri11" }
-- 둘이 하기 (net, design.md 「둘이 하기」): ME = 이 기기의 로봇 번호. 혼자면 DUO = false · ME = 1
local DUO = net ~= nil and net.on()
local ME = DUO and net.me() or 1
if DUO then
  -- 난수는 먼지 · 불꽃 · 눈 깜빡임에만 쓰는데, 그 횟수는 카메라에 따라 기기마다 다르다 → 게임 난수 대신 이 기기만의 것으로
  local seed = 7
  rnd = function() seed = (seed * 1103515245 + 12345) & 0x7fffffff; return (seed >> 8) / 8388608 end
  for _, s in ipairs(require("stages2")) do STAGES[#STAGES + 1] = s end
end

-- 논리 한 틱 = 60 틱/초 기준 K 틱. 속도 × K, 가속 × K², 줄어드는 비율 ^ K, 시간 세기 + K (30 fps 면 K = 1)
local K = 30 / fps()
local Q = { cam = 1 - 0.88 ^ K, crate = 0.72 ^ K, ground = 1 - 0.72 ^ K, air = 1 - 0.88 ^ K, cut = 0.6 ^ K, sq = 0.78 ^ K, g = 0.0145 * K * K }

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
-- 빠른 길 (TH = 0, 한 칸 정육면체): 면 모양이 늘 같아서 기준점 T2 = proj(x+1, y+1, z+1) 에서 정수 상대 좌표로 바로 칠한다
-- (정수 좌표 poly 는 런타임 정수 길 — 회색 무늬는 render 의 pattern_origin 으로 세상에 붙는다). 모서리 (S = 24):
-- T0 (0, −24) · T1 (24, −12) · T2 (0, 0) · T3 (−24, −12) · B1 (24, 12) · B2 (0, 24) · B3 (−24, 12)
local CF = {}
local FAST_VIS_E, FAST_VIS_S, FAST_VIS_ES = { "E" }, { "S" }, { "E", "S" }
local function cube0(x, y, z, o)
  local hide = o.hide
  local px, py = projf(x + 1, y + 1, z + 1)
  px, py = round(px), round(py)
  local showE = o.right and not (hide and hide.E)
  local showS = o.left and not (hide and hide.S)
  local hasTop = o.top and not (hide and hide.T)
  if not (showE or showS or hasTop) then return end
  local q = CF
  if showE then q[1], q[2], q[3], q[4], q[5], q[6], q[7], q[8] = px + 24, py + 12, px, py + 24, px, py, px + 24, py - 12; poly(q, PAT[o.right], true) end
  if showS then q[1], q[2], q[3], q[4], q[5], q[6], q[7], q[8] = px, py + 24, px - 24, py + 12, px - 24, py - 12, px, py; poly(q, PAT[o.left], true) end
  if hasTop then q[1], q[2], q[3], q[4], q[5], q[6], q[7], q[8] = px, py - 24, px + 24, py - 12, px, py, px - 24, py - 12; poly(q, PAT[o.top], true) end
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
  -- 투영은 x · y · z 에 대해 1 차 → 한 꼭짓점과 세 변 벡터로 나머지 일곱을 더해 얻는다 (projf 여덟 번 대신)
  local bx, by = projf(x, y, z)
  local ux, uy = (CS - SN) * S * dx, (CS + SN) * S / 2 * dx -- x 쪽 변
  local vx, vy = -(SN + CS) * S * dy, (CS - SN) * S / 2 * dy -- y 쪽 변
  local wy = -S * dz                                        -- z 쪽 변
  local c = 0
  for k = 0, 1 do
    local zy = by + (k == 1 and wy or 0)
    for j = 0, 1 do
      local jx, jy = bx + (j == 1 and vx or 0), zy + (j == 1 and vy or 0)
      c = c + 1; CBX[c], CBY[c] = floor(jx + 0.5), floor(jy + 0.5)
      c = c + 1; CBX[c], CBY[c] = floor(jx + ux + 0.5), floor(jy + uy + 0.5)
    end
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
-- HUD 상자: 높이 TAB_H, 글자 둘레 여백 위 · 아래 3 · 좌우 5 (galmuri11 글자는 줄 위에서 3 ~ 13 줄, 폭은 text_width − 1)
local TAB_H, TAB_PAD = 17, 5
local function tabW(s) return textW(s) - 1 + TAB_PAD * 2 end
local function tab(s, x, y)
  local w = tabW(s)
  rect(x, y, w, TAB_H, 1, true)
  pset(x, y, 0); pset(x + w - 1, y, 0); pset(x, y + TAB_H - 1, 0); pset(x + w - 1, y + TAB_H - 1, 0)
  txt(s, x + TAB_PAD, y, 0)
  return w
end

-- ── 그림 (주인공 8 장 · 배터리): art.lua 의 잉크 · 마스크 → 1 px 흰 테두리 붙은 스프라이트 ─
local HS = {}
local SAMP -- 가림 검사 표본 자리 (아래 「가려졌을 때 윤곽」)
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
  local function make(name, d, dark) -- dark: 검은 몸 (둘이 할 때 2 번 로봇)
    local w, h = d.w, d.h
    local ink, m = bits(d.ink, w * h), bits(d.mask, w * h)
    if dark then
      -- 흑백을 뒤집은 몸. 바깥 테두리와 하판 (맨 아래 검은 띠) 은 검은 채로 둔다: 테두리가 희면 몸만 좁아져 하판이 커 보이고,
      -- 하판이 희면 바닥에 묻힌다. 몸과 하판의 경계는 흰 줄 하나
      local function on(x, y) return x >= 0 and y >= 0 and x < w and y < h and m[y * w + x] == 1 end
      local out = {}
      for x = 0, w - 1 do
        local y1 = h - 1
        while y1 > 0 and m[y1 * w + x] == 0 do y1 = y1 - 1 end
        local n = 0
        while n <= y1 and ink[(y1 - n) * w + x] == 1 do n = n + 1 end
        if n > 4 then n = 3 end -- 옆 테두리 · 가운데 모서리 선과 이어진 줄
        for y = 0, h - 1 do
          local k = y * w + x
          local edge = not (on(x - 1, y) and on(x + 1, y) and on(x, y - 1) and on(x, y + 1))
          out[k] = (edge or y > y1 - n) and 1 or y == y1 - n and 0 or 1 - ink[k]
        end
      end
      ink = out
    end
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
  for k, d in pairs(ART.hero) do
    make(k, d)
    if DUO then make("2" .. k, d, true) end
  end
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
    -- 가림 검사 표본: 마스크 점 9 개에 하나. 자리는 8 장이 같아 한 벌 (SAMP = { dx, dy, … }, mx · my = 가장 큰 dx · dy),
    -- 장마다 그 점 색은 글 하나 ("0" · "1") — 장마다 표 (dx, dy, 색) 로 두면 40 KB, 이렇게 7 KB. 잉크 글은 버린다
    SAMP = { mx = 0, my = 0 }
    for i = 1, #HMASK, 9 do
      local k = HMASK[i] >> 1
      local dx, dy = k % HMW, k // HMW
      SAMP[#SAMP + 1] = dx; SAMP[#SAMP + 1] = dy
      SAMP.mx, SAMP.my = max(SAMP.mx, dx), max(SAMP.my, dy)
    end
    for _, sp in pairs(HS) do
      if sp.w == HMW then
        local c = {}
        for i = 1, #HMASK, 9 do local k = HMASK[i] >> 1; c[#c + 1] = sp.ink:sub(k + 1, k + 1) end
        sp.samp = table.concat(c)
      end
      sp.ink = nil
    end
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

-- ── 소리 · 진동 (문서의 「남은 결정」: 짧은 효과음만 — 바꾸기 쉽게 한곳에) ─
-- 진동은 최소로 (2026-12-18): 셀 · 클리어 · 떨어짐만. 셀 · 클리어는 짧고 약하게, 떨어짐은 처음 그대로 (300 ms 0.7).
-- 멈춤 메뉴에서 끌 수 있다 (저장 vibe).
-- 프레임 단위 (27 fps 면 37 ms 로 올림)
local vibeOn = true
local function buzz(p, a) if vibeOn then vibrate(p, a) end end
local function sfx(kind, h) -- h = 그 일을 한 로봇 (없으면 모두의 일). 상대의 일이면 떨지 않고, 상대가 돌리는 소리는 내지 않는다
  local buzz = (h and h.me ~= ME) and function() end or buzz
  if h and h.me ~= ME and kind == "rot" then return end
  if kind == "jump" then snd.tone(520, 60, { wave = "square", vol = 0.25, to = 780 })
  elseif kind == "cell" then snd.play("E6:50 B6:90", { wave = "square", vol = 0.3 }); buzz(40, 0.5)
  elseif kind == "clear" then snd.play("C5:90 E5:90 G5:90 C6:220", { wave = "square", vol = 0.3 }); buzz({ 60, 60, 120 }, 0.6)
  elseif kind == "fall" then snd.tone(400, 300, { wave = "tri", vol = 0.3, to = 120 }); buzz(300, 0.7)
  elseif kind == "rot" then snd.tone(220, 80, { wave = "tri", vol = 0.2, to = 330 })
  elseif kind == "push" then snd.tone(110, 70, { wave = "noise", vol = 0.2 })
  end
end

-- ── 상태 ─────────────────────────────────────────────────────
local st, Hm, crates, lifts, cells, sws, gates, crumbles, exit, parts, sdust
local heroes, hero  -- 로봇들 · 지금 다루는 로봇 (계산할 때는 차례대로, 그릴 때는 내 것)
local tick, phase, phaseT, rotA, cellsGot -- rotA = 지금 화면이 도는 중
local resetWorld       -- 방 모양이 바뀜 (iso 격자 다시) — 그리기 쪽에서 정한다
local rotateWorld      -- 방을 90° 돌림 (iso 격자를 돌린다) — 그리기 쪽에서 정한다
local stageIdx, totalCells = 1, 0
local R0, HH = 0.34, 0.74
-- 이동 속도 (멈춤 메뉴, 저장): 걷는 최대 빠르기 배수. 점프 높이 · 중력은 그대로. 아주 빠름이어도 한 틱 0.1 칸 아래라
-- 몸 반지름 (R0) 보다 작아 벽을 지나가지 않는다
local SPEEDS = { { "보통", 1 }, { "빠름", 1.25 }, { "아주 빠름", 1.5 } }
local speedIdx = 1
local camUpdate
local view -- 둘이 할 때 내가 보는 각도로 옮긴 세상 (아래 「보는 각도」). 혼자면 쓰지 않는다
local function say(h, s, t) -- 안내 글: 로봇 h 의 화면에 (없으면 모두)
  if h then h.msg, h.msgT = s, t else for _, o in ipairs(heroes) do o.msg, o.msgT = s, t end end
end

local function load(i)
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
  for _, g in ipairs(st.gates or {}) do gates[#gates + 1] = { x = g[1][1], y = g[1][2], h = g[2], cur = g[2], all = g[3] } end
  for _, c in ipairs(st.crumble or {}) do crumbles[#crumbles + 1] = { x = c[1], y = c[2], z = c[3], state = "ok", t = 0 } end
  exit = { x = st.exit[1], y = st.exit[2] }
  local old = heroes
  heroes = {}
  for i = 1, DUO and 2 or 1 do
    local s = i == 1 and st.start or st.start2
    local sx, sy = s[1], s[2]
    local h = { me = i, x = sx + 0.5, y = sy + 0.5, z = Hm[sx][sy], vx = 0, vy = 0, vz = 0, ground = true, fx = 1, fy = 0,
      batt = st.batt or 0, hover = false, coy = 0, jbuf = 0, sq = 0, idle = 0, moving = false, msg = st.hint, msgT = 0,
      keys = old and old[i].keys or {}, jumpPrev = old and old[i].jumpPrev or false, -- 누르고 있던 버튼은 이어진다
      rot = 0 } -- 둘이 할 때 이 사람이 보는 각도 (90° 몇 번)
    h.safe = { x = h.x, y = h.y, z = h.z } -- 떨어지면 돌아갈 자리
    if not DUO then h.blink, h.idleT = 0, 0 end -- 꾸밈 (blink · idleT · foot) 은 둘이 할 때 view 의 로봇이 갖는다
    heroes[i] = h
  end
  hero = heroes[ME]
  parts, sdust = {}, {}
  tick = 0; phase = "intro"
  setTH(0); phaseT = 0; rotA = nil; cellsGot = 0
  if DUO then view.load() end
  view.on(); camUpdate(true); view.off()
end

-- ── 회전 ─────────────────────────────────────────────────────
local function remap(d) -- 세계를 90도 돌려 다시 배치 (d = +1: TH = +90도와 같은 모습)
  rotateWorld(d)
  local function Rc(x, y) if d > 0 then return N - 1 - y, x else return y, N - 1 - x end end
  local function Rp(x, y) if d > 0 then return N - y, x else return y, N - x end end
  local nH, M = {}, N - 1
  for x = 0, M do nH[x] = {} end
  for x = 0, M do
    local col = Hm[x]
    if d > 0 then for y = 0, M do nH[M - y][x] = col[y] end else for y = 0, M do nH[y][M - x] = col[y] end end
  end
  Hm = nH
  if not DUO then -- 둘이 할 때는 view.sync 가 옮긴다
    for _, list in ipairs({ crates, lifts, sws, gates, crumbles, { exit } }) do
      for _, o in ipairs(list) do o.x, o.y = Rc(o.x, o.y) end
    end
    for _, list in ipairs({ cells, { hero, hero.safe } }) do
      for _, o in ipairs(list) do o.x, o.y = Rp(o.x, o.y) end
    end
    if d > 0 then hero.fx, hero.fy = -hero.fy, hero.fx else hero.fx, hero.fy = hero.fy, -hero.fx end
    if d > 0 then hero.vx, hero.vy = -hero.vy, hero.vx else hero.vx, hero.vy = hero.vy, -hero.vx end
  end
  for _, p in ipairs(parts) do p[1], p[2] = Rp(p[1], p[2]) end
  for _, o in ipairs(sdust) do o[1], o[2] = Rp(o[1], o[2]) end
  for _, p in ipairs(parts) do if d > 0 then p[4], p[5] = -p[5], p[4] else p[4], p[5] = p[5], -p[4] end end
end

camUpdate = function(snap)
  local a, b = rot(hero.x, hero.y)
  local tx, ty = (a - b) * S, BOY + (a + b) * S / 2 - hero.z * S - 170
  local minX, maxX, minY0, maxY0 = 1e9, -1e9, 1e9, -1e9
  for i = 0, 3 do -- 방 네 귀퉁이
    local p, q = rot((i == 1 or i == 2) and N or 0, i >= 2 and N or 0)
    local sx, sy = (p - q) * S, BOY + (p + q) * S / 2
    minX = min(minX, sx); maxX = max(maxX, sx); minY0 = min(minY0, sy); maxY0 = max(maxY0, sy)
  end
  minX = minX - 8; maxX = maxX + 8
  local minY, maxY = minY0 - max(3, MAXH - 1) * S - 30, maxY0 + 12
  local half = W / 2
  if maxX - minX <= W then tx = (minX + maxX) / 2 else tx = max(minX + half, min(maxX - half, tx)) end
  if maxY - minY <= H then ty = (minY + maxY) / 2 - H / 2 else ty = max(minY, min(maxY - H, ty)) end
  if snap then camX, camY = tx, ty else camX = camX + (tx - camX) * Q.cam; camY = camY + (ty - camY) * Q.cam end
  -- 2 px 단위로 맞춘다: 회색 무늬 (50 % 체커 · 25 / 75 % Bayer) 는 2 px 주기라 홀수 px 로 밀리면 점이 모두 뒤집혀 떨려 보인다
  OX = 2 * round((BOX - camX) / 2); OY = 2 * round((BOY - camY) / 2)
end
local function rotate(d, h)
  if phase ~= "play" or h.rotA or h.fallT then return end
  h.rotA = { d = d, t = 0 }; sfx("rot", h)
  if h.me == ME then rotA = h.rotA end
end
local function rotStep(h) -- 도는 중 한 틱. 화면 (TH · 다시 배치) 은 내 것일 때만
  local r = h.rotA
  r.t = r.t + K
  local n = ROT_TICKS
  local k = min(1, r.t / n)
  local e = k < 0.5 and 2 * k * k or 1 - ((-2 * k + 2) ^ 2) / 2
  local done = r.t >= n
  if h.me == ME then setTH(done and 0 or r.d * pi / 2 * e) end
  if done then
    h.rotA = nil
    if DUO then h.rot = (h.rot + r.d) % 4 end
    if h.me == ME then rotA = nil; if DUO then view.turn(r.d) else remap(r.d) end end
  end
end

-- ── 보는 각도 (둘이 할 때) ───────────────────────────────────
-- 계산은 두 기기가 같은 기준 방향의 세상으로 하고, 방 돌리기는 각자 보는 각도 (hero.rot) 일 뿐이다. 그리는 코드는 방을 돌려 놓은
-- 세상을 그리므로, 내 각도로 옮긴 사본 (V) 을 만들어 그리는 동안만 (view.on ~ view.off) 바꿔 끼운다. 혼자면 세상이 하나라
-- 아무 일도 하지 않는다 (remap 이 세상을 바로 돌린다). 입자 · 먼지 · 카메라 · 눈 깜빡임은 꾸밈이라 이 기기의 각도로만 있다.
do
  local V, SIM, R = nil, {}, 0 -- 사본 · 치워 둔 원래 세상 · 내 각도
  local LISTS, NOW = { "crates", "lifts", "sws", "gates", "crumbles" }, {}
  local function cell(x, y)
    local M = N - 1
    if R == 0 then return x, y elseif R == 1 then return M - y, x elseif R == 2 then return M - x, M - y else return y, M - x end
  end
  local function pt(x, y) if R == 0 then return x, y elseif R == 1 then return N - y, x elseif R == 2 then return N - x, N - y else return y, N - x end end
  local function vec(x, y) if R == 0 then return x, y elseif R == 1 then return -y, x elseif R == 2 then return -x, -y else return y, -x end end
  local function copyHero(h)
    local v = V.heroes[h.me]
    for k, a in pairs(h) do v[k] = a end
    v.fallT, v.rotA = h.fallT, h.rotA -- nil 로 바뀐 것도
    v.x, v.y = pt(h.x, h.y); v.fx, v.fy = vec(h.fx, h.fy); v.vx, v.vy = vec(h.vx, h.vy)
    return v
  end
  local function sync()
    NOW[1], NOW[2], NOW[3], NOW[4], NOW[5] = crates, lifts, sws, gates, crumbles
    for k, name in ipairs(LISTS) do
      local to = V[name]
      for i, o in ipairs(NOW[k]) do
        local v = to[i]
        for k, a in pairs(o) do v[k] = a end
        v.x, v.y = cell(o.x, o.y)
        if o.ox then v.ox, v.oy = vec(o.ox, o.oy) end
      end
    end
    for i, c in ipairs(cells) do local v = V.cells[i]; v.x, v.y = pt(c.x, c.y); v.z, v.got = c.z, c.got end
    V.exit.x, V.exit.y = cell(exit.x, exit.y)
    for _, h in ipairs(heroes) do copyHero(h) end
  end
  view = {
    load = function() -- 새 스테이지: 사본 새로
      R = 0
      V = { Hm = Hm, exit = {}, cells = {}, heroes = {} }
      local now = { crates, lifts, sws, gates, crumbles } -- LISTS 차례
      for k, n in ipairs(LISTS) do V[n] = {}; for i = 1, #now[k] do V[n][i] = {} end end
      for i = 1, #cells do V.cells[i] = {} end
      for i = 1, #heroes do V.heroes[i] = { blink = 0, idleT = 0 } end
    end,
    turn = function(d) -- 내 방이 다 돌았다
      SIM.Hm = Hm; Hm = V.Hm
      remap(d)
      V.Hm = Hm; Hm = SIM.Hm
      R = (R + d) % 4
    end,
    on = function()
      if not DUO then return end
      sync()
      local s = SIM
      s.Hm, s.crates, s.lifts, s.cells, s.sws, s.gates, s.crumbles, s.exit, s.heroes = Hm, crates, lifts, cells, sws, gates, crumbles, exit, heroes
      Hm, crates, lifts, cells, sws, gates, crumbles, exit, heroes = V.Hm, V.crates, V.lifts, V.cells, V.sws, V.gates, V.crumbles, V.exit, V.heroes
      hero = heroes[ME]
    end,
    off = function()
      if not DUO then return end
      local s = SIM
      Hm, crates, lifts, cells, sws, gates, crumbles, exit, heroes = s.Hm, s.crates, s.lifts, s.cells, s.sws, s.gates, s.crumbles, s.exit, s.heroes
      hero = heroes[ME]
    end,
    cam = function() -- 틱마다: 카메라가 내 로봇을 (앞 틱에 옮겨 둔 자리)
      if not DUO then camUpdate(false); return end
      local keep = hero
      hero = V.heroes[ME]; camUpdate(false); hero = keep
    end,
    decor = function(h, f) -- 틱마다: 로봇 하나만 옮겨 놓고 f() (발먼지 · 눈). 거기서 쓰는 것만 옮긴다
      if not DUO then f(); return end
      local keep, v = hero, V.heroes[h.me]
      v.x, v.y = pt(h.x, h.y); v.vx, v.vy = vec(h.vx, h.vy)
      v.z, v.ground, v.idle = h.z, h.ground, h.idle
      hero = v; f(); hero = keep
    end,
    -- 기준 방향의 자리 · 빠르기 → 내 각도 (입자를 만들 때)
    pt = function(x, y) if DUO then return pt(x, y) end return x, y end,
    vec = function(x, y) if DUO then return vec(x, y) end return x, y end,
  }
end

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
-- 입자 하나 = 배열 표 (필드 이름 표면 하나 약 0.5 KB, 배열이면 0.2 KB — 기기 힙 SRAM 몫을 아끼게, 2026-12-18).
-- parts (세상 입자): { x, y, z, vx, vy, vz, age, life, kind, a, floor } — kind "dust" · "spark" · "jet", floor 는 jet 만
-- sdust (화면 먼지): { wx, wy, wz, x, y, vx, vy, a, age, life, idle, ox, oy } — 깊이는 세상 자리 (wx, wy, wz), 그리기는
-- 생길 때의 화면 자리 (x, y) 를 그때 카메라 (ox, oy = OX, OY) 에 붙여서: 지금 화면 자리 = x + (OX − ox). 카메라가 따라가는
-- 큰 방에서도 먼지가 바닥에 남는다 (2026-12-18 — 전에는 화면에 붙어 주인공과 같이 움직이며 몸을 덮었다)
local function puff(x, y, z, a, vx, vy, life)
  x, y = view.pt(x, y); vx, vy = view.vec(vx, vy)
  parts[#parts + 1] = { x, y, z, vx, vy, 0, 0, life, "dust", a }
end
local function spark(x, y, z, vx, vy, vz, life)
  x, y = view.pt(x, y); vx, vy = view.vec(vx, vy)
  parts[#parts + 1] = { x, y, z, vx, vy, vz, 0, life, "spark" }
end

-- ── 갱신 ─────────────────────────────────────────────────────
local function smooth(k) return k * k * (3 - 2 * k) end
-- 로봇 누구든: 칸 (x, y) 에 높이 z 로 섰나 / 몸이 그 칸에 걸쳤나 (h ~= skip, 높이 top 아래)
local function standing(x, y, z)
  for _, h in ipairs(heroes) do
    if h.ground and floor(h.x) == x and floor(h.y) == y and abs(h.z - z) < 0.06 then return true end
  end
  return false
end
local function touching(x, y, top, skip)
  for _, h in ipairs(heroes) do
    if h ~= skip and h.x + R0 > x and h.x - R0 < x + 1 and h.y + R0 > y and h.y - R0 < y + 1 and h.z < top then return true end
  end
  return false
end
local function stepWorld()
  for _, l in ipairs(lifts) do
    local oz = l.z
    l.t = l.t + K
    local p = (l.t % 320) / 320
    local f = p < 0.2 and 0 or p < 0.5 and smooth((p - 0.2) / 0.3) or p < 0.7 and 1 or 1 - smooth((p - 0.7) / 0.3)
    l.z = l.base + (l.top - l.base) * f
    local dz = l.z - oz
    for _, h in ipairs(heroes) do
      if dz ~= 0 and h.ground and floor(h.x) == l.x and floor(h.y) == l.y and abs(h.z - oz) < 0.06 then
        local save = l.z; l.z = oz
        local free = not collides(h.x, h.y, h.z + dz)
        l.z = save
        if free then h.z = h.z + dz end
      end
    end
  end
  for _, c in ipairs(crates) do
    c.ox = c.ox * Q.crate; c.oy = c.oy * Q.crate
    if abs(c.ox) < 0.01 then c.ox = 0 end
    if abs(c.oy) < 0.01 then c.oy = 0 end
    if c.oz > 0 then c.oz = max(0, c.oz - 0.14 * K); if c.oz == 0 then puff(c.x + 0.5, c.y + 0.5, c.z, 0.9, 0, 0, 12) end end
  end
  for _, s in ipairs(sws) do
    local top = Hm[s.x][s.y]
    local on = false
    for _, c in ipairs(crates) do if c.x == s.x and c.y == s.y and c.z == top then on = true end end
    if standing(s.x, s.y, top) then on = true end
    s.on = on
  end
  for gi, g in ipairs(gates) do
    local open = false
    local all = true
    for _, s in ipairs(sws) do if s.g == gi then if s.on then open = true else all = false end end end
    if g.all then open = all end -- 묶인 스위치가 모두 눌려야 열리는 문
    local target = open and 0 or g.h
    if g.cur > target then g.cur = max(target, g.cur - 0.08 * K)
    elseif g.cur < target then
      local blocked = touching(g.x, g.y, 99) -- 문간에 걸친 몸 위로 닫히지 않게
      if not blocked then g.cur = min(target, g.cur + 0.08 * K) end
    end
  end
  for _, c in ipairs(crumbles) do
    local on = standing(c.x, c.y, c.z)
    if c.state == "ok" and on then c.state = "shake"; c.t = 0
    elseif c.state == "shake" then
      c.t = c.t + K
      if c.t > 28 then c.state = "fall"; c.t = 0; puff(c.x + 0.5, c.y + 0.5, c.z - 1, 0.9, 0, 0, 14) end
    elseif c.state == "fall" then
      c.t = c.t + K
      if c.t > 24 then c.state = "gone"; c.t = 0 end
    elseif c.state == "gone" then
      c.t = c.t + K
      local inside = false
      for _, h in ipairs(heroes) do
        inside = inside or h.x + R0 > c.x and h.x - R0 < c.x + 1 and h.y + R0 > c.y and h.y - R0 < c.y + 1
          and h.z < c.z + 0.1 and h.z + HH > c.z - 1
      end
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
  c.push = c.push + K
  if c.push < 9 then return true end
  c.push = 0
  local tx, ty = c.x + dx, c.y + dy
  if solid(tx, ty, c.z, c) then return true end
  for _, l in ipairs(lifts) do if l.x == tx and l.y == ty then return true end end
  if touching(tx, ty, c.z + 1, hero) then return true end -- 상대가 선 칸으로는 밀지 않는다 (상자에 갇히지 않게)
  c.x = tx; c.y = ty; c.ox = -dx; c.oy = -dy
  local z = c.z
  while z > 0 and not solid(tx, ty, z - 1, c) do z = z - 1 end
  if z < c.z then
    c.oz = c.z - z; c.z = z
    if Hm[tx][ty] == 0 and z == 0 then say(nil, "다리가 생겼다!", 90) end
  end
  puff(tx + 0.5 - dx * 0.5, ty + 0.5 - dy * 0.5, c.z, 0.6, 0, 0, 10)
  sfx("push")
  return true
end

local function heroFoot(hero) local cx, cy = projf(hero.x, hero.y, hero.z); return cx, cy + R0 * S end
local function emitScreenDust()
  local fx, fy = heroFoot(hero)
  local mx, my = 0, 0
  local foot = hero.foot
  if foot then mx, my = fx - foot[1], fy - foot[2] end
  hero.foot = { fx, fy }
  local sp = hypot(mx, my)
  if hero.ground and sp > 0.4 * K then
    hero.idleT = 0
    if tick % 3 == 0 then
      local bx, by = -mx / sp, -my / sp
      local side = ((tick // 3) % 2 == 1) and 1 or -1
      local wv = hypot(hero.vx, hero.vy); if wv == 0 then wv = 1 end
      local wbx, wby = -hero.vx / wv, -hero.vy / wv
      local wx, wy = hero.x + wbx * R0 - wby * side * R0, hero.y + wby * R0 + wbx * side * R0
      local ex, ey = projf(wx, wy, hero.z)
      local px, py = ex + (rnd() * 2 - 1), ey - 1 + (rnd() - 0.5) -- rnd 순서는 예전 (필드 표) 과 같게
      local pvx = bx * (0.6 + rnd() * 0.5) + (-by) * side * 0.35
      local pvy = by * (0.6 + rnd() * 0.5) + bx * side * 0.2 - 0.15
      sdust[#sdust + 1] = { wx, wy, hero.z, px, py, pvx, pvy, 0.75 + rnd() * 0.2, 0, 12, false, OX, OY }
    end
  elseif hero.ground then
    hero.idleT = hero.idleT + 1
    if hero.idleT > 20 and hero.idleT % 10 == 0 then
      for _ = 1, 3 do
        local ang = -0.25 + rnd() * (pi + 0.5)
        local c, sn = cos(ang), sin(ang)
        local cx0, cy0 = projf(hero.x, hero.y, hero.z)
        local px, py = cx0 + c * (10 + rnd() * 5), cy0 - 1 + sn * (4 + rnd() * 3)
        sdust[#sdust + 1] = { hero.x + (c - sn) * 0.3, hero.y + (c + sn) * 0.3, hero.z, px, py, c * 0.6, sn * 0.3 - 0.04,
          0.5 + rnd() * 0.18, 0, 10, true, OX, OY }
      end
    end
  else
    hero.idleT = 0
  end
end

local function decor() -- 로봇의 꾸밈 한 틱: 발먼지 · 눈 깜빡임
  emitScreenDust()
  if hero.blink > 0 then hero.blink = hero.blink - K elseif hero.idle > 60 and rnd() < 0.006 * K then hero.blink = 10 end
end

local function stepParts() -- 살아 있는 것만 앞으로 당긴다 (순서 그대로, 새 표 없이)
  local n = 0
  for i = 1, #sdust do
    local d = sdust[i]
    d[9] = d[9] + 0.2 * K
    if d[9] < d[10] then n = n + 1; sdust[n] = d end
  end
  for i = #sdust, n + 1, -1 do sdust[i] = nil end
  n = 0
  for i = 1, #parts do
    local p = parts[i]
    p[7] = p[7] + K; p[1] = p[1] + p[4] * K; p[2] = p[2] + p[5] * K; p[3] = p[3] + p[6] * K
    if p[9] == "jet" and p[3] < p[11] then
      p[3] = p[11]; p[6] = 0; p[4] = (rnd() - 0.5) * 0.03; p[5] = (rnd() - 0.5) * 0.03
    end
    if p[7] < p[8] then n = n + 1; parts[n] = p end
  end
  for i = #parts, n + 1, -1 do parts[i] = nil end
end

local AXES = { "x", "y" }
local function stepHero(jPress, jumpNow)
  local mx, my = 0, 0
  local keys = hero.keys
  if keys.up then my = my - 1 end
  if keys.down then my = my + 1 end
  if keys.left then mx = mx - 1 end
  if keys.right then mx = mx + 1 end
  if mx ~= 0 and my ~= 0 then mx = mx * 0.7071; my = my * 0.7071 end
  for _ = 1, hero.rot do mx, my = my, -mx end -- 누른 사람이 보는 화면의 방향 → 기준 방향
  hero.moving = (mx ~= 0 or my ~= 0)
  if hero.moving then
    if abs(mx) >= abs(my) then hero.fx = sign(mx); hero.fy = 0 else hero.fx = 0; hero.fy = sign(my) end
    hero.idle = 0
  else
    hero.idle = hero.idle + K
  end
  local MAX, acc = 0.062 * K * SPEEDS[speedIdx][2], hero.ground and Q.ground or Q.air
  hero.vx = hero.vx + (mx * MAX - hero.vx) * acc
  hero.vy = hero.vy + (my * MAX - hero.vy) * acc
  if abs(hero.vx) < 0.001 then hero.vx = 0 end
  if abs(hero.vy) < 0.001 then hero.vy = 0 end
  local pushing = false
  hero.out = nil
  for _, ax in ipairs(AXES) do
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
  -- 점프: 코요테 타임 + 입력 버퍼 + 가변 높이
  if hero.ground then hero.coy = 6 elseif hero.coy > 0 then hero.coy = hero.coy - K end
  if jPress then hero.jbuf = 6 elseif hero.jbuf > 0 then hero.jbuf = hero.jbuf - K end
  if hero.jbuf > 0 and hero.coy > 0 then
    hero.vz = 0.205 * K; hero.ground = false; hero.coy = 0; hero.jbuf = 0; hero.sq = 0.22
    for i = 0, 3 do
      local a = i / 4 * 6.28 + 0.4
      puff(hero.x + cos(a) * 0.3, hero.y + sin(a) * 0.3, hero.z, 0.55, cos(a) * 0.012, sin(a) * 0.012, 9)
    end
    sfx("jump", hero)
  end
  if not jumpNow and hero.vz > 0.07 * K then hero.vz = hero.vz * Q.cut end
  hero.vz = hero.vz - Q.g
  hero.hover = false
  if st.hover and jumpNow and hero.vz < 0 and not hero.ground and hero.batt > 0 then
    hero.vz = max(hero.vz, -0.02 * K); hero.batt = max(0, hero.batt - 0.5 * K); hero.hover = true
    if tick % 3 == 0 then
      local sz = supportTop(hero.x, hero.y, hero.z)
      local px, py = hero.x + (rnd() - 0.5) * 0.3, hero.y + (rnd() - 0.5) * 0.3
      px, py = view.pt(px, py)
      parts[#parts + 1] = { px, py, hero.z - 0.05, 0, 0, -0.03, 0, 12, "jet", 0.7, sz }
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
      if not hero.ground and hero.vz < -0.1 * K then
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
    if not hero.moving and st.hover and hero.batt < 100 then hero.batt = min(100, hero.batt + 0.12 * K) end
    local ix, iy = floor(hero.x), floor(hero.y)
    if Hm[ix] and Hm[ix][iy] and abs(Hm[ix][iy] - hero.z) < 0.06 and Hm[ix][iy] > 0 then
      local special = false
      for _, c in ipairs(crumbles) do if c.x == ix and c.y == iy then special = true end end
      for _, l in ipairs(lifts) do if l.x == ix and l.y == iy then special = true end end
      if not special then local s = hero.safe; s.x, s.y, s.z = ix + 0.5, iy + 0.5, hero.z end
    end
  end
  hero.sq = hero.sq * Q.sq
  if abs(hero.sq) < 0.01 then hero.sq = 0 end
  view.decor(hero, decor)
  -- 셀, 출구, 추락
  for _, c in ipairs(cells) do
    if not c.got and hypot(c.x - hero.x, c.y - hero.y) < 0.6 and abs(c.z + 0.3 - (hero.z + 0.35)) < 0.75 then
      c.got = true; cellsGot = cellsGot + 1
      if st.hover then hero.batt = 100 end
      say(hero, st.hover and "배터리 셀 획득! 에너지 가득" or "배터리 셀 획득!", 80)
      for i = 0, 9 do local a = i / 10 * 6.28; spark(c.x, c.y, c.z + 0.4, cos(a) * 0.03, sin(a) * 0.03, 0.02, 16) end
      sfx("cell", hero)
    end
  end
  if hero.ground and floor(hero.x) == exit.x and floor(hero.y) == exit.y and abs(hero.z - Hm[exit.x][exit.y]) < 0.06 then
    if DUO then hero.out = true -- 둘 다 서야 끝난다 (step)
    else
      phase = "clear"; phaseT = 0; hero.x = exit.x + 0.5; hero.y = exit.y + 0.5
      sfx("clear")
    end
  end
  if hero.z < -2.5 then
    if DUO then hero.fallT = 0 else phase = "fall"; phaseT = 0 end -- 둘이 할 때는 떨어진 사람만 멈춘다
    say(hero, "떨어졌다! 다시 해 보자", 80); sfx("fall", hero)
  end
  return pushing
end
local function respawn(h) -- 마지막 안전한 자리로. 그 사이 상자가 와 있으면 그 위로
  local s = h.safe
  h.x, h.y, h.z = s.x, s.y, s.z + 0.01
  for _ = 1, 3 do if collides(h.x, h.y, h.z) then h.z = h.z + 1 end end
  h.vx, h.vy, h.vz = 0, 0, 0
  h.ground = true
  h.batt = st.hover and max(h.batt, 30) or 0
end

-- 논리 한 틱
local function step()
  tick = tick + 1
  view.cam()
  local press = false -- 누구든 B 를 막 눌렀나 (카드 넘기기)
  for _, h in ipairs(heroes) do
    h.jPress = h.keys.jump and not h.jumpPrev
    h.jumpPrev = h.keys.jump
    press = press or h.jPress
  end
  if phase == "intro" then
    phaseT = phaseT + K
    if phaseT > 70 or (phaseT > 20 and press) then phase = "play"; for _, h in ipairs(heroes) do h.msgT = 240 end end
    stepWorld(); return
  end
  if phase == "clear" then
    phaseT = phaseT + K
    for _, h in ipairs(heroes) do
      if h.rotA then rotStep(h) end
      h.z = h.z + min(0.06, phaseT * 0.002) * K
      if tick % 2 == 0 then spark(h.x + (rnd() - 0.5) * 0.6, h.y + (rnd() - 0.5) * 0.6, h.z, 0, 0, 0.03, 20) end
    end
    stepParts()
    if phaseT > 70 then phase = "card"; phaseT = 0 end
    return
  end
  if phase == "card" then
    phaseT = phaseT + K
    if phaseT > 30 and press then
      totalCells = totalCells + cellsGot
      if stageIdx < #STAGES then load(stageIdx + 1) else phase = "end"; phaseT = 0 end
    end
    return
  end
  if phase == "end" then
    phaseT = phaseT + K
    if phaseT > 60 and press then totalCells = 0; load(1) end
    return
  end
  if phase == "fall" then -- 혼자 할 때만 (둘이면 hero.fallT)
    phaseT = phaseT + K
    stepParts()
    if phaseT >= 30 and phaseT - K < 30 then respawn(hero) end
    if phaseT > 44 then phase = "play" end
    return
  end
  if rotA and not DUO then rotStep(hero); return end -- 혼자면 도는 동안 세상이 멈춘다
  stepWorld()
  local pushing = false
  for _, h in ipairs(heroes) do
    hero = h
    if h.rotA then rotStep(h) end
    if h.fallT then
      local t = h.fallT
      h.fallT = t + K
      if t < 30 and h.fallT >= 30 then respawn(h) end
      if h.fallT > 44 then h.fallT = nil end
    else
      pushing = stepHero(h.jPress, h.keys.jump) or pushing
    end
  end
  hero = heroes[ME]
  if not pushing then for _, c in ipairs(crates) do c.push = max(0, c.push - K) end end -- 아무도 밀지 않으면 힘이 빠진다
  if DUO then
    local a, b = heroes[1], heroes[2]
    if a.out and b.out then phase = "clear"; phaseT = 0; sfx("clear")
    elseif a.out then say(a, "출구에서 친구를 기다린다", 10)
    elseif b.out then say(b, "출구에서 친구를 기다린다", 10) end
  end
  stepParts()
  for _, h in ipairs(heroes) do if h.msgT > 0 then h.msgT = h.msgT - K end end
end

-- ── 그리기 ───────────────────────────────────────────────────
-- 먼지 덩어리: {cx, cy, rx, ry, a} 를 모았다가 fog 한 번 (C 가 밀도를 더해 8×8 Bayer · 결 잡음으로 찍는다)
local FOG, nFog = {}, 0
local function densAdd(cx, cy, rx, ry, amp)
  FOG[nFog + 1], FOG[nFog + 2], FOG[nFog + 3], FOG[nFog + 4], FOG[nFog + 5] = cx, cy, rx, ry, amp
  nFog = nFog + 5
end
local function addDust(p)
  local f = p[7] / p[8]
  local cx, cy = projf(p[1], p[2], p[3])
  local jet = p[9] == "jet"
  local rx = jet and 2 + 4 * f or 3 + 10 * f ^ 0.7
  local lift = (p[9] == "dust") and 0.5 * p[7] * p[7] * 0.02 or 0
  densAdd(cx, cy - lift, rx, rx * 0.55, p[10] * (1 - f) ^ 1.4)
end
local function addSDust(p)
  local age = p[9]
  local f = age / p[10]
  local cx, cy = p[4] + (OX - p[12]) + p[6] * age, p[5] + (OY - p[13]) + p[7] * age - 0.036 * age * age
  local rx = p[11] and 2 + 4 * f ^ 0.7 or 3 + 7 * f ^ 0.7
  local pulse = p[11] and (((tick // 40) % 2 == 0) and 1.25 or 0.8) or 1
  densAdd(cx, cy, rx, rx * 0.55, p[8] * (1 - f) ^ 1.4 * pulse)
end
local FOG_OPT = { jitter = 0.35, max = 0.9 }
local function flushDust()
  if nFog == 0 then return end
  for i = #FOG, nFog + 1, -1 do FOG[i] = nil end
  fog(FOG, FOG_OPT)
  nFog = 0
end
local function drawSpark(p)
  local q = proj(p[1], p[2], p[3])
  local x, y = q[1], q[2]
  local s = p[7] < p[8] * 0.5 and 2 or 1
  line(x - s, y, x + s, y, 1); line(x, y - s, x, y + s, 1)
end

local function heroDir(hero)
  local a, b = hero.fx * CS - hero.fy * SN, hero.fx * SN + hero.fy * CS
  if abs(a) >= abs(b) then return a > 0 and "SE" or "NW" end
  return b > 0 and "SW" or "NE"
end
local heroSnap = {} -- 그린 로봇들. after = 그 뒤 무엇이든 더 그렸나 (아니면 가려질 수 없다 → 검사 생략)
local function heroAfter() for i = 1, #heroSnap do heroSnap[i].after = true end end
local XSTEP = DUO and 4 or 2 -- 로봇이 둘이면 표본을 하나 걸러 (둘 값이 혼자와 비슷하게)
local function heroXray(snap, nxt) -- nxt = 그 뒤에 그린 로봇: 블록에 가려지면 체크 무늬 윤곽으로 위치를 보여 준다
  if not snap.after then return end
  local sp, x0, y0 = snap.sp, snap.x0, snap.y0
  -- 바뀐 점 비율은 마스크 점 아홉 개에 하나만 보고 어림한다 (Lua 명령 절약). 표본 자리는 SAMP, 그 점 색은 장마다 글 (sp.samp, "0" · "1")
  local t, c = SAMP, sp.samp
  local hid, tot = 0, 0
  if nxt and abs(nxt.x0 - x0) < HMW and abs(nxt.y0 - y0) < sp.h then -- 두 로봇이 겹쳤다: 상대에 가린 점은 세지 않는다
    for i = 1, #t, XSTEP do
      local X, Y = x0 + t[i], y0 + t[i + 1]
      if X >= 0 and Y >= 0 and X < W and Y < H and (X < nxt.x0 or X >= nxt.x0 + HMW or Y < nxt.y0 or Y >= nxt.y0 + sp.h) then
        tot = tot + 1
        if pget(X, Y) + 48 ~= byte(c, (i + 1) >> 1) then hid = hid + 1 end
      end
    end
  elseif x0 >= 0 and y0 >= 0 and x0 + t.mx < W and y0 + t.my < H then -- 표본이 다 화면 안
    tot = (#t - 2) // XSTEP + 1
    for i = 1, #t, XSTEP do if pget(x0 + t[i], y0 + t[i + 1]) + 48 ~= byte(c, (i + 1) >> 1) then hid = hid + 1 end end
  else
    for i = 1, #t, XSTEP do
      local X, Y = x0 + t[i], y0 + t[i + 1]
      if X >= 0 and Y >= 0 and X < W and Y < H then
        tot = tot + 1
        if pget(X, Y) + 48 ~= byte(c, (i + 1) >> 1) then hid = hid + 1 end
      end
    end
  end
  if tot > 0 and hid / tot > 0.25 then spr("xray", x0, y0) end
end
local function drawHero(h)
  local hero = h
  -- 공중에 떴을 때만 그림자 (높이 읽기용)
  local stz = hero.stz -- 바로 앞 heroBB 가 구했다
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
  local name = (hero.me == 2 and "2" or "") .. heroDir(hero) .. "_" .. (hero.blink > 0 and "blink" or "open")
  local sp = HS[name]
  local fx, fy = heroFoot(hero)
  local lift = (hero.ground and not hero.moving and hero.idleT > 8) and 1 + ((hero.idleT // 40) % 2) or 1
  local x0, y0 = round(fx - sp.w / 2), round(fy) - sp.h + 1 - lift
  spr(name, x0, y0)
  heroSnap[#heroSnap + 1] = { sp = sp, x0 = x0, y0 = y0, after = false }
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
  -- 원 위 · 아래 줄 전체가 검은 띠는 사각형 하나씩 (줄마다 line 대신)
  local ya = max(0, cy - floor(r))      -- dy² ≤ r² 인 첫 줄
  local yb = min(H - 1, cy + floor(r))  -- 마지막 줄
  if ya > 0 then rect(0, 0, W, ya, 1, true) end
  if yb < H - 1 then rect(0, yb + 1, W, H - 1 - yb, 1, true) end
  for y = ya, yb do
    local dy = y - cy
    local hw = sqrt(r * r - dy * dy)
    local xa, xb = ceil(cx - hw), floor(cx + hw)
    if xa > 0 then line(0, y, xa - 1, y, 1) end
    if xb < W - 1 then line(xb + 1, y, W - 1, y, 1) end
  end
end

-- 둘이 할 때: 처음 얼마 동안 내 머리 위 「나」, 상대가 화면 밖이면 가장자리에 화살표
local function duoHud()
  if phase ~= "play" then return end
  if tick < 400 and not hero.fallT then
    local fx, fy = heroFoot(hero)
    local x, y = round(fx), round(fy) - 58 - (tick // 16) % 2
    rbox(x - 9, y, x + 9, y + 16, 0)
    txt("나", x - 5, y)
  end
  local o = heroes[3 - ME]
  if o.fallT then return end
  local fx, fy = heroFoot(o)
  fy = fy - 18
  if fx > -8 and fx < W + 8 and fy > -8 and fy < H + 8 then return end
  local x, y = max(16, min(W - 17, fx)), max(44, min(H - 17, fy))
  local dx, dy = fx - x, fy - y
  local l = max(1, hypot(dx, dy)); dx, dy = dx / l, dy / l
  local function tri(a, c)
    poly({ round(x + dx * a), round(y + dy * a), round(x - dx * a * 0.7 - dy * a * 0.9), round(y - dy * a * 0.7 + dx * a * 0.9),
      round(x - dx * a * 0.7 + dy * a * 0.9), round(y - dy * a * 0.7 - dx * a * 0.9) }, c, true)
  end
  tri(14, 0); tri(10, 1)
end

local function hud()
  if DUO then duoHud() end
  tab(stageIdx .. "  " .. st.name, 6, 6)
  local cs = "배터리 셀 " .. cellsGot .. "/" .. #cells
  tab(cs, W - 6 - tabW(cs), 6)
  if st.hover then
    -- 에너지: 위 상자와 같은 높이 · 여백, 흰 바탕 둥근 테두리. 바는 글자 높이 (11 줄) 의 테두리 상자 + 안쪽 1 px 띄워 채움
    local y, label, bw = 6 + TAB_H + 3, "에너지", 44
    local lw = textW(label) - 1
    local bx = 6 + TAB_PAD + lw + 6
    rbox(6, y, bx + bw + TAB_PAD - 1, y + TAB_H - 1, 0)
    txt(label, 6 + TAB_PAD, y)
    rect(bx, y + 3, bw, 11, 1)
    local fill = round((bw - 4) * hero.batt / 100)
    if fill > 0 then rect(bx + 2, y + 5, fill, 7, hero.batt < 25 and PAT.m or 1, true) end
  end
  if phase == "play" and hero.msgT > 0 then
    local msg = hero.msg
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
  local ft = phase == "fall" and phaseT or hero.fallT
  if ft and ft < 30 and ft > 12 then iris(max(0, 260 - ft * 14)) end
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
local function heroBB(hero)
  local fx, fy = heroFoot(hero)
  local b = { fx - 20, fy - 42, fx + 20, fy + 5 }
  local stz = supportTop(hero.x, hero.y, hero.z + 0.01)
  hero.stz = stz
  if stz > -9 then
    local cx, cy = projf(hero.x, hero.y, stz)
    b[1] = min(b[1], cx - 15); b[2] = min(b[2], cy - 8); b[3] = max(b[3], cx + 15); b[4] = max(b[4], cy + 8)
  end
  return b
end

-- ── 정적 배경 ────────────────────────────────────────────────
-- 움직이지 않는 것 (바깥 벽 · 구덩이 · 고정 블록 · 스위치 · 출구 무늬) 은 런타임 아이소 렌더러 iso 가 그린다 (render 안 isoBuild).

-- 이번 프레임 면 방향 (faceVis 를 상자마다 부르지 않게) — VIS 는 cuboid 위에
local function visBegin()
  for _, f in ipairs(FACES) do VIS[f] = faceVis(f) end
end

local WH = 3      -- 바깥 벽 높이
local WGEN = 0    -- 방 모양 세대 (load · remap 마다) — iso 격자를 다시 채운다
resetWorld = function() WGEN = WGEN + 1 end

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
  for _, o in ipairs(heroes) do
    o.k, o.kz = depth(o.x, o.y, o.z) + 0.45, nil
    if TH == 0 then
      local a, b = rot(o.x, o.y)
      local h = floor(o.z + 0.01)
      o.k, o.kz = floor(a) + floor(b) + h + 2.5, h - 0.5
    end
    o.d = depth(o.x, o.y, o.z) -- 먼지의 앞 · 뒤 나누기는 실제 깊이로, 그리는 깊이는 로봇 (k) 바로 앞 · 뒤
  end
  -- 먼지: 로봇마다 (가까운 쪽) 뒤 · 앞 두 묶음, 묶음마다 밀도장 한 장으로 모아 한 번에 디더
  for hi, h in ipairs(heroes) do
    local hk, hd = h.k, h.d
    local o = heroes[3 - hi]
    local function mine(p) -- 이 로봇에 가까운 입자인가
      local a, b = abs(p[1] - h.x) + abs(p[2] - h.y), abs(p[1] - o.x) + abs(p[2] - o.y)
      return a < b or a == b and hi == 1
    end
    -- 묶음마다 입자 목록 (예전처럼 입자마다 { d, 함수, 범위 } 표를 만들지 않는다 — 순서 · 범위는 같다)
    local groups, gsd = { {}, {} }, { {}, {} } -- 입자 · 화면 먼지인가
    local gk = { -1e9, -1e9 }
    local gbs = { { 1e9, 1e9, -1e9, -1e9 }, { 1e9, 1e9, -1e9, -1e9 } }
    local function add(gi, d, p, sd, x0, y0, x1, y1)
      local g, b = groups[gi], gbs[gi]
      g[#g + 1] = p; gsd[gi][#g] = sd
      if d > gk[gi] then gk[gi] = d end
      b[1] = min(b[1], x0); b[2] = min(b[2], y0); b[3] = max(b[3], x1); b[4] = max(b[4], y1)
    end
    for _, p in ipairs(parts) do
      if p[9] ~= "spark" and (not o or mine(p)) then
        local d = depth(p[1], p[2], p[3])
        local cx, cy = projf(p[1], p[2], p[3])   -- 범위는 addDust 와 같은 식 (반지름 최대 13, 떠오름 lift)
        if p[9] == "dust" then cy = cy - 0.5 * p[7] * p[7] * 0.02 end
        add(d < hd and 1 or 2, d, p, false, cx - 17, cy - 11, cx + 17, cy + 12)
      end
    end
    for _, p in ipairs(sdust) do
      if not o or mine(p) then
        local d = depth(p[1], p[2], p[3])
        local age = p[9]
        local cx, cy = p[4] + (OX - p[12]) + p[6] * age, p[5] + (OY - p[13]) + p[7] * age - 0.036 * age * age
        add(d < hd and 1 or 2, d, p, true, cx - 14, cy - 9, cx + 15, cy + 10)
      end
    end
    for gi, g in ipairs(groups) do
      if #g > 0 then
        local k = gk[gi] + 0.1
        local sd = gsd[gi]
        push(gbs[gi], gi == 1 and min(k, hk - 0.01) or max(k, hk + 0.01), function()
          for i, p in ipairs(g) do if sd[i] then addSDust(p) else addDust(p) end end
          flushDust()
        end)
      end
    end
  end
  for _, p in ipairs(parts) do if p[9] == "spark" then local q = proj(p[1], p[2], p[3]); push({ q[1] - 4, q[2] - 4, q[1] + 4, q[2] + 4 }, depth(p[1], p[2], p[3]) + 0.2, function() drawSpark(p) end) end end
  for _, h in ipairs(heroes) do
    local ft = phase == "fall" and phaseT or h.fallT
    if not ft or ft >= 30 or ft % 4 < 2 then push(heroBB(h), h.k, function() drawHero(h) end, nil, h.kz) end
  end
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
-- 아이소 렌더러 (iso): 벽 · 구덩이 · 블록을 깊이 순으로 그리고 움직이는 것 · 주차한 것은 그 사이에 끼워 부른다.
-- 격자 (칸마다 모양 번호) 는 방 모양이 바뀔 때 (WGEN) 채우고, 스위치 · 메운 구덩이는 staticKey 가 바뀔 때 맞춘다.
local ISO, isoGen, isoKey = nil, nil, nil
local IB, ISW, IEXIT, ISCR, IPIT = 1, 2, 4, 5, 6 -- 블록 · 스위치 (꺼짐 2, 켜짐 3) · 출구 · 긁힘 · 구덩이
local IWALL = { W = 10, N = 13, E = 16, S = 19 } -- 벽 변마다 +0 아래 · +1 맨 위 (윗면) · +2 창
local IVIEW = { cs = 1, sn = 0, cx = 0, cy = 0, ox = 0, oy = 0, s = S, skip = {}, kmin = -1e9 }
local IOBJ = {}
-- 바깥 벽 (변마다 모양 번호가 달라 가까운 변을 skip 한다 — 방을 돌린 뒤에도 다시 놓는다): z = 1 줄에 한 칸 걸러 창
local function isoWalls(w)
  -- 칸 줄마다 높이 z 의 모양: 아래 · (z = 1 한 칸 걸러) 창 · 맨 위 — 변마다 id + 0 · +2 · +1
  local set = w.set
  for z = 0, WH - 1 do
    local top = z == WH - 1
    for i = -1, N do
      local win = z == 1 and (i + 100) % 2 == 0
      local o = win and 2 or top and 1 or 0
      set(w, i, -1, z, IWALL.N + o); set(w, i, N, z, IWALL.S + o)
      if i >= 0 and i < N then set(w, -1, i, z, IWALL.W + o); set(w, N, i, z, IWALL.E + o) end
    end
  end
end
local function isoBuild()
  local w = iso.new(-1, -1, -1, N + 2, N + 2, max(WH, MAXH) + 1)
  w:style(IB, { top = PAT.w, right = PAT.m, left = PAT.l })
  w:style(ISW, { top = PAT.w, right = PAT.m, left = PAT.l, inset = { 0.2, PAT.k } })
  w:style(ISW + 1, { top = PAT.w, right = PAT.m, left = PAT.l, inset = { 0.2, PAT.m } })
  w:style(IEXIT, { top = PAT.w, right = PAT.m, left = PAT.l, rings = { 0.12, 0.26, 0.38 } })
  w:style(ISCR, { top = PAT.w, right = PAT.m, left = PAT.l, mark = { 0.3, 0.6, 3, 1 } })
  -- 구덩이 바닥: z = −0.6 의 어두운 판 (깊이는 칸 x + y — 옆 바닥 블록 뒤)
  w:style(IPIT, { top = PAT.d, right = false, left = false, h = 0.4, edges = "none", solid = false, bias = -0.5 })
  -- 바깥 벽은 방 블록 면을 가리지 않는다 (solid = false), 테두리는 다
  for _, id in pairs(IWALL) do
    w:style(id, { top = false, right = PAT.l, left = PAT.l, edges = "all", solid = false })
    w:style(id + 1, { top = PAT.w, right = PAT.l, left = PAT.l, edges = "all", solid = false })
    w:style(id + 2, { top = false, right = PAT.l, left = PAT.l, edges = "all", solid = false, window = { 0.3, 0.7, 0.25, 0.75, PAT.k } })
  end
  isoWalls(w)
  for x = 0, N - 1 do
    local HmX = Hm[x]
    for y = 0, N - 1 do
      local hgt = HmX[y]
      for z = 0, hgt - 1 do
        local id = IB
        if z == hgt - 1 and exit.x == x and exit.y == y then id = IEXIT
        elseif z == hgt - 1 and (x * 7 + y * 3 + z) % 5 == 0 then id = ISCR end
        w:set(x, y, z, id)
      end
    end
  end
  ISO, isoGen, isoKey = w, WGEN, nil
end
-- 방을 돌리면 (remap) 격자를 C 로 돌리고 (블록 · 장식이 칸을 따라간다) 벽만 다시 놓는다
rotateWorld = function(d)
  if ISO and isoGen == WGEN then ISO:rotate(d); isoWalls(ISO) else WGEN = WGEN + 1 end
  isoKey = nil
end
-- 격자를 지금 상태로 (key = staticKey(): 방 모양 세대 · 스위치 · 구덩이를 메운 상자)
local function isoPrep(key)
  if isoGen ~= WGEN then isoBuild() end
  if key == isoKey then return end
  local w = ISO
  for _, s in ipairs(sws) do w:set(s.x, s.y, Hm[s.x][s.y] - 1, s.on and ISW + 1 or ISW) end
  for x = 0, N - 1 do for y = 0, N - 1 do if Hm[x][y] == 0 then w:set(x, y, -1, IPIT) end end end
  for _, c in ipairs(crates) do if c.z == 0 and Hm[c.x] and Hm[c.x][c.y] == 0 then w:set(c.x, c.y, -1, 0) end end
  isoKey = key
end
-- 그리기: objs = { 깊이, z, 함수, 인자, … } n 개, kmin 보다 뒤 칸은 빼기 → 그린 칸 수, 마지막 물체 뒤 칸 수
local function isoDraw(objs, n, kmin)
  local v = IVIEW
  v.cs, v.sn, v.cx, v.cy, v.ox, v.oy, v.kmin = CS, SN, N / 2, N / 2, OX, OY, kmin or -1e9
  -- 바깥 벽은 지금 화면에서 먼 쪽 두 변만 (가까운 변은 방을 가린다)
  local sk, ns = v.skip, 0
  for side, id in pairs(IWALL) do
    local o = FN[side]
    if o[1] * CS - o[2] * SN + o[1] * SN + o[2] * CS > -0.02 then
      sk[ns + 1], sk[ns + 2], sk[ns + 3] = id, id + 1, id + 2; ns = ns + 3
    end
  end
  for m = #sk, ns + 1, -1 do sk[m] = nil end
  return ISO:draw(v, objs, n)
end
local DL = {}
-- 사각형 (clip 은 부르는 쪽이) 안: 정적 (깊이 kmin 이상) 과 list (움직이는 것 · 주차한 것, 깊이 순 nd 개) 를 합쳐 가며 그린다.
-- 깊이가 같으면 z (칸 z · 물체 kz) 가 작은 것 먼저. 주인공 뒤에 무엇이든 그렸으면 가림 검사 (heroAfter).
local function callObj(d) heroAfter(); d.f(d.a) end
local function drawMerged(kmin, list, nd)
  for m = 1, nd do
    local d, j = list[m], m * 4
    IOBJ[j - 3], IOBJ[j - 2], IOBJ[j - 1], IOBJ[j] = d.k, d.kz, callObj, d
  end
  local _, after = isoDraw(IOBJ, nd, kmin)
  if after > 0 then heroAfter() end
end
local PARK, PL = {}, {} -- 이번 프레임 주차한 것 (깊이 순) · 사각형에 닿는 것
local function drawBg(r) -- 배경 = 정적 전부 + 주차한 것
  local nd = 0
  for _, p in ipairs(PARK) do if bbHit(p.b, r) then nd = nd + 1; PL[nd] = p end end
  for m = #PL, nd + 1, -1 do PL[m] = nil end
  drawMerged(-1e9, PL, nd)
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
local bgKey = nil
local function staticBackground()
  local key = staticKey()
  if key ~= bgKey then isoPrep(key); bgKey = key; saveOX = nil end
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

render = function()
  -- 스테이지 첫 프레임은 조리개 반지름 0 (화면이 다 검고 가운데는 제목 상자) → 격자만 채우고 방은 다음 프레임부터 그린다
  -- (불러오기 · 격자 채우기 · 첫 그리기가 한 프레임에 몰리지 않게)
  if phase == "intro" and phaseT == 0 then isoPrep(staticKey()); cls(1); pattern_origin(); hud(); return end
  visBegin()
  -- 세상의 회색 무늬 (poly · fog · 그림자) 를 화면이 아니라 세상에 붙인다: 화면을 밀어 되살려도 (screen_load(dx, dy)) 이어진다
  pattern_origin(OX, OY)
  if TH ~= 0 or rotA then
    -- 도는 중: 전부 그린다
    saveOX = nil
    cls(0)
    -- 정적인 것은 iso 가, 움직이는 것 (깊이 · 그리기) 은 그 사이에 (같은 깊이면 칸 다음 — 도는 중에는 깊이가 실수라 드물다)
    isoPrep(staticKey()); bgKey = nil
    local n = 0
    buildDynamic(function(b, k, f) local j = n * 4; IOBJ[j + 1], IOBJ[j + 2], IOBJ[j + 3], IOBJ[j + 4] = k, false, f, false; n = n + 1 end)
    heroSnap = {}
    isoDraw(IOBJ, n)
    heroAfter() -- 주인공 뒤에 블록을 그렸는지 모른다 → 가림 검사는 늘
  else
    local dyn, n, seen = {}, 0, {}
    for m = #PARK, 1, -1 do PARK[m] = nil end
    -- 이번 프레임에 배경을 통째로 다시 그리면 (staticBackground 와 같은 조건) 가만히 있을 만한 것 (열쇠가 있는 것) 은 바로 주차 —
    -- 다음 프레임에 하나씩 배경으로 옮기며 사각형마다 다시 그리지 않게
    local full = staticKey() ~= bgKey or not saveOX or abs(OX - saveOX) >= W // 2 or abs(OY - saveOY) >= H // 2
    buildDynamic(function(b, k, f, sig, kz)
      n = n + 1
      local it = { k = k, i = 100000 + n, f = f, b = b, sig = sig, kz = kz or ZDYN }
      -- 주차는 앞 프레임에도 같은 열쇠 (모습) 였던 것만 (배경을 통째로 그리는 프레임은 모두) — 움직이는 리프트 · 문은 열쇠가 매번 바뀌어 그냥 움직이는 것으로
      if sig then seen[sig] = true end
      if sig and (full or sigPrev[sig]) then PARK[#PARK + 1] = it else dyn[#dyn + 1] = it end
    end)
    sigPrev = seen
    if #PARK > 1 then table.sort(PARK, byK) end
    heroSnap = {}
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
      drawMerged(kmin, DL, nd)
    end
    clip()
  end
  for i, snap in ipairs(heroSnap) do heroXray(snap, heroSnap[i + 1]) end
  pattern_origin() -- HUD · 메뉴는 화면에
  hud()
end
end)()

-- ── 멈춤 메뉴 (START) ────────────────────────────────────────
local menu = nil   -- { sel = 1, stage = n, by = 연 사람 (둘이 할 때 — 연 사람이 고르고, 상대는 기다린다) }
local MENU = { "계속", "다시 하기", "스테이지", "이동 속도", "진동" }
if net then MENU[6] = DUO and "둘이 하기 끝내기" or "둘이 하기" end
local function drawMenu()
  if menu.by ~= ME then
    local s = "친구가 메뉴를 열었다"
    local w = textW(s) // 2
    rbox(200 - w - 16, 128, 200 + w + 16, 164, 0, true)
    txt(s, 200 - w, 138)
    return
  end
  local x0, x1 = 110, 290
  local y0 = 144 - 11 * #MENU - 19 -- 줄이 늘어도 가운데
  local y1 = y0 + 38 + 22 * #MENU
  rbox(x0, y0, x1, y1, 0, true)
  txt("멈춤", 200 - textW("멈춤") // 2, y0 + 8)
  for i, s in ipairs(MENU) do
    local label = s
    if i == 3 then label = "스테이지 " .. menu.stage end
    if i == 4 then label = "속도 " .. SPEEDS[speedIdx][1] end
    if i == 5 then label = "진동 " .. (vibeOn and "켬" or "끔") end
    local y = y0 + 30 + (i - 1) * 22
    if i >= 3 and i <= 5 then -- 좌우로 바꾸는 줄: 화살표는 양 끝 같은 여백, 글은 그 사이 가운데
      local xl, xr = x0 + 30, x1 - 28 - textW("▶") -- 28: 글자 폭에 든 오른쪽 빈칸 2 px 를 빼면 왼쪽과 같은 30
      txt("◀", xl, y); txt("▶", xr, y)
      txt(label, (xl + xr + textW("▶") - textW(label)) // 2, y)
    else
      txt(label, x0 + 30, y)
    end
    if menu.sel == i then circ(x0 + 18, y + 8, 3, 1, true) end
  end
end
local function menuInput()
  local by = menu.by
  local function btnp(k) return _G.btnp(k, by) end
  if btnp("up") then menu.sel = (menu.sel - 2) % #MENU + 1 end
  if btnp("down") then menu.sel = menu.sel % #MENU + 1 end
  if menu.sel == 3 then
    if btnp("left") then menu.stage = (menu.stage - 2) % #STAGES + 1 end
    if btnp("right") then menu.stage = menu.stage % #STAGES + 1 end
  end
  if menu.sel == 4 then -- 바로 바뀌고 저장 (A 를 누르지 않아도)
    local d = (btnp("left") and -1 or 0) + (btnp("right") and 1 or 0)
    if d ~= 0 then speedIdx = (speedIdx - 1 + d) % #SPEEDS + 1; save.set("speed", speedIdx) end
  end
  if menu.sel == 5 and (btnp("left") or btnp("right") or btnp("a")) then -- 켬 · 끔 (A 로도), 바로 저장
    if by == ME then -- 진동은 그 사람의 기기에서만
      vibeOn = not vibeOn
      if not DUO then save.set("vibe", vibeOn) end
      if not vibeOn then vibrate(0) end
    end
    return
  end
  if btnp("a") then
    if menu.sel == 2 then load(stageIdx)
    elseif menu.sel == 3 then totalCells = 0; load(menu.stage)
    elseif menu.sel == 6 then
      if DUO then net.stop("stage=" .. min(stageIdx, 7))
      else net.start{ data = string.format("stage=%d speed=%d", menu.stage, speedIdx) } end
    end
    menu = nil
  elseif btnp("b") or btnp("start") then
    menu = nil
  end
  if not menu then for _, h in ipairs(heroes) do h.jumpPrev = true end end   -- 메뉴를 닫은 B 가 점프가 되지 않게
end

-- ── 생명주기 ─────────────────────────────────────────────────
function init()
  collectgarbage("incremental", 120, 400)   -- 매 프레임 그릴 목록 · 꼭짓점 표가 생겼다 버려진다 — 젊은 것을 자주 치운다
  local sp = save.get("speed", 1)
  if SPEEDS[sp] then speedIdx = sp end
  vibeOn = save.get("vibe", true) ~= false
  -- 둘이 하기로 들어왔거나 (방 주인의 스테이지 · 속도), 끝나고 돌아왔다 (하던 스테이지)
  local d = net and net.data() or ""
  local v = tonumber(d:match("speed=(%d+)"))
  if DUO and SPEEDS[v] then speedIdx = v end
  local n = tonumber(d:match("stage=(%d+)"))
  load(STAGES[n] and n or 1)
end

function update()
  if menu then menuInput(); return end
  for p = 1, #heroes do
    if btnp("start", p) then menu = { sel = 1, stage = stageIdx, by = p }; return end
  end
  for p, h in ipairs(heroes) do
    local rotHeld, keys = btn("a", p), h.keys
    if rotHeld then
      if btnp("left", p) then rotate(1, h) elseif btnp("right", p) then rotate(-1, h) end
    end
    keys.up = not rotHeld and btn("up", p)
    keys.down = not rotHeld and btn("down", p)
    keys.left = not rotHeld and btn("left", p)
    keys.right = not rotHeld and btn("right", p)
    keys.jump = btn("b", p)
  end
  step(); step()     -- 한 프레임에 두 틱 (빠르기는 K 로 맞춘다)
  if DUO then
    for _, h in ipairs(heroes) do net.check(h.x, h.y, h.z, h.vz, h.batt, h.rot) end
    for _, c in ipairs(crates) do net.check(c.x, c.y, c.z) end
    net.check(stageIdx, phaseT, cellsGot)
  end
end

-- 두 기기가 어긋났을 때 (런타임이 부른다): 방 주인의 것으로 다시 맞춘다. 무너지는 발판 · 문 · 먼지는 처음부터
if DUO then
  function net_save()
    local t = { stageIdx, phase == "play" and 1 or 0, totalCells, speedIdx }
    local function add(...) for _, v in ipairs({ ... }) do t[#t + 1] = string.format("%.9g", v) end end
    for _, h in ipairs(heroes) do add(h.x, h.y, h.z, h.batt, h.rot, h.safe.x, h.safe.y, h.safe.z) end
    for _, c in ipairs(crates) do add(c.x, c.y, c.z) end
    for _, l in ipairs(lifts) do add(l.t) end
    for _, c in ipairs(cells) do add(c.got and 1 or 0) end
    return table.concat(t, " ")
  end
  function net_load(str)
    local t, i = {}, 0
    for v in str:gmatch("%S+") do t[#t + 1] = tonumber(v) end
    local function nx() i = i + 1; return t[i] end
    local function int() return floor(nx() + 0.5) end
    menu = nil
    local n, play = int(), int()
    totalCells, speedIdx = int(), int()
    load(n)
    local mine = 0
    for _, h in ipairs(heroes) do
      h.x, h.y, h.z, h.batt = nx(), nx(), nx(), nx()
      local rot = int()
      if h.me == ME then mine = rot else h.rot = rot end
      h.safe.x, h.safe.y, h.safe.z = nx(), nx(), nx()
      h.ground = false
    end
    for _, c in ipairs(crates) do c.x, c.y, c.z = int(), int(), int() end
    for _, l in ipairs(lifts) do l.t = nx() end
    for _, c in ipairs(cells) do c.got = int() == 1; if c.got then cellsGot = cellsGot + 1 end end
    for _ = 1, mine do view.turn(1) end
    heroes[ME].rot = mine
    if play == 1 then phase = "play"; for _, h in ipairs(heroes) do h.z = max(h.z, h.safe.z - 1) end end
    view.on(); camUpdate(true); view.off()
  end
end

function draw()
  view.on()
  render()
  if menu then drawMenu() end
  view.off()
end
