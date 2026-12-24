-- 둘이 별 줍기: 2인용 net 시험 (design.md)
local W, H = 800, 600 -- 화면보다 넓은 마당 (카메라가 사람마다 다르다)
local P, stars, tick, hold, opt

local function newStars()
  stars = {}
  for i = 1, 12 do
    stars["s" .. i] = { x = rnd(W - 40) + 20, y = math.random(20, H - 20), v = rnd(3) }
  end
end

local function reset()
  P = {}
  for p = 1, 2 do P[p] = { x = W / 2 + (p * 2 - 3) * 60, y = H / 2, vx = 0, vy = 0, n = 0 } end
  tick, hold = 0, 0
  newStars()
end

function init()
  opt = net and net.data() or ""
  reset()
  if net and not net.on() and opt ~= "" then -- 2인용이 끝나고 돌아왔다
    local n = tonumber(opt:match("best=(%d+)")) or 0
    if n > save.get("best", 0) then save.set("best", n) end
  end
end

local function step(p, q)
  local ax = (btn("right", p) and 1 or 0) - (btn("left", p) and 1 or 0)
  local ay = (btn("down", p) and 1 or 0) - (btn("up", p) and 1 or 0)
  if btnp("a", p) then ax, ay = ax * 12, ay * 12 end
  q.vx = (q.vx + ax * 0.7) * 0.9
  q.vy = (q.vy + ay * 0.7) * 0.9 + math.sin(tick * 0.13) * 0.05
  q.x = math.max(8, math.min(W - 8, q.x + q.vx))
  q.y = math.max(8, math.min(H - 8, q.y + q.vy))
end

function update()
  if not (net and net.on()) then
    if net and btnp("a") then net.start{ data = "" } end
    return
  end
  tick = tick + 1
  for p = 1, 2 do step(p, P[p]) end
  -- 별: 이름 차례는 pairs 에 맡기고, 값이 같은 것이 많은 정렬도 일부러 쓴다
  local order = {}
  for k, s in pairs(stars) do order[#order + 1] = s end
  table.sort(order, function(a, b) return a.v < b.v end)
  for i, s in ipairs(order) do
    net.check(s.x, s.y, s.v) -- 차례까지 같아야 한다
    for p = 1, 2 do
      local q = P[p]
      if math.abs(q.x - s.x) < 14 and math.abs(q.y - s.y) < 14 then
        q.n = q.n + 1
        s.x, s.y, s.v = rnd(W - 40) + 20, math.random(20, H - 20), (s.v + i) % 3
        snd.play("E5:40 B5:80")
        break
      end
    end
  end
  -- 일부러 어긋내기
  local at, every = tonumber(opt:match("fault=(%d+)")), tonumber(opt:match("every=(%d+)"))
  if net.me() == 2 and (tick == at or (every and tick % every == 0)) then P[1].x = P[1].x + 1 end
  net.check(P[1].x, P[1].y, P[2].x, P[2].y, P[1].n, P[2].n)
  if opt == "" then
    hold = (btn("select", 1) or btn("select", 2)) and hold + 1 or 0
    if hold > fps() then net.stop("best=" .. math.max(P[1].n, P[2].n)) end
  end
end

function net_save()
  local t = { tick }
  for p = 1, 2 do
    for _, k in ipairs{ "x", "y", "vx", "vy", "n" } do t[#t + 1] = string.format("%.17g", P[p][k]) end
  end
  return table.concat(t, " ")
end

function net_load(s)
  local t = {}
  for v in s:gmatch("%S+") do t[#t + 1] = tonumber(v) end
  reset() -- 별은 새 씨앗으로 다시 뿌린다
  tick = t[1]
  for p = 1, 2 do
    for i, k in ipairs{ "x", "y", "vx", "vy", "n" } do P[p][k] = t[1 + (p - 1) * 5 + i] end
  end
end

if net and (net.data() or ""):find("nosave") then net_save = nil end

function draw()
  cls(0)
  if not (net and net.on()) then
    text(140, 90, "둘이 별 줍기", 1)
    text(130, 130, net and "A  2인용" or "이 기기는 2인용을 모른다", 1)
    text(130, 160, "최고 " .. save.get("best", 0), 1)
    return
  end
  local me = net.me()
  local cx = math.floor(math.max(0, math.min(W - 400, P[me].x - 200)))
  local cy = math.floor(math.max(0, math.min(H - 300, P[me].y - 150)))
  for x = 0, W, 40 do line(x - cx, -cy, x - cx, H - cy, gray(5)) end
  for y = 0, H, 40 do line(-cx, y - cy, W - cx, y - cy, gray(5)) end
  for _, s in pairs(stars) do circ(math.floor(s.x) - cx, math.floor(s.y) - cy, 5, 1, true) end
  for p = 1, 2 do
    local x, y = math.floor(P[p].x) - cx, math.floor(P[p].y) - cy
    circ(x, y, 9, p == 1 and 0 or 1, true)
    circ(x, y, 9, 1)
    if p == me then text(x - 8, y - 28, "나", 1) end
    if math.abs(P[p].vx) + math.abs(P[p].vy) > 2 then pset(x + rnd(20) - 10, y + rnd(8) + 6, 1) end -- 먼지: 그리기 난수
  end
  rect(0, 0, 400, 20, 1, true)
  text(8, 2, "1번 " .. P[1].n .. "   2번 " .. P[2].n .. "   " .. (net.peer() or ""), 0)
end
