-- main.lua — 예시: 로봇을 움직여 별을 모은다 (스프라이트 · 한글 · 버튼 · 회색 디더 · 글꼴)
sprite("robot", {
  "....##....",
  "....##....",
  ".########.",
  ".#oooooo#.",
  "##o#oo#o##",
  ".#oooooo#.",
  ".#o####o#.",
  ".#++++++#.",
  "..#....#..",
  ".##....##.",
})
sprite("star", {
  "...#...",
  "...#...",
  "#######",
  ".#####.",
  "..###..",
  ".##.##.",
  "##...##",
})

function init()
  x, y = 190, 200
  face = false
  score = 0
  talk = 0          -- 말풍선 남은 프레임
  new_star()
  log("시작!")
end

function new_star()
  sx, sy = 20 + rnd(360), 40 + rnd(200)
end

function update()
  if btn("left")  then x = x - 3; face = true end
  if btn("right") then x = x + 3; face = false end
  if btn("up")    then y = y - 3 end
  if btn("down")  then y = y + 3 end
  x = math.max(0, math.min(380, x))
  y = math.max(24, math.min(240, y))
  -- 로봇은 2배라 20x20, 별은 7x7
  if math.abs((x + 10) - (sx + 3)) < 13 and math.abs((y + 10) - (sy + 3)) < 13 then
    score = score + 1
    log("별 %d개", score)
    new_star()
  end
  if btnp("a") then
    log("안녕!")
    talk = 60
  end
  if talk > 0 then talk = talk - 1 end
end

function draw()
  cls(0)
  rect(0, 22, 400, 240, gray(2), true)          -- 옅은 회색 바탕
  -- 회색 17단계 띠 (gray(0) 흰색 .. gray(16) 검정)
  for i = 0, 16 do
    rect(i * 23 + 4, 266, 22, 14, gray(i), true)
  end
  text(8, 3, "MONO42 안녕하세요", { font = "galmuri11" })
  local s = "별 " .. score
  text(392 - text_width(s, { font = "galmuri11" }), 3, s, { font = "galmuri11" })
  line(0, 21, 399, 21)
  spr("star", sx, sy)
  rect(x + 2, y + 20, 16, 3, gray(10), true)     -- 로봇 그림자
  spr("robot", x, y, { flip = face, scale = 2 })
  if talk > 0 then
    -- 말풍선: 폭 120 에서 줄바꿈, 회색 바탕 위라 흰 테두리
    local msg = "안녕하세요! 별을 모으는 중이에요."
    local opt = { font = "galmuri11", wrap = 120, outline = 0 }
    local w, h = text_width(msg, opt)
    local bx, by = math.min(x + 24, 396 - w - 8), math.max(26, y - h - 12)
    rect(bx - 4, by - 3, w + 8, h + 6, 0, true)
    rect(bx - 4, by - 3, w + 8, h + 6, 1)
    text(bx, by, msg, opt)
  end
  rect(0, 284, 400, 16, 1, true)
  text(8, 286, "방향키: 이동   A: 인사", { font = "galmuri9", c = 0 })
end
