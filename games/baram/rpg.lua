-- rpg.lua — RPG 킷 엔진. 보통은 고치지 않는다.
--   이야기 · 방 · 사람 · 적 · 아이템 · 기술 → story.lua      그림 · 바닥 타일 → art.lua
--
-- 하는 일: 칸 단위 이동 · 방 넘어가기 (가장자리 · 문) · 사람 / 물건에 A 로 말 걸기 (스크립트) ·
--          문답 · 아이템 · 기술 · 차례 전투 · 레벨 · 진행 깃발 · 쉼터 · 자동 저장 / 이어하기 · 엔딩.
-- 스크립트(talk · enter · intro · win)는 ui.run 안에서 돌아서 g.say · g.ask · g.battle 이 끝날 때까지 기다린다.
-- 스크립트가 쓰는 g.* 함수 목록은 design.md "RPG 킷 사용법" 에 있다.

local M = {}

-- 쓰레기를 조금 더 자주 치운다 (기본은 살아 있는 메모리의 2 배까지 쌓아 둔다 — 256 KB 한도에 빠듯).
-- main.lua 가 이 파일을 맨 먼저 require 하므로 story · art 를 읽는 동안에도 적용된다
collectgarbage("incremental", 110)

local T, SCALE = 20, 2          -- 칸 크기 px · 그림 배율 (story.tile · story.scale 로 바꾼다)
local TOP = 20                  -- 위 상태 줄 높이 (맵은 그 아래 400×280)
local VIEW_W, VIEW_H = 400, 300 - TOP
local STEP = 6                  -- 한 칸 가는 데 걸리는 프레임 (story.walk 로 바꾼다. 30 fps 라 6 = 0.2초)
local FONT = "galmuri11"
local LH = 16                   -- galmuri11 줄 높이 (메뉴 자리 계산)
local TX = { font = FONT }      -- 글자 옵션 (프레임마다 새 표를 만들지 않게 한 번만)
local TX0 = { font = FONT, c = 0 }
local TX2 = { font = FONT, scale = 2 }
local DIRS = { left = { -1, 0 }, right = { 1, 0 }, up = { 0, -1 }, down = { 0, 1 } }
local ORDER = { "left", "right", "up", "down" }
local ABORT = {}                -- 전투에 져서 스크립트를 그만둘 때 던지는 표시

-- 전투 · 알림 문구. story.lua 의 words 로 바꾼다.
-- {e} 적 · {h} 주인공 · {i} 아이템 · {q} 따옴표 친 기술 이름 · {n} 수 · {lv} · {max} · {msg}
-- 이름 뒤에 이 · 을 · 은 · 과 를 붙이면 받침에 맞춰 바꾼다 ({e이} → "버그가", {q을} → "'중단점'을")
local WORDS = {
  appear   = "{e이} 나타났다!",
  hit      = "{e}에게 {n} 피해!",
  weak     = "약점이다! 효과가 크다!",
  hard     = "잘 듣지 않는다...",
  boosted  = "모아 둔 힘으로 {n} 배!",
  attack   = "{e}의 공격! {msg}",
  hurt     = "{h은} {n} 피해를 입었다.",
  win      = "{e을} 물리쳤다!",
  level    = "레벨 업! Lv{lv}, 최대 HP {max}",
  lose     = { "눈앞이 캄캄해졌다...", "마지막으로 쉰 곳에서 다시 시작한다." },
  run_ok   = "무사히 도망쳤다.",
  run_fail = "도망치지 못했다!",
  no_run   = "이 싸움에서는 도망칠 수 없다!",
  heal     = "{i을} 썼다. HP +{n}",
  boost    = "{i을} 썼다. 다음 공격이 {n} 배!",
  got      = "({i을} 얻었다!)",
  learned  = "(기술 {q을} 배웠다!)",
}

local S, A                      -- story, art
local W                         -- 문구 (WORDS + story.words)
local G                         -- 저장되는 진행 상태 (아래 new_game)
local cur                       -- 지금 방 { id, def, map, things }
local mode = "title"            -- title · field · battle · end
local mv                        -- 걷는 중 { dx, dy, t }
local bt                        -- 전투 중 { e, hp, flash, shake }
local size = {}                 -- 그림 이름 → { w, h } (그림 칸 수)
local g = {}                    -- 스크립트에 넘기는 도구 모음

