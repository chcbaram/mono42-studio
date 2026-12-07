-- main.lua — 주크박스: MIDI 파일 재생 예제 (snd.midi · snd.midi_time).
--   ↑ ↓ (또는 곡 톡) 곡 고르기 · A 재생 / 멈춤 · B 멈춤
--   ← → 빠르기 (0.5 ~ 2 배, 재생 중이면 처음부터 다시) · 아래 「반복」 톡 = 한 곡 반복 켜기 / 끄기
--   곡이 끝나면 다음 곡으로 (반복이 켜 있으면 같은 곡을 계속)
-- 곡은 songs/ 폴더의 표준 MIDI 파일 (.mid, 형식 0 · 1). 내 곡을 넣으려면 파일을 songs/ 에 두고 아래 SONGS 에 한 줄.
-- 악기는 MIDI 의 프로그램 번호를 가까운 내장 악기로 (없으면 piano), 10 번 채널은 드럼.
-- 들어 있는 곡은 모두 Mutopia Project 의 Public Domain 악보 (출처는 design.md).

local SONGS = {
  { file = "songs/fur_elise.mid",   title = "엘리제를 위하여",  by = "베토벤" },
  { file = "songs/entertainer.mid", title = "The Entertainer", by = "조플린" },
  { file = "songs/gymnopedie1.mid", title = "짐노페디 1번",     by = "사티" },
  { file = "songs/minuet.mid",      title = "미뉴에트 G장조",   by = "바흐 (안나 막달레나)" },
  { file = "songs/ode.mid",         title = "환희의 송가",      by = "베토벤" },
}
local TEMPOS = { 0.5, 0.75, 1, 1.25, 1.5, 2 }

local ROW_Y, ROW_H = 50, 30           -- 곡 목록 위쪽 · 줄 높이
local sel, playing = 1, nil           -- 고른 곡 · 재생 중인 곡 번호
local tempo_i, loop = 3, false
local length = 0                      -- 재생 중인 곡 길이 (초, 빠르기 1 배)
local err                             -- 열지 못한 까닭

local function play(i)
  local s = SONGS[i]
  local ok, r = snd.midi(s.file, { loop = loop, tempo = TEMPOS[tempo_i] })
  if ok then
    playing, length, err = i, r, nil
  else
    playing, err = nil, s.file .. ": " .. r
  end
end

local function stop()
  snd.stop("midi")
  playing = nil
end

function update()
  if btnp("up") then sel = (sel - 2) % #SONGS + 1 end
  if btnp("down") then sel = sel % #SONGS + 1 end
  if btnp("a") then
    if playing == sel then stop() else play(sel) end
  end
  if btnp("b") then stop() end
  local t = tempo_i
  if btnp("left") and tempo_i > 1 then tempo_i = tempo_i - 1 end
  if btnp("right") and tempo_i < #TEMPOS then tempo_i = tempo_i + 1 end
  if t ~= tempo_i and playing then play(playing) end

  local px, py = touchp()
  if px then
    local i = (py - ROW_Y) // ROW_H + 1
    if py >= ROW_Y and i >= 1 and i <= #SONGS then
      sel = i
      if playing == i then stop() else play(i) end
    elseif py >= 260 and px >= 280 then
      loop = not loop
      if playing then play(playing) end
    end
  end

  -- 곡이 끝나면 다음 곡
  if playing and not snd.busy("midi") then
    sel = playing % #SONGS + 1
    play(sel)
  end
end

local function mmss(s)
  s = math.floor(s)
  return string.format("%d:%02d", s // 60, s % 60)
end

function draw()
  cls(0)
  text(12, 10, "♪ 주크박스", { scale = 2 })
  text(270, 16, "곡 " .. #SONGS .. " · MIDI", { font = "galmuri11" })
  line(0, 40, 399, 40, 1)

  local f = { font = "galmuri11" }
  for i, s in ipairs(SONGS) do
    local y = ROW_Y + (i - 1) * ROW_H
    local c = 1
    if i == sel then
      rect(4, y, 392, ROW_H - 4, 1, true)
      c = 0
    end
    text(12, y + 5, playing == i and "▶" or tostring(i), { font = "galmuri11", c = c })
    text(34, y + 5, s.title, { font = "galmuri11", c = c })
    local by = { font = "galmuri9", c = c }
    text(388 - text_width(s.by, by), y + 8, s.by, by)
  end

  -- 아래: 지난 시간 · 막대 · 빠르기 · 반복
  local y = 216
  line(0, y - 4, 399, y - 4, 1)
  local spd = TEMPOS[tempo_i]
  if err then
    text(12, y + 4, err, { font = "galmuri9", wrap = 376 })
  elseif playing then
    local total = length / spd
    local now = snd.midi_time() or 0
    if total > 0 then now = now % total end
    text(12, y + 2, mmss(now), f)
    text(388 - text_width(mmss(total), f), y + 2, mmss(total), f)
    rect(60, y + 6, 280, 10, 1)
    if total > 0 then rect(62, y + 8, math.floor(276 * now / total), 6, 1, true) end
  else
    text(12, y + 2, "A 재생 · ↑ ↓ 곡 고르기 · 곡을 톡", f)
  end
  if playing then
    text(12, y + 24, "♪ " .. SONGS[playing].title, { font = "galmuri9" })
  end
  text(12, 270, string.format("← → 빠르기 %.2g 배", spd), f)
  text(300, 270, (loop and "■" or "□") .. " 반복", f)
end
