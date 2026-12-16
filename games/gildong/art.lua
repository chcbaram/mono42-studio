-- art.lua — 프레임 그림 (tools/png2sprite.py 로 만든 art/*.lua) 을 읽어 동작별로 그린다.
-- 그림 파일이 없는 동작은 false 를 돌려주고, main.lua 는 코드로 그린 옛 모습을 쓴다.
--
-- 그림 시트 (모두 오른쪽을 봄 — 왼쪽은 뒤집어 그림, 같은 축척으로 변환: --scale 같은 값):
--   art/gd_idle.lua   서기 · 숨쉬기          art/gd_walk.lua   걷기 (살금살금 대신으로도)
--   art/gd_run.lua    달리기                 art/gd_jump.lua   웅크림 · 솟음 · 정점 · 떨어짐 · 착지
--   art/gd_hang.lua   매달림 · 당김 · 무릎 · 넘어감 · 일어섬
--   art/gd_sword.lua  뽑기 · 겨눔 · 준비 · 베기 · 막기 · 맞음
--   art/gd_sneak.lua  살금살금               art/gd_fall.lua   꽈당
--   art/pj.lua        포졸: 서기 · 걷기 2 · 준비 · 치기 · 어질 · 졸기 2
local M = {}
local FPS = fps()           -- 게임 fps (아래 cycle 의 fps 는 동작 빠르기)

local SHEETS = { "gd_idle", "gd_walk", "gd_run", "gd_jump", "gd_hang", "gd_sword", "gd_sneak", "gd_fall", "pj" }
local sheet = {}            -- 이름 → { n, w = {}, h = {}, foot = {} }

function M.load()
  for _, name in ipairs(SHEETS) do
    local ok, s = pcall(require, "art." .. name)
    if ok and type(s) == "table" and s.frames then
      local t = { n = #s.frames, w = {}, h = {}, foot = s.foot or {}, top = s.top or {}, knot = s.knot }
      for i, rows in ipairs(s.frames) do
        t.w[i], t.h[i] = sprite(name .. i, rows)
      end
      sheet[name] = t
      s.frames = nil   -- 그림은 스프라이트 공간으로 옮겼다: 글자 줄은 버린다 (require 가 표를 기억하므로)
    end
  end
end

function M.has(name) return sheet[name] ~= nil end
function M.info(name) return sheet[name] end   -- { n, w = {}, h = {}, foot = {} } 또는 nil (동작 시험 화면용)
M.SHEETS = SHEETS
function M.count(name) return sheet[name] and sheet[name].n or 1 end

local FL = { flip = true }

-- name 시트의 i 번째 프레임 (넘치면 마지막), x = 발 가운데, y = 발바닥 (화면 좌표).
-- top 이 있으면 y 는 그림 위쪽 (매달릴 때 손 = 턱). scale 은 확대 (동작 시험 화면용, 매듭 위치는 1 배 기준).
-- 그 시트에 매듭 위치가 있으면 M.kx · M.ky = 매듭의 화면 좌표 (머리띠 끈을 코드로 그릴 자리), 없으면 nil.
function M.draw(name, i, x, y, face, top, scale)
  local t = sheet[name]
  if not t then return false end
  i = math.floor(i)
  if i > t.n then i = t.n elseif i < 1 then i = 1 end
  local w, h = t.w[i], t.h[i]
  local fx = t.foot[i] or w // 2
  local sc = scale or 1
  local sx = face < 0 and (x - (w - 1 - fx) * sc) or (x - fx * sc)
  local sy = top and (y - (t.top[i] or 0) * sc) or (y - h * sc + 1) -- top: 망점 위상 맞춤으로 위에 덧댄 줄은 빼고
  local opt = face < 0 and FL or nil
  if scale then opt = { flip = face < 0, scale = scale } end
  spr(name .. i, math.floor(sx), math.floor(sy), opt)
  local k = t.knot and t.knot[i]
  if k then
    M.kx = math.floor(sx) + (face < 0 and (w - 1 - k[1]) or k[1])
    M.ky = math.floor(sy) + k[2]
  else
    M.kx, M.ky = nil, nil
  end
  return true
end

-- 시간 t (프레임) 로 n 장을 fps 빠르기로 돌린 번호
function M.cycle(name, t, fps)
  local s = sheet[name]
  if not s then return 1 end
  return (t * fps // FPS) % s.n + 1
end

return M