-- ── 작은 도우미 ──

local function fail(fmt, ...) error(string.format(fmt, ...), 0) end

-- 받침에 맞는 조사: pp("커피", "을", "를") → "를". 끝의 따옴표 · 괄호는 건너뛰고 본다
local CLOSE = { [39] = true, [34] = true, [41] = true, [93] = true, [0x300D] = true, [0x300F] = true }
local function pp(word, a, b)
  local last
  for _, c in utf8.codes(word) do
    if not CLOSE[c] then last = c end
  end
  if last and last >= 0xAC00 and last <= 0xD7A3 and (last - 0xAC00) % 28 ~= 0 then return a end
  if last and last >= 0x30 and last <= 0x39 then   -- 숫자: 0 1 3 6 7 8 은 받침이 있다
    local d = last - 0x30
    if d == 0 or d == 1 or d == 3 or d == 6 or d == 7 or d == 8 then return a end
  end
  return b
end
local PAIR = { ["이"] = { "이", "가" }, ["을"] = { "을", "를" }, ["은"] = { "은", "는" }, ["과"] = { "과", "와" } }

-- 문구 채우기: fill("{e이} 나타났다!", { e = "버그" }) → "버그가 나타났다!"
local function fill(tpl, v)
  if type(tpl) == "table" then
    local out = {}
    for i, s in ipairs(tpl) do out[i] = fill(s, v) end
    return out
  end
  return (tpl:gsub("{(%a+)([^}]*)}", function(k, p)
    local w = v[k]
    if w == nil then return "{" .. k .. p .. "}" end
    w = tostring(w)
    local pr = PAIR[p]
    if pr then return w .. pp(w, pr[1], pr[2]) end
    return w .. p
  end))
end

local function test(cond)
  if type(cond) == "function" then return cond(g) end
  return G.flags[cond]
end

