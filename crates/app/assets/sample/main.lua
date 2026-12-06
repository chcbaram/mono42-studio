-- main.lua — 예시: 로봇을 움직여 별을 모은다
sprite("robot", {
  "....##....",
  "....##....",
  ".########.",
  ".#oooooo#.",
  "##o#oo#o##",
  ".#oooooo#.",
  ".#o####o#.",
  ".########.",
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
  y = math.max(24, math.min(260, y))
  -- 로봇은 2배라 20x20, 별은 7x7
  if math.abs((x + 10) - (sx + 3)) < 13 and math.abs((y + 10) - (sy + 3)) < 13 then
    score = score + 1
    log("별 %d개", score)
    new_star()
  end
  if btnp("a") then log("안녕!") end
end

function draw()
  cls(0)
  text(8, 3, "MONO42 안녕하세요")
  text(312, 3, "별 " .. score)
  line(0, 21, 399, 21)
  spr("star", sx, sy)
  spr("robot", x, y, { flip = face, scale = 2 })
  rect(0, 284, 400, 16, 1, true)
  text(8, 284, "방향키: 이동   A: 인사", 0)
end
