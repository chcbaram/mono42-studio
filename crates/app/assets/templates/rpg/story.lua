-- story.lua — 이야기 데이터: 주인공 · 기술 · 아이템 · 적 · 방 · 사람 / 물건 · 대사 스크립트.
-- 나만의 RPG 는 대부분 이 파일만 고치면 된다 (그림은 art.lua, 엔진은 rpg.lua).
--
-- 방(rooms): 맵은 글자 줄 (글자 하나 = 20px 칸 하나, 화면에 20×14 칸). 글자 모양은 art.lua tiles.
--   '@' = 처음 서는 자리.  things 의 글자 = 사람 · 물건 자리 (같은 글자가 여럿이면 여럿).
--   east · west · north · south = 그 가장자리로 걸어 나가면 갈 방 (같은 줄 · 칸으로 들어간다).
--   doors = { [글자] = "방" } : 그 칸을 밟으면 그 방의 같은 글자 칸으로.  floor = 사람 · 물건 · 문 밑에 깔 바닥 글자.
--   enter = function(g) ... end : 방에 들어올 때마다 (한 번만이면 g.once 로).
-- 사람 · 물건(things): spr = 그림 (또는 function(g) → 그림 이름), name = 대화창 이름,
--   talk = 대사 (글 · 글 목록) 또는 function(g) 스크립트,  foe = 적 id (A 로 싸움, 이기면 사라짐),
--   hide = 깃발 이름 또는 function(g) → 참이면 안 보임 · 안 막음,  need = 깃발이 있어야 보임.
-- 스크립트 g.* 함수: design.md "RPG 킷 사용법".

