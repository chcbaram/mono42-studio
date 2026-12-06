-- main.lua — init() 은 불러올 때 한 번, 그 뒤 30 fps 로 update() → draw().

function init()
  x, y = 200, 150
end

function update()
  if btn("left")  then x = x - 2 end
  if btn("right") then x = x + 2 end
  if btn("up")    then y = y - 2 end
  if btn("down")  then y = y + 2 end
end

function draw()
  cls(0)
  text(8, 6, "{{TITLE}}", { font = "galmuri11" })
  circ(x, y, 6, 1, true)
end