local function sorted(tbl, key)
  local out = {}
  for id, v in pairs(tbl or {}) do out[#out + 1] = { id = id, v = v } end
  table.sort(out, function(a, b)
    local ka, kb = key(a), key(b)
    if ka ~= kb then return ka < kb end
    return a.id < b.id
  end)
  return out
end

local function gear()          -- 가진 장비 중 가장 센 것
  local best, name = 0, nil
  for id, n in pairs(G.items) do
    local it = S.items[id]
    if n > 0 and it and (it.atk or 0) > best then best, name = it.atk, it.name end
  end
  return best, name
end

-- 대화창: 이름에 초상화(story.faces)가 있으면 같이
local function face(who, extra)
  local p = who and S.faces and S.faces[who]
  if not p and not extra then return nil end
  local o = extra or {}
  o.portrait = p
  return o
end

-- ── 방 ──

local function look_of(legend, ch)
  local f = ch and legend[ch] or {}
  return { spr = f.spr, fill = f.fill, flip = f.flip, flipy = f.flipy, scale = f.scale }
end

local function build_room(id)
  local def = S.rooms[id] or fail("story.lua: no room '%s' (rooms.%s)", tostring(id), tostring(id))
  local legend = {}
  for k, v in pairs(A.tiles or {}) do legend[k] = v end
  for k, v in pairs(def.tiles or {}) do legend[k] = v end
  -- 사람 · 물건 · 문 · 시작 자리 글자는 바닥 모양으로 (막히지 않음). 사람 · 물건마다 floor 로 바꿀 수 있다
  local base = {}
  for k, v in pairs(legend) do base[k] = v end
  for ch, td in pairs(def.things or {}) do
    if td.floor then legend[ch] = look_of(base, td.floor)
    elseif not legend[ch] then legend[ch] = look_of(base, def.floor) end
  end
  for _, ch in ipairs({ "@" }) do
    if not legend[ch] then legend[ch] = look_of(base, def.floor) end
  end
  for ch in pairs(def.doors or {}) do
    if not legend[ch] then legend[ch] = look_of(base, def.floor) end
  end
  local lg = {}
  for k, v in pairs(legend) do
    local c = {}
    for kk, vv in pairs(v) do c[kk] = vv end
    if c.spr and not c.scale then c.scale = SCALE end
    lg[k] = c
  end
  local ok, m = pcall(map.new, def.map, lg, { tile = T, solid_edges = false })
  if not ok then fail("story.lua: rooms.%s.map: %s", id, tostring(m)) end

  local things = {}
  for ch, td in pairs(def.things or {}) do
    local cells = m:all(ch)
    if #cells == 0 then fail("story.lua: rooms.%s.things['%s']: no '%s' on the map", id, ch, ch) end
    for i, c in ipairs(cells) do
      things[#things + 1] = {
        def = td, ch = ch, cx = c.x, cy = c.y,
        id = td.id or (id .. "." .. ch .. (#cells > 1 and i or "")),
      }
    end
  end
  table.sort(things, function(a, b) return a.cy * 1000 + a.cx < b.cy * 1000 + b.cx end)
  return { id = id, def = def, map = m, things = things }
end

local function shown(th)
  local d = th.def
  if d.foe and G.flags["beat:" .. th.id] then return false end
  if d.hide and test(d.hide) then return false end
  if d.need and not test(d.need) then return false end
  return true
end

local function thing_at(cx, cy)
  for _, th in ipairs(cur.things) do
    if th.cx == cx and th.cy == cy and shown(th) then return th end
  end
end

local function enter_room(id, x, y)
  cur = build_room(id)
  G.room, G.x, G.y = id, x, y
  mv = nil
  local r = cur.def.rest            -- 쉼터: 쓰러지면 여기서 다시 (true = 들어온 자리, { x =, y = } = 그 칸)
  if r then
    G.rest = { room = id, x = type(r) == "table" and r.x or x, y = type(r) == "table" and r.y or y }
  end
end

local function spot(id, ch)    -- 방 id 의 글자 ch 자리
  local r = build_room(id)
  local x, y = r.map:find(ch)
  if not x then fail("story.lua: rooms.%s.map has no '%s'", id, ch) end
  return x, y
end

-- ── 저장 ──

local function save_game()
  if mode == "field" then save.set("game", G) end
end

local function fix(s)          -- 예전 판 저장에 없던 칸 채우기
  s.flags, s.items, s.skills = s.flags or {}, s.items or {}, s.skills or {}
  s.max, s.lv, s.step = s.max or S.hero.hp, s.lv or 1, s.step or 0
  return s
end

local function restore()
  local s = save.get("game")
  if not s or not S.rooms[s.room] then return false end
  G = fix(s)
  enter_room(G.room, G.x, G.y)
  mode = "field"
  return true
end

-- 스크립트를 ui.run 으로 돌리고, 끝나면 자동 저장
local function run(fn, ...)
  local args = table.pack(...)
  ui.run(function()
    local ok, e = pcall(fn, g, table.unpack(args, 1, args.n))
    if not ok then
      if e ~= ABORT then error(e, 0) end
      return
    end
    save_game()
  end)
end

-- ── 스크립트 도구 g.* (ui.run 안에서) ──

function g.say(who, pages) ui.dialog(who, pages, face(who)) end
function g.wait(n) ui.wait(n) end

function g.ask(who, text, choices)
  if type(text) == "table" then
    for i = 1, #text - 1 do g.say(who, text[i]) end
    text = text[#text]
  end
  return ui.ask(who, text, choices, face(who, { cancel = false }))
end

function g.quiz(who, q, choices, answer, right, wrong)
  local ok = g.ask(who, q, choices) == answer
  local reply = ok and right or wrong
  if reply then g.say(who, reply) end
  return ok
end

function g.flag(k) return G.flags[k] end
function g.set(k, v) if v == nil then v = true end G.flags[k] = v end
function g.clear(k) G.flags[k] = nil end
function g.once(k)
  if G.flags[k] then return false end
  G.flags[k] = true
  return true
end

local function item(id)
  return S.items[id] or fail("story.lua: no item '%s' (items.%s)", tostring(id), tostring(id))
end

function g.count(id) item(id) return G.items[id] or 0 end
function g.give(id, n, quiet)
  n = n or 1
  local it = item(id)
  G.items[id] = (G.items[id] or 0) + n
  if not quiet then
    local s = fill(W.got, { i = n > 1 and (it.name .. " " .. n .. "개") or it.name })
    if it.atk then s = s .. "\n(가지고 있으면 공격력 +" .. it.atk .. ")" end
    ui.dialog(nil, s)
  end
end
function g.take(id, n)
  n = n or 1
  if g.count(id) < n then return false end
  G.items[id] = G.items[id] - n
  if G.items[id] == 0 then G.items[id] = nil end
  return true
end

function g.learn(id, quiet)
  local sk = S.skills[id] or fail("story.lua: no skill '%s' (skills.%s)", tostring(id), tostring(id))
  G.skills[id] = true
  if not quiet then ui.dialog(nil, fill(W.learned, { s = sk.name, q = "'" .. sk.name .. "'" })) end
end
function g.knows(id) return G.skills[id] == true end

function g.heal(n) G.hp = n and math.min(G.max, G.hp + n) or G.max end
function g.hp() return G.hp, G.max end
function g.level() return G.lv end

-- 다른 방(또는 같은 방)의 글자 at 자리로. 그 방의 enter 도 돈다
function g.warp(room, at)
  local x, y = spot(room, at or "@")
  enter_room(room, x, y)
  if cur.def.enter then cur.def.enter(g) end
end

function g.room() return cur.id end

function g.finish(pages)
  if pages then ui.dialog(nil, pages) end
  G.flags.cleared = true
  save_game()
  save.set("clears", save.get("clears", 0) + 1)
  mode = "end"
end

-- ── 전투 ──

local function bag_list(battle)
  local list = {}
  for _, e in ipairs(sorted(G.items, function(e) return S.items[e.id] and S.items[e.id].name or e.id end)) do
    local it = S.items[e.id]
    if it and e.v > 0 and (not battle or it.heal or it.boost) then list[#list + 1] = { id = e.id, it = it, n = e.v } end
  end
  return list
end

-- 가방 열기. 쓰면 true
local function bag(battle, mx, my)
  local list = bag_list(battle)
  if #list == 0 then
    ui.dialog(nil, battle and "쓸 수 있는 물건이 없다." or "가방이 비어 있다.")
    return false
  end
  local names = {}
  for i, e in ipairs(list) do names[i] = e.it.name .. " ×" .. e.n end
  local i = ui.menu(names, { x = mx, y = my and (my - (#names * LH + 16)) })
  if not i then return false end
  local e = list[i]
  if e.it.heal then
    if G.hp >= G.max then
      ui.dialog(nil, "지금은 쓸 필요가 없다.")
      return false
    end
    local before = G.hp
    g.heal(e.it.heal > 0 and e.it.heal or nil)
    g.take(e.id)
    ui.dialog(nil, fill(e.it.msg or W.heal, { i = e.it.name, n = G.hp - before }))
    return true
  end
  if e.it.boost and battle then
    G.boost = e.it.boost
    g.take(e.id)
    ui.dialog(nil, fill(e.it.msg or W.boost, { i = e.it.name, n = e.it.boost }))
    return true
  end
  ui.dialog(nil, e.it.info or (e.it.atk and ("가지고 있으면 공격력 +" .. e.it.atk))
    or (e.it.boost and "싸울 때 쓴다.") or e.it.name)
  return false
end

local MENU_BOTTOM = 220       -- 전투 메뉴 아래 끝 (대화창 바로 위)
local function battle_menu(items, cancel)
  return ui.menu(items, { x = 16, y = MENU_BOTTOM - (#items * LH + 16), cancel = cancel })
end

-- 쓰러졌다: 쉼터(없으면 마지막 저장)로, HP 가득. 스크립트는 거기서 그친다
local function knocked_out()
  ui.dialog(nil, fill(W.lose, { h = S.hero.name }))
  bt = nil
  mode = "field"
  if G.rest and S.rooms[G.rest.room] then
    G.boost = nil
    enter_room(G.rest.room, G.rest.x, G.rest.y)
    G.hp = G.max
    save_game()
  else
    if not restore() then fail("no save to return to") end
    G.hp = G.max
  end
  error(ABORT, 0)
end

function g.battle(id)
  local e = S.enemies[id] or fail("story.lua: no enemy '%s' (enemies.%s)", tostring(id), tostring(id))
  local back = mode
  local v = { e = e.name, h = S.hero.name }
  bt = { e = e, hp = e.hp, flash = 0, shake = 0 }
  mode = "battle"
  ui.dialog(nil, fill(W.appear, v) .. (e.info and ("\n" .. e.info) or ""))
  local result
  while result == nil do
    local c = battle_menu({ "싸우기", "가방", "도망" }, false)
    local acted = false
    if c == 1 then
      local list = sorted(G.skills, function(s) return S.skills[s.id] and S.skills[s.id].min or 0 end)
      local names = {}
      for i, s in ipairs(list) do names[i] = S.skills[s.id].name end
      local i = battle_menu(names, true)
      if i then
        local sid = list[i].id
        local sk = S.skills[sid]
        local dmg = sk.min + rnd(sk.max - sk.min + 1) + gear()
        local notes = {}
        if G.boost then
          dmg = dmg * G.boost
          notes[#notes + 1] = fill(W.boosted, { n = G.boost })
          G.boost = nil
        end
        if e.weak == sid then
          dmg = dmg * 2
          notes[#notes + 1] = W.weak
        elseif e.hard then
          dmg = math.max(1, dmg // 3)
          notes[#notes + 1] = W.hard
        end
        bt.flash = frame() + 16
        ui.wait(16)
        bt.hp = math.max(0, bt.hp - dmg)
        v.n = dmg
        local lines = { sk.msg or (sk.name .. "!") }
        if #notes > 0 then lines[#lines + 1] = table.concat(notes, " ") end
        lines[#lines + 1] = fill(W.hit, v)
        ui.dialog(nil, table.concat(lines, "\n"))
        acted = true
      end
    elseif c == 2 then
      acted = bag(true, 16, MENU_BOTTOM)
    elseif e.boss then
      ui.dialog(nil, fill(W.no_run, v))
      acted = true
    elseif rnd(100) < (S.run_chance or 70) then
      ui.dialog(nil, fill(W.run_ok, v))
      result = false
    else
      ui.dialog(nil, fill(W.run_fail, v))
      acted = true
    end

    if result == nil and acted and bt.hp <= 0 then
      local msg = fill(W.win, v)
      if S.hero.grow then
        G.lv = G.lv + 1
        G.max = G.max + S.hero.grow
        G.hp = G.max
        msg = msg .. "\n" .. fill(W.level, { lv = G.lv, max = G.max })
      end
      ui.dialog(nil, msg)
      result = true
    elseif result == nil and acted then
      local dmg = math.max(1, e.atk - 1 + rnd(3))
      bt.shake = frame() + 12
      G.hp = math.max(0, G.hp - dmg)
      v.n, v.msg = dmg, e.msg or ""
      ui.dialog(nil, fill(W.attack, v) .. "\n" .. fill(W.hurt, v))
      if G.hp <= 0 then knocked_out() end
    end
  end
  bt = nil
  mode = back
  return result
end

-- ── 사람 · 물건에 말 걸기, 필드 메뉴 ──

local function interact(g, th)
  local d = th.def
  if d.talk then
    if type(d.talk) == "function" then d.talk(g, th) else g.say(d.name, d.talk) end
  elseif d.foe then
    if g.battle(d.foe) then
      G.flags["beat:" .. th.id] = true
      if d.win then d.win(g, th) end
    end
  end
end

local function field_menu(g)
  local i = ui.menu({ "가방", "기술", "상태" })
  if i == 1 then
    bag(false)
  elseif i == 2 then
    local lines = {}
    for _, s in ipairs(sorted(G.skills, function(s) return S.skills[s.id].min end)) do
      local sk = S.skills[s.id]
      lines[#lines + 1] = string.format("%s  (%d~%d)", sk.name, sk.min, sk.max)
    end
    local pages = {}
    for k = 1, #lines, 3 do pages[#pages + 1] = table.concat(lines, "\n", k, math.min(k + 2, #lines)) end
    ui.dialog("기술", #pages > 0 and pages or "아직 아는 기술이 없다.")
  elseif i == 3 then
    local atk, name = gear()
    local lv = S.hero.grow and ("Lv" .. G.lv .. "  ") or ""
    ui.dialog(S.hero.name, string.format("%sHP %d / %d\n공격력 +%d%s", lv, G.hp, G.max, atk,
      name and (" (" .. name .. ")") or ""))
  end
end

-- ── 시작 · 이어하기 ──

local function new_game(g)
  G = fix({ room = S.start.room, hp = S.hero.hp, dir = S.start.dir or "down" })
  for id, sk in pairs(S.skills) do
    if sk.known then G.skills[id] = true end
  end
  -- 시험용: 장 하나를 바로 해 보려면 start 에 깃발 · 기술 · 아이템 · 레벨을 미리 준다
  for id, n in pairs(S.start.items or {}) do G.items[id] = n end
  for _, k in ipairs(S.start.flags or {}) do G.flags[k] = true end
  for _, id in ipairs(S.start.skills or {}) do G.skills[id] = true end
  if S.start.lv and S.hero.grow then
    G.lv = S.start.lv
    G.max = S.hero.hp + (G.lv - 1) * S.hero.grow
    G.hp = G.max
  end
  local x, y = S.start.x, S.start.y      -- 칸 번호로 (방 하나를 바로 시험할 때)
  if not x then x, y = spot(S.start.room, S.start.at or "@") end
  enter_room(S.start.room, x, y)
  mode = "field"
  if S.intro then S.intro(g) end
  if cur.def.enter then cur.def.enter(g) end
end

local function title(g)
  if save.get("game") then
    local i = ui.menu({ "이어하기", "처음부터" }, { cancel = false, y = 196 })
    if i == 1 and restore() then return end
  end
  new_game(g)
end

-- ── 걷기 ──

local function arrived()
  local def = cur.def
  local ch = cur.map:get(G.x, G.y)
  local door = def.doors and def.doors[ch]
  if door then
    local to, at = door, ch
    if type(door) == "table" then to, at = door.room or door[1], door.at or door[2] or ch end
    local x, y = spot(to, at)
    enter_room(to, x, y)
    if cur.def.enter then run(cur.def.enter) else save_game() end
    return true
  end
end

local EDGE = { left = "west", right = "east", up = "north", down = "south" }

local function leave(dir, dx, dy)
  local to = cur.def[EDGE[dir]]
  if not to then return end
  local r = build_room(to)
  local x, y = G.x, G.y
  if dx > 0 then x = 0 elseif dx < 0 then x = r.map.w - 1 end
  if dy > 0 then y = 0 elseif dy < 0 then y = r.map.h - 1 end
  x = math.max(0, math.min(r.map.w - 1, x))
  y = math.max(0, math.min(r.map.h - 1, y))
  enter_room(to, x, y)
  if cur.def.enter then run(cur.def.enter) else save_game() end
end

local function field_update()
  local walking = false          -- 이번 프레임에 한 칸을 막 다 걸었다 (누르고 이어 걷는 중)
  if mv then
    mv.t = mv.t + 1
    if mv.t < STEP then return end
    G.x, G.y = G.x + mv.dx, G.y + mv.dy
    mv = nil
    if arrived() then return end
    walking = true
    -- 같은 프레임에 다음 칸으로 (누르고 있으면 멈칫하지 않고 이어 걷는다)
  end
  if btnp("b") or btnp("start") then return run(field_menu) end
  if btnp("a") then
    local d = DIRS[G.dir]
    local th = thing_at(G.x + d[1], G.y + d[2])
    if th then return run(interact, th) end
  end
  for _, dir in ipairs(ORDER) do
    if btn(dir) then
      G.dir = dir
      local dx, dy = DIRS[dir][1], DIRS[dir][2]
      local nx, ny = G.x + dx, G.y + dy
      if nx < 0 or ny < 0 or nx >= cur.map.w or ny >= cur.map.h then
        leave(dir, dx, dy)
      else
        local th = thing_at(nx, ny)
        if th then
          -- 적에게 걸어 들어가면 싸운다 (touch = false 면 A 로만)
          if (btnp(dir) or walking) and (th.def.touch or (th.def.foe and th.def.touch ~= false)) then return run(interact, th) end
        elseif not cur.map:solid(nx, ny) then
          mv = { dx = dx, dy = dy, t = 0 }
          G.step = G.step + 1
        end
      end
      return
    end
  end
end

-- ── 그리기 ──

local function look(th)
  local s = th.def.spr
  if type(s) == "function" then s = s(g, th) end
  return s
end

local function camera()
  local mw, mh = cur.map.w * T, cur.map.h * T
  local hx, hy = G.x * T, G.y * T
  if mv then hx, hy = hx + mv.dx * mv.t * T // STEP, hy + mv.dy * mv.t * T // STEP end
  local cx = mw <= VIEW_W and -(VIEW_W - mw) // 2 or math.max(0, math.min(mw - VIEW_W, hx - VIEW_W // 2 + T // 2))
  local cy = mh <= VIEW_H and -(VIEW_H - mh) // 2 or math.max(0, math.min(mh - VIEW_H, hy - VIEW_H // 2 + T // 2))
  return -cx, TOP - cy, hx, hy
end

-- 주인공 그림: <spr>_up · <spr>_down · <spr>_side (없으면 <spr>, 왼쪽은 뒤집기). 끝에 2 가 붙은 것은 걸음 그림
local function hero_sprite(dir, step)
  local base = S.hero.spr
  local name, flip
  if dir == "up" and size[base .. "_up"] then name = base .. "_up"
  elseif dir == "down" and size[base .. "_down"] then name = base .. "_down"
  else
    name = size[base .. "_side"] and (base .. "_side") or base
    flip = dir == "left"
  end
  if step % 2 == 1 and size[name .. "2"] then name = name .. "2" end
  return name, flip
end

local function bar(x, y, w, v, max)
  rect(x, y, w, 8, 1)
  rect(x + 2, y + 2, math.floor((w - 4) * v / max + 0.5), 4, 1, true)
end

local function status_text()
  local lv = S.hero.grow and (" Lv" .. G.lv) or ""
  return string.format("%s%s  HP %d/%d", S.hero.name, lv, G.hp, G.max)
end

local function draw_field()
  cls(0)
  local ox, oy, hx, hy = camera()
  cur.map:draw(ox, oy)
  for _, th in ipairs(cur.things) do
    if shown(th) then
      local s = look(th)
      if s then spr(s, ox + th.cx * T, oy + th.cy * T, { scale = SCALE, flip = th.def.flip }) end
    end
  end
  local s, flip = hero_sprite(G.dir, G.step)
  local frames = size[s .. "2"] or s:sub(-1) == "2"       -- 걸음 그림이 있으면 통통 튀지 않는다
  local bob = (mv and mv.t % 2 == 1 and not frames) and -1 or 0
  spr(s, ox + hx, oy + hy + bob, { scale = SCALE, flip = flip })

  rect(0, 0, 400, TOP, 1, true)
  text(6, 2, cur.def.name or cur.id, TX0)
  local st = status_text()
  text(394 - text_width(st, TX), 2, st, TX0)
end

local function draw_battle()
  cls(0)
  local e = bt.e
  local sx = (bt.shake > frame()) and ((frame() % 2) * 6 - 3) or 0
  -- 적
  rect(12 + sx, 10, 190, 40, 1)
  text(20 + sx, 14, e.name, TX)
  bar(20 + sx, 34, 174, bt.hp, e.hp)
  local sz = size[e.spr] or { 10, 10 }
  local sc = e.scale or math.max(1, 64 // sz[1])
  local ew, eh = sz[1] * sc, sz[2] * sc
  if not (bt.flash > frame() and frame() % 4 < 2) then
    spr(e.spr, 200 - ew // 2 + sx, 150 - eh, { scale = sc })
  end
  line(40, 152, 360, 152, gray(8))
  -- 주인공
  local hx, hy = 230 + sx, 166
  rect(hx, hy, 160, 48, 0, true)
  rect(hx, hy, 160, 48, 1)
  local name = S.hero.name .. (S.hero.grow and (" Lv" .. G.lv) or "")
  text(hx + 8, hy + 4, name, TX)
  local hp = string.format("HP %d/%d", G.hp, G.max)
  text(hx + 152 - text_width(hp, TX), hy + 4, hp, TX)
  bar(hx + 8, hy + 28, 144, G.hp, G.max)
end

local function draw_title()
  cls(0)
  local t = S.title or "RPG"
  local w = text_width(t, TX2)
  text(200 - w // 2, 60, t, TX2)
  local s = hero_sprite("down", 0)
  local sz = size[s] or { 10, 10 }
  local sc = math.max(1, 40 // sz[1])
  spr(s, 200 - sz[1] * sc // 2, 110, { scale = sc })
  if not ui.busy() and (frame() // 15) % 2 == 0 then
    local h = "A 버튼을 누르세요"
    text(200 - text_width(h, TX) // 2, 230, h, TX)
  end
end

local function draw_end()
  cls(0)
  local s = "- 끝 -"
  local w = text_width(s, TX2)
  text(200 - w // 2, 100, s, TX2)
  local n = save.get("clears", 1) .. "번째 완료"
  text(200 - text_width(n, TX) // 2, 150, n, TX)
  local h = "A: 처음 화면으로"
  text(200 - text_width(h, TX) // 2, 230, h, TX)
end

-- ── 확인: 이야기 데이터의 흔한 실수를 시작할 때 알린다 ──

local function check()
  for _, k in ipairs({ "hero", "start", "rooms" }) do
    if not S[k] then fail("story.lua: '%s' is missing", k) end
  end
  S.skills, S.items, S.enemies = S.skills or {}, S.items or {}, S.enemies or {}
  local h = S.hero.spr
  if not (size[h] or size[h .. "_side"] or size[h .. "_down"]) then
    fail("story.lua: hero.spr '%s' is not in art.lua sprites (or %s_side · %s_down)", tostring(h), tostring(h), tostring(h))
  end
  for who, p in pairs(S.faces or {}) do
    if not size[p] then fail("story.lua: faces['%s'] '%s' is not in art.lua sprites", who, tostring(p)) end
  end
  for id, e in pairs(S.enemies) do
    if not size[e.spr] then fail("story.lua: enemies.%s.spr '%s' is not in art.lua sprites", id, tostring(e.spr)) end
    if e.weak and not S.skills[e.weak] then fail("story.lua: enemies.%s.weak '%s' is not in skills", id, e.weak) end
  end
  for id, r in pairs(S.rooms) do
    for _, side in ipairs({ "east", "west", "north", "south" }) do
      if r[side] and not S.rooms[r[side]] then fail("story.lua: rooms.%s.%s: no room '%s'", id, side, r[side]) end
    end
    for ch, d in pairs(r.doors or {}) do
      local to = type(d) == "table" and (d.room or d[1]) or d
      if not S.rooms[to] then fail("story.lua: rooms.%s.doors['%s']: no room '%s'", id, ch, tostring(to)) end
    end
    for ch, th in pairs(r.things or {}) do
      if th.foe and not S.enemies[th.foe] then fail("story.lua: rooms.%s.things['%s'].foe: no enemy '%s'", id, ch, th.foe) end
      if type(th.spr) == "string" and not size[th.spr] then
        fail("story.lua: rooms.%s.things['%s'].spr '%s' is not in art.lua sprites", id, ch, th.spr)
      end
    end
  end
  if not S.rooms[S.start.room] then fail("story.lua: start.room '%s' is not in rooms", tostring(S.start.room)) end
  for id in pairs(S.rooms) do build_room(id) end   -- 맵 글자 줄 · 범례 실수를 시작할 때 바로
end

-- ── 시작: main.lua 가 부른다 ──

function M.start(story, art)
  S, A = story, art
  T, SCALE = S.tile or T, S.scale or SCALE
  STEP = math.max(1, S.walk or STEP)
  W = {}
  for k, v in pairs(WORDS) do W[k] = v end
  for k, v in pairs(S.words or {}) do W[k] = v end
  for name, rows in pairs(A.sprites or {}) do
    local w, h = sprite(name, rows)
    size[name] = { w, h }
  end
  A.sprites = nil   -- 런타임에 등록했으니 글자 그림은 버린다 (Lua 메모리 아끼기)
  check()

  function init()
    mode = "title"
    G, cur, mv, bt = nil, nil, nil, nil
  end

  function update()
    if mode == "title" then
      if btnp("a") or btnp("start") then run(title) end
    elseif mode == "field" then
      field_update()
    elseif mode == "end" then
      if btnp("a") or btnp("start") then init() end
    end
  end

  function draw()
    if mode == "battle" and bt then draw_battle()
    elseif mode == "field" and cur then draw_field()
    elseif mode == "end" then draw_end()
    else draw_title() end
  end
end

M.g = g   -- main.lua 에서 도구를 쓰고 싶을 때
return M