return {
  title = "{{TITLE}}",

  font = "default",  -- 글꼴: "default" 16×16 한글 (원본 게임기) · "galmuri11" · "galmuri9" — 대화창 · 메뉴도 같이
  move = "grid",  -- 걷기: "grid" = 칸 이동 (톡 = 한 번, 누르고 있으면 이어 걷기) · "free" = px 이동 (떼면 그 자리)
  walk = 4,       -- 한 칸 거리를 가는 프레임 (클수록 느리다)
  step = 1,       -- (grid) 한 번에 가는 칸: 1 = 한 칸, 0.5 = 반 칸
  hold = 6,       -- (grid) 이만큼 (프레임) 누르고 있어야 이어 걷는다
  hero = { name = "바람", spr = "hero", hp = 20 },
  start = { room = "village", at = "@" },   -- 방 하나를 바로 시험하려면 { room = "cave", x = 3, y = 7 } 처럼 칸 번호로

  -- 기술: 싸울 때 고른다. 피해 = min ~ max + 장비 공격력. known = 처음부터 앎
  skills = {
    printf = { name = "printf", min = 2, max = 4, msg = "printf 로 로그를 찍었다!", known = true },
    brk    = { name = "중단점", min = 4, max = 7, msg = "브레이크포인트를 걸었다!" },
  },

  -- 아이템: heal = HP 회복 (0 = 전부), atk = 가지고 있으면 공격력 + (가장 센 것 하나)
  items = {
    coffee = { name = "커피", heal = 10 },
    drink  = { name = "에너지드링크", heal = 0 },
    scope  = { name = "오실로스코프", atk = 2 },
  },

  -- 적: hp · atk (한 번에 atk-1 ~ atk+1), weak = 약점 기술 (2 배), hard = 약점 말고는 1/3,
  --     boss = 도망 못 감, info = 나타날 때 한 줄
  enemies = {
    larva  = { name = "버그 애벌레", spr = "larva", hp = 7, atk = 2, msg = "코드를 갉아먹었다!",
               info = "어디에나 있는 작은 버그" },
    keybug = { name = "키 씹힘 벌레", spr = "keybug", hp = 18, atk = 3, msg = "입력을 씹어 먹었다!",
               weak = "brk", hard = true, boss = true, info = "눌렀는데 안 먹혀요" },
  },

  -- 새 게임을 시작할 때 한 번
  intro = function(g)
    g.say(nil, { "개발자 바람은 오늘도 보드 앞에 앉았다.\n그런데 버튼이 자꾸 씹힌다...", "버그를 잡으러 떠나자!" })
    g.say(nil, "방향키: 이동    A: 말 걸기 · 조사\nB: 메뉴 (가방 · 기술 · 상태)")
  end,

  rooms = {
    village = {
      name = "바람 마을",
      map = {
        "TTTTTTTTTTTTTTTTTTTT",
        "T,....,.......TT...T",
        "T..TT.....*.......,T",
        "T..T....p..........T",
        "T.........,...~~~..T",
        "T.i...........~~~..T",
        "T.@=================",
        "T..=================",
        "T,.....,......,....T",
        "T....c.....R.......T",
        "T..........,...TT..T",
        "T..,..*.......TT...T",
        "T....RR............T",
        "TTTTTTTTTTTTTTTTTTTT",
      },
      east = "forest",
      things = {
        p = {
          spr = "senior", name = "선배",
          talk = function(g)
            if g.once("met_senior") then
              g.say("선배", { "바람, 왔구나!", "동쪽 숲에 버그가 잔뜩 생겼어.\n숲 끝 동굴에 대장 버그가 산대." })
              g.say("선배", "가는 길에 숲의 현자를 만나 봐.\n기술을 하나 가르쳐 줄 거야.")
              g.give("coffee", 2)
              g.say("선배", "커피는 B 메뉴의 가방에서,\n아니면 싸울 때 쓰면 HP 가 찬다.")
            elseif g.flag("boss") then
              g.say("선배", "대장 버그를 잡았다고? 대단해!")
            else
              g.say("선배", "숲의 현자는 숲 왼쪽에 있어.")
            end
          end,
        },
        i = { spr = "sign", talk = "[바람 마을]\n동쪽: 버그 숲" },
        c = {
          spr = function(g) return g.flag("chest1") and "chest_open" or "chest" end,
          talk = function(g)
            if g.once("chest1") then
              g.say(nil, "상자를 열었다!")
              g.give("scope")
            else
              g.say(nil, "빈 상자다.")
            end
          end,
        },
      },
    },

    forest = {
      name = "버그 숲",
      map = {
        "TTTTTTTTTTTTTTTTTTTT",
        "T..TT.....T....TT..T",
        "T.T...,.......,..T.T",
        "T....TT...b......,.T",
        "TT..s.....TT...T...T",
        "T.....,...T.....RR.T",
        "==========....b..RRT",
        "===========.....gOTT",
        "T...T....,......RR.T",
        "T.T.....TT........TT",
        "T....,......b...,..T",
        "T..TT.......TT.....T",
        "T.....,..T.......T.T",
        "TTTTTTTTTTTTTTTTTTTT",
      },
      west = "village",
      doors = { O = "cave" },
      enter = function(g)
        if g.once("forest_seen") then g.say("바람", "벌레 소리가 들린다...") end
      end,
      things = {
        s = {
          spr = "sage", name = "숲의 현자",
          talk = function(g)
            if g.knows("brk") then
              g.say("숲의 현자", "동굴의 대장은 중단점에 약하다네.")
              return
            end
            g.say("숲의 현자", { "허허, 버그를 잡으러 왔는가.", "그럼 하나 묻겠네." })
            if g.quiz("숲의 현자", "버그를 만나면\n가장 먼저 할 일은?", { "재현하기", "코드 다 지우기", "퇴근하기" }, 1,
                      "그렇지! 재현해야 고칠 수 있다네.", "허허, 다시 생각해 보게.") then
              g.say("숲의 현자", "멈춰 세우고 들여다보는 기술을\n가르쳐 주지.")
              g.learn("brk")
              g.give("coffee")
              g.say("숲의 현자", "동굴 앞 철문도 열어 두었네.\n대장 버그는 중단점에 약하지.")
            end
          end,
        },
        b = { spr = "larva", foe = "larva" },
        g = {
          spr = "gate",
          hide = function(g) return g.knows("brk") end,
          talk = "철문이 굳게 닫혀 있다.\n(숲의 현자를 만나 보자)",
        },
      },
    },

    cave = {
      name = "키 씹힘 동굴",
      floor = ":",
      map = {
        "WWWWWWWWWWWWWWWWWWWW",
        "W::::::::::::::::::W",
        "W::WW::::::::::WW::W",
        "W::W::::::::::::W::W",
        "W:::::::::::::::::cW",
        "W::::::::::::::::::W",
        "W:::::::::::K::::::W",
        "O::::::::::::::::::W",
        "W::::::::::::::::::W",
        "W::W::::::::::::W::W",
        "W::WW::::::::::WW::W",
        "W::::::::::::::::::W",
        "W::::::::::::::::::W",
        "WWWWWWWWWWWWWWWWWWWW",
      },
      doors = { O = "forest" },
      enter = function(g)
        if g.once("cave_seen") then g.say("바람", "어둡다... 안쪽에 뭔가 있다.") end
      end,
      things = {
        c = {
          spr = function(g) return g.flag("chest2") and "chest_open" or "chest" end,
          talk = function(g)
            if g.once("chest2") then
              g.say(nil, "상자를 열었다!")
              g.give("drink")
            else
              g.say(nil, "빈 상자다.")
            end
          end,
        },
        K = {
          spr = "keybug", name = "키 씹힘 벌레", hide = "boss",
          talk = function(g)
            g.say("키 씹힘 벌레", "키키키... 네 입력은 전부 내가 먹었다!")
            if g.battle("keybug") then
              g.set("boss")
              g.finish({ "키 씹힘 벌레를 잡았다!\n이제 버튼이 잘 눌린다.", "플레이해 줘서 고마워요!" })
            end
          end,
        },
      },
    },
  },
}
