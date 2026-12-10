-- 그리기 위주 (Lua 명령은 적고 C 그리기가 많다): 한 프레임에 화면 가득.
sprite("box", {
  "################",
  "#oooooooooooooo#",
  "#o::::::::::::o#",
  "#o:++++++++++:o#",
  "#o:+%%%%%%%%+:o#",
  "#o:+%######%+:o#",
  "#o:+%#oooo#%+:o#",
  "#o:+%#o..o#%+:o#",
  "#o:+%#o..o#%+:o#",
  "#o:+%#oooo#%+:o#",
  "#o:+%######%+:o#",
  "#o:+%%%%%%%%+:o#",
  "#o:++++++++++:o#",
  "#o::::::::::::o#",
  "#oooooooooooooo#",
  "################",
})
local t = 0
function update() t = t + 1 end
function draw()
  cls()
  rect(0, 0, 400, 300, gray(4), true)              -- 화면 전체 회색
  for i = 0, 39 do rect((i * 37 + t) % 380, (i * 23) % 280, 20, 20, gray(i % 16), true) end
  for i = 0, 59 do line(0, i * 5, 399, 299 - i * 5, 1) end
  for i = 0, 9 do circ(40 + i * 35, 150, 15, 1, i % 2 == 0) end
  for i = 0, 63 do spr("box", (i % 16) * 25, (i // 16) * 25 + 160) end
  for i = 0, 5 do text(10, 10 + i * 18, "MONO42 속도 시험 frame " .. t, 1) end
end
