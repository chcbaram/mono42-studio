-- main.lua — "모으기" 틀의 규칙: 이동 · 줍기 · 대화창 · 알림 · 엔딩.
-- 캐릭터 · 대사 · 목표 개수는 story.lua 에 있다 (이 파일을 고치지 않고 이야기를 바꿀 수 있다).
local S = require("story")

local FONT = "galmuri11"
local TOP, BOTTOM = 24, 282            -- 놀이 영역 (위 제목 줄 · 아래 안내 줄 사이)

sprite("hero", S.hero.sprite)
sprite("item", S.item.sprite)

local function size(spr_rows, scale)
  return #spr_rows[1] * scale, #spr_rows * scale
end
local HW, HH = size(S.hero.sprite, S.hero.scale)
local IW, IH = size(S.item.sprite, S.item.scale or 1)

-- ── 대화창: lines 를 한 장씩, A 로 넘긴다. 다 보면 after 상태로 ──
local function say(lines, after)
  if lines and #lines > 0 then
    dialog = { lines = lines, i = 1, after = after }
    state = "dialog"
  else
    state = after
  end
end

local function new_item()
  ix = 8 + rnd(400 - IW - 16)
  iy = TOP + 8 + rnd(BOTTOM - TOP - IH - 16)
end

function init()
  x, y = 200 - HW // 2, 150
  face = false
  score = 0
  talk = 0                  -- 말풍선 남은 프레임
  toast, toast_t = nil, 0   -- 알림
  new_item()
  say(S.intro, "play")
end

function update()
  if toast_t > 0 then toast_t = toast_t - 1 end
  if state == "dialog" then
    if btnp("a") then
      dialog.i = dialog.i + 1
      if dialog.i > #dialog.lines then
        state, dialog = dialog.after, nil
      end
    end
    return
  end
  if state == "end" then
    if btnp("start") or btnp("a") then init() end
    return
  end

  local sp = S.hero.speed
  if btn("left")  then x = x - sp; face = true end
  if btn("right") then x = x + sp; face = false end
  if btn("up")    then y = y - sp end
  if btn("down")  then y = y + sp end
  x = math.max(0, math.min(400 - HW, x))
  y = math.max(TOP, math.min(BOTTOM - HH, y))

  -- 겹치면 줍기
  if x < ix + IW and ix < x + HW and y < iy + IH and iy < y + HH then
    score = score + 1
    log("%s %d개", S.item.name, score)
    local m = S.milestones and S.milestones[score]
    if m then toast, toast_t = m, 60 end
    if score >= S.goal then
      -- 다 모은 횟수는 기기를 꺼도 남는다 (save.m42)
      save.set("clears", save.get("clears", 0) + 1)
      say(S.ending, "end")
    else
      new_item()
    end
  end

  if btnp("a") then talk = 60 end
  if talk > 0 then talk = talk - 1 end
end

-- ── 그리기 ──
local function bubble(msg)
  local opt = { font = FONT, wrap = 140, outline = 0 }
  local w, h = text_width(msg, opt)
  local bx = math.max(4, math.min(x + HW + 4, 396 - w - 8))
  local by = math.max(TOP + 4, y - h - 12)
  rect(bx - 4, by - 3, w + 8, h + 6, 0, true)
  rect(bx - 4, by - 3, w + 8, h + 6, 1)
  text(bx, by, msg, opt)
end

local function dialog_box(line)
  local bx, by, bw, bh = 8, 204, 384, 72
  rect(bx, by, bw, bh, 0, true)
  rect(bx, by, bw, bh, 1)
  rect(bx + 2, by + 2, bw - 4, bh - 4, 1)
  local name, words = line:match("^(.-):%s*(.*)$")
  local ty = by + 8
  if name then
    text(bx + 10, ty, name, { font = FONT, scale = 1 })
    text(bx + 11, ty, name, { font = FONT })                -- 한 px 겹쳐 굵게
    ty = ty + font_height() + 2
  else
    words = line
  end
  text(bx + 10, ty, words, { font = FONT, wrap = bw - 20 })
  if frame() // 15 % 2 == 0 then text(bx + bw - 18, by + bh - 16, "▼", { font = "galmuri9" }) end
end

function draw()
  cls(0)
  rect(0, TOP - 2, 400, BOTTOM - TOP + 2, gray(2), true)   -- 옅은 회색 바탕

  -- 위 제목 줄
  text(8, 3, S.title, { font = FONT })
  local s = string.format("%s %d/%d", S.item.name, score, S.goal)
  text(392 - text_width(s, { font = FONT }), 3, s, { font = FONT })
  line(0, TOP - 3, 399, TOP - 3)

  if state ~= "end" then spr("item", ix, iy, { scale = S.item.scale or 1 }) end
  rect(x + 2, y + HH, HW - 4, 3, gray(10), true)          -- 그림자
  spr("hero", x, y, { flip = face, scale = S.hero.scale })

  if talk > 0 and state == "play" then bubble(S.hero.talk) end
  if toast_t > 0 then
    local w = text_width(toast, { font = FONT, scale = 2 })
    text(200 - w // 2, 110, toast, { font = FONT, scale = 2, outline = 0 })
  end
  if state == "dialog" then dialog_box(dialog.lines[dialog.i]) end
  if state == "end" then
    local msg = save.get("clears", 0) .. "번째 완료 — A: 다시"
    local w = text_width(msg, { font = FONT, scale = 2 })
    text(200 - w // 2, 120, msg, { font = FONT, scale = 2, outline = 0 })
  end

  -- 아래 안내 줄
  rect(0, 284, 400, 16, 1, true)
  text(8, 286, S.hint, { font = "galmuri9", c = 0 })
end
