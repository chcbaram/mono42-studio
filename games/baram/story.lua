-- story.lua — 「바람의 펌웨어 수련기」 이야기 (nu40dk-kit 11_game tools/rpg/story.py 에서 옮김, tools/port-baram.py).
-- 7 장, 방 13 개를 동서로 잇는다. 장마다 A 방: 스승 (문답 → 기술), B 방: 보스 버그가 동쪽 철문 앞을 막는다.
-- 마지막 커널 사당에서 펌웨어 고수의 수련 3 단계 → 하드폴트 → 엔딩.
-- 형식은 design.md "RPG 킷 사용법". 사람 · 물건 자리는 맵의 숫자 글자 (방마다 1 부터).

return {
  title = "바람의 펌웨어 수련기",
  cover = { subtitle = "디버깅으로 버그를 무찌르는 RPG", border = "T", vs = "hardfault" },   -- 제목 화면 (원본 배치)
  tile = 32, scale = 2,          -- 16×16 그림을 2 배, 12×8 칸 방
  font = "default",              -- 원본 게임기 16×16 한글 글꼴 (대화창 · 메뉴도)
  move = "grid",                 -- 칸 이동 (톡 = 한 번, 누르고 있으면 이어 걷기)
  walk = 4,                      -- 한 칸 거리에 4 프레임
  step = 1,                      -- 한 번에 한 칸 (0.5 = 반 칸)
  hold = 6,                      -- 6 프레임 넘게 누르고 있으면 이어 걷기
  hero = { name = "바람", spr = "hero", hp = 20, grow = 3 },   -- 이길 때마다 레벨 업, 최대 HP +3
  faces = { ["바람"] = "p_baram" },
  start = { room = "village", x = 6, y = 5 },

  -- 원본 게임의 전투 문구
  words = {
    hit = "{n} 데미지", weak = "효과가 굉장했다!", boosted = "오리 덕분에",
    attack = "{msg}", hurt = "{h은} {n} 데미지를 입었다.", win = "{e을} 고쳤다!",
    lose = { "바람의 시스템이 리셋되었다...\n마지막 쉼터에서 다시 시작한다." },
    run_ok = "버그를 TODO 로 미뤄 두고 도망쳤다...", no_run = "이 시험에서는 도망칠 수 없다!",
  },

  skills = {
    printf = { name = "printf", min = 2, max = 4, msg = "printf 로 로그를 찍었다!", known = true },
    brk = { name = "중단점", min = 4, max = 7, msg = "브레이크포인트를 걸었다!" },
    reg = { name = "레지스터", min = 4, max = 7, msg = "레지스터를 덤프했다!" },
    analyzer = { name = "분석기", min = 5, max = 8, msg = "로직 분석기로 파형을 봤다!" },
    mutex = { name = "뮤텍스", min = 5, max = 8, msg = "뮤텍스로 순서를 정했다!" },
    sleep = { name = "슬립모드", min = 5, max = 8, msg = "슬립 모드로 재웠다!" },
    rootcause = { name = "근본원인", min = 8, max = 12, msg = "근본 원인을 분석했다!" },
  },

  items = {
    coffee = { name = "커피", heal = 10, msg = "{i을} 마셨다!\nHP {n} 회복" },
    drink = { name = "에너지드링크", heal = 0, msg = "{i을} 마셨다!\nHP {n} 회복" },
    duck = { name = "고무오리", boost = 2, msg = "고무오리에게 버그를 설명했다.\n약점이 보인다! 다음 공격 2 배" },
    multimeter = { name = "멀티미터", atk = 1 },   -- 장비
    oscope = { name = "오실로스코프", atk = 2 },   -- 장비
    jtag = { name = "JTAG", atk = 3 },   -- 장비
  },

  -- hard = 약점 말고는 1/3, boss = 도망 못 감 (원본의 "단단함")
  enemies = {
    larva = { name = "버그 애벌레", spr = "b_larva", scale = 3, hp = 7, atk = 2, msg = "코드를 갉아먹었다!", info = "어디에나 있는 작은 버그" },
    ghost = { name = "잔상 유령", spr = "b_ghost", scale = 3, hp = 12, atk = 3, msg = "잔상이 화면에 번졌다!", info = "지난 화면이 남아 있어요", weak = "printf" },
    warnmoth = { name = "경고 나방", spr = "b_moth", scale = 3, hp = 9, atk = 2, msg = "경고를 잔뜩 뿌렸다!", info = "무시한 컴파일 경고예요" },
    keybug = { name = "키 씹힘 벌레", spr = "b_key", scale = 3, hp = 16, atk = 3, msg = "입력을 씹어 먹었다!", info = "눌렀는데 안 먹혀요", weak = "brk" },
    magic = { name = "매직넘버 애벌레", spr = "b_larva", scale = 3, hp = 11, atk = 3, msg = "알 수 없는 숫자를 던졌다!", info = "0x1F 가 왜 0x1F 인지 몰라요" },
    stack = { name = "스택 오버플로", spr = "b_stack", scale = 3, hp = 20, atk = 4, msg = "스택을 덮어썼다!", info = "상자가 넘쳐 옆 짐을 덮었어요", weak = "reg" },
    offbyone = { name = "오프바이원 나방", spr = "b_moth", scale = 3, hp = 13, atk = 3, msg = "배열을 한 칸 넘어 썼다!", info = "딱 한 칸씩 넘어가요" },
    race = { name = "레이스 컨디션 쌍둥이", spr = "b_twins", scale = 3, hp = 24, atk = 4, msg = "값을 동시에 바꿔 버렸다!", info = "둘이 동시에 같은 걸 고쳐요", weak = "analyzer" },
    leak = { name = "메모리 누수 애벌레", spr = "b_larva", scale = 3, hp = 15, atk = 4, msg = "메모리를 삼켜 버렸다!", info = "빌려 간 메모리를 안 돌려줘요" },
    deadlock = { name = "데드락 골렘", spr = "b_golem", scale = 3, hp = 28, atk = 5, msg = "모든 것을 멈춰 세웠다!", info = "서로 비켜 주길 기다려요", weak = "mutex" },
    watchdog = { name = "워치독 나방", spr = "b_moth", scale = 3, hp = 16, atk = 4, msg = "시스템을 리셋하려 했다!", info = "안 쓰다듬으면 리셋해요" },
    sandworm = { name = "누설전류 모래벌레", spr = "b_worm", scale = 3, hp = 30, atk = 5, msg = "배터리를 빨아먹었다!", info = "꺼 놨는데 배터리가 닳아요", weak = "sleep" },
    dummy = { name = "수련용 버그", spr = "b_larva", scale = 3, hp = 10, atk = 2, msg = "가볍게 덤볐다!", info = "고수가 불러낸 수련 상대", weak = "brk", hard = true, boss = true },
    hardfault = { name = "하드폴트", spr = "b_fault", scale = 3, hp = 40, atk = 6, msg = "CPU 를 멈춰 세웠다!", info = "프로그램이 길을 잃었어요", weak = "rootcause", hard = true, boss = true },
  },

  intro = function(g)
    g.say(nil, "개발자 바람은 오늘도\n보드 앞에 앉았다.\n이유 모를 리셋과 화면의 잔상...")
    g.say("바람", "펌웨어 고수가 되고 싶다!\n수련을 떠나자.")
    g.say(nil, "방향키: 이동\nA: 조사/대화  B: 메뉴\n먼저 선배에게 말을 걸어 보자.")
  end,

  rooms = {
    village = {
      name = "부트로더 마을",
      rest = { x = 6, y = 5 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "HHHHHHHHHHHH",
        "H;RRRR..,;.H",
        "H.BB3B;.2.;H",
        "H..;:..;...;",
        "H...::::::::",
        "H;,..;..1;..",
        "H.;...;,..;H",
        "HHHHHHHHHHHH",
      },
      east = "square",
      things = {
        ["1"] = { spr = "senior", talk = function(g)
          if not g.flag("SENIOR") then
            g.say("선배 개발자", { "바람, 고수가 되고 싶다고?\n그럼 수련을 떠나야지.", "가는 길마다 버그가 길을 막아.\n지역마다 스승을 찾아가\n기술을 배우도록 해.", "그 전에 하나만 물어보자." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("선배 개발자", "printf 를 했는데 외계어가\n나온다. 무엇부터 볼까?", { "보레이트", "컴파일러 버전", "기도하기" }, 1, "그렇지! 양쪽 속도가 다르면\n글자가 깨지지.", "음... 보레이트부터 맞춰 봐.")
            g.set("SENIOR")
            g.give("coffee", 2, true)
            g.say("선배 개발자", "printf 는 이미 쓸 줄 알지?\n커피 두 잔 챙겨 가.")
            g.say(nil, "(커피 2잔을 얻었다)")
            g.say("바람", "고마워요, 선배!\n꼭 고수가 돼서 돌아올게요.")
          elseif g.flag("SENIOR") and not g.flag("GATE1") then
            g.say("선배 개발자", "동쪽 광장에 잔상 유령이\n나타났대. printf 로 상태를\n찍어 보면 약점이 보일 거야.")
          elseif g.flag("GATE1") then
            g.say("선배 개발자", { "잘하고 있구나!", "예전에 키보드 버그를 잡는데,\n범인이 물려 둔 전류계였지.", "계측 도구도 대상을\n바꿀 수 있다는 걸 잊지 마." })
          end
        end },
        ["2"] = { spr = "sign", floor = ".", talk = function(g)
          g.say(nil, "[부트로더 마을]\n동: 마을 광장, 호숫가 길")
        end },
        ["3"] = { spr = "door", floor = ".", talk = function(g)
          g.say(nil, "바람의 집이다.\n책상 위에 굽다 만 보드가 있다.")
        end },
      },
    },
    square = {
      name = "마을 광장",
      map = {
        "FFFFFFFFFFFF",
        "F..,;..o;..F",
        "F;TT.2..,;.F",
        "..;...;...G.",
        ":::::::::3G:",
        ";..1;...;.G.",
        "F;.o.;..,;.F",
        "FFFFFFFFFFFF",
      },
      west = "village",
      east = "lakeside",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE1" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "villager", talk = function(g)
          if not g.flag("GATE1") then
            g.say("마을 사람", "광장에 유령이 나와서\n화면이 이상해!\n지난 화면이 계속 남아 있어...")
          elseif g.flag("GATE1") then
            g.say("마을 사람", "유령이 사라지니\n화면이 깨끗해졌어!\n고마워, 바람!")
          end
        end },
        ["2"] = { spr = "larva", foe = "larva", floor = ";" },
        ["3"] = { spr = "bug_ghost", foe = "ghost", floor = ":", win = function(g)
          g.set("GATE1")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
      },
    },
    lakeside = {
      name = "호숫가 길",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "rrrrrrrrrrrr",
        "r..;~~~~..3r",
        "r..~~~~~~..r",
        ".;..~~~~.;..",
        "::::====::::",
        "...;~~~~.1.;",
        "r.2.;~~.;.,r",
        "rrrrrrrrrrrr",
      },
      west = "square",
      east = "lake",
      things = {
        ["1"] = { spr = "moth", foe = "warnmoth" },
        ["2"] = { spr = "sign", floor = ".", talk = function(g)
          g.say(nil, "[호숫가 길]\n동쪽: 인터럽트 호수")
        end },
        ["3"] = { spr = function(g) return g.flag("CHEST2") and "chest_open" or "chest" end, floor = ".", talk = function(g)
          if not g.flag("CHEST2") then
            g.say(nil, "상자를 열었다!\n멀티미터와 고무오리를 얻었다.")
            g.say("바람", "고무 오리에게 설명하다 보면\n버그가 보인다고 했지!")
            g.set("CHEST2")
            g.give("duck", 1, true)
            g.give("multimeter", 1, true)
          elseif g.flag("CHEST2") then
            g.say(nil, "빈 상자다.")
          end
        end },
      },
    },
    lake = {
      name = "인터럽트 호수",
      map = {
        "rrrrrrrrrrrr",
        "r.;~~~~~~.;r",
        "r.~~~~~~~~.r",
        ";...;...;.G.",
        ":::::::::2G:",
        "..;,.1;...G.",
        "r..~~~~~..,r",
        "rrrrrrrrrrrr",
      },
      west = "lakeside",
      east = "forest_gate",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE2" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "master_irq", talk = function(g)
          if not g.flag("LEARN1") then
            g.say("인터럽트 장인", { "허허, 물고기는 기다림으로,\n버그는 관찰로 잡는 법이지.", "한 가지 묻겠네." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("인터럽트 장인", "인터럽트 안에서\n오래 기다려도 될까?", { "그래도 된다", "짧게 끝낸다", "상관없다" }, 2, "옳거니. 인터럽트는 짧게!", "허허, 그러다 다른\n인터럽트를 놓치네.")
            g.set("LEARN1")
            g.learn("brk", true)
            g.give("coffee", 1, true)
            g.say("인터럽트 장인", "브레이크포인트를 가르쳐 주마.\n멈춰 세우고 들여다보는 기술이지.")
            g.say(nil, "(기술 '중단점'을 배웠다!)\n(커피 1잔을 얻었다)")
            g.say("바람", "멈춰 세우고 들여다보기...\n꼭 기억할게요!")
          elseif g.flag("LEARN1") and not g.flag("GATE2") then
            g.say("인터럽트 장인", "동쪽에 키 씹힘 벌레가 있네.\n중단점이 잘 들을 걸세.")
          elseif g.flag("GATE2") then
            g.say("인터럽트 장인", "잘했네. 이제 레지스터 숲으로.\n데이터시트 현자가 기다리네.")
          end
        end },
        ["2"] = { spr = "bug_key", foe = "keybug", floor = ":", win = function(g)
          g.set("GATE2")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
      },
    },
    forest_gate = {
      name = "레지스터 숲 입구",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "TTTTTTTTTTTT",
        "T;T..;.T.;TT",
        "T.;.T1;...TT",
        "...;..T;...;",
        "::::::::::::",
        ".;...T..2;..",
        "T.T...;..T;T",
        "TTTTTTTTTTTT",
      },
      west = "lake",
      east = "forest",
      things = {
        ["1"] = { spr = "sage", talk = function(g)
          if not g.flag("LEARN2") then
            g.say("데이터시트 현자", { "답은 늘 데이터시트에 있느니라.", "물어보마." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("데이터시트 현자", "LED 가 안 켜진다.\n레지스터에서 무엇을 볼까?", { "핀 클럭이 켜졌나", "화면 밝기", "배터리 색깔" }, 1, "그렇지. 클럭이 없으면\n핀도 잠들어 있느니라.", "다시 생각해 보거라.")
            g.set("LEARN2")
            g.learn("reg", true)
            g.give("coffee", 1, true)
            g.say("데이터시트 현자", "레지스터를 직접 읽는 법을\n알려 주마.")
            g.say(nil, "(기술 '레지스터'를 배웠다!)\n(커피 1잔을 얻었다)")
            g.say("바람", "이제 데이터시트를\n꼼꼼히 읽어야겠어.")
          elseif g.flag("LEARN2") and not g.flag("GATE3") then
            g.say("데이터시트 현자", "숲 깊은 곳에\n스택 오버플로가 산다.\n레지스터로 스택을 보거라.")
          elseif g.flag("GATE3") then
            g.say("데이터시트 현자", "DMA 협곡의 장인을\n찾아가거라.")
          end
        end },
        ["2"] = { spr = "larva", foe = "magic" },
      },
    },
    forest = {
      name = "레지스터 숲",
      map = {
        "TTTTTTTTTTTT",
        "T..T;.T.;2.T",
        "T;T..;.T.;.T",
        "..;.T.;...G.",
        ":::::::::1G:",
        ";..T;.T.;.G.",
        "T;...T...T.T",
        "TTTTTTTTTTTT",
      },
      west = "forest_gate",
      east = "canyon_gate",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE3" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "bug_stack", foe = "stack", floor = ":", win = function(g)
          g.set("GATE3")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
        ["2"] = { spr = function(g) return g.flag("CHEST1") and "chest_open" or "chest" end, floor = ".", talk = function(g)
          if not g.flag("CHEST1") then
            g.say(nil, "상자를 열었다!\n오실로스코프를 얻었다.\n(공격력 +2)")
            g.say("바람", "오실로스코프다!\n이제 신호가 눈에 보인다.")
            g.set("CHEST1")
            g.give("oscope", 1, true)
          elseif g.flag("CHEST1") then
            g.say(nil, "빈 상자다.")
          end
        end },
      },
    },
    canyon_gate = {
      name = "DMA 협곡 입구",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "XXXXXXXXXXXX",
        "XsssXXsssssX",
        "Xsssss1ssXXX",
        "ssssssssssss",
        "::::::::::::",
        "sss2Xsssssss",
        "XsssXXsssssX",
        "XXXXXXXXXXXX",
      },
      west = "forest",
      east = "canyon",
      things = {
        ["1"] = { spr = "dma", floor = "s", talk = function(g)
          if not g.flag("LEARN3") then
            g.say("DMA 장인", { "DMA 는 CPU 몰래\n일하는 일꾼이지.", "하나 물어보지." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("DMA 장인", "DMA 로 받은 값이 옛날 값이다.\n무엇을 의심할까?", { "캐시", "키보드", "날씨" }, 1, "맞아! CPU 는 캐시에 남은\n옛날 값을 보고 있었지.", "흠, 그건 아닐 걸.")
            g.set("LEARN3")
            g.learn("analyzer", true)
            g.give("coffee", 1, true)
            g.say("DMA 장인", "로직 분석기로 신호를\n보는 법을 알려 주지.")
            g.say(nil, "(기술 '분석기'를 배웠다!)\n(커피 1잔을 얻었다)")
            g.say("바람", "파형으로 보면\n숨은 게 다 보이겠지!")
          elseif g.flag("LEARN3") and not g.flag("GATE4") then
            g.say("DMA 장인", "협곡 끝에 쌍둥이가 살아.\n둘이 동시에 움직이는 걸\n파형으로 보면 잡혀.")
          elseif g.flag("GATE4") then
            g.say("DMA 장인", "RTOS 산맥의 수도승을\n만나 보게.")
          end
        end },
        ["2"] = { spr = "moth", foe = "offbyone", floor = "s" },
      },
    },
    canyon = {
      name = "DMA 협곡",
      map = {
        "XXXXXXXXXXXX",
        "XssXXXsssssX",
        "XsssssssXssX",
        "ssssssssssGs",
        ":::::::::1G:",
        "ssssXXssssGs",
        "XsssssssXssX",
        "XXXXXXXXXXXX",
      },
      west = "canyon_gate",
      east = "foothill",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE4" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "twins", foe = "race", floor = ":", win = function(g)
          g.set("GATE4")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
      },
    },
    foothill = {
      name = "RTOS 산기슭",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "MMMMMMMMMMMM",
        "M;.M.;...M.M",
        "M.;..1;M..;M",
        "...;...;...;",
        "::::::::::::",
        ".;.M.;...2..",
        "M.,...;M..;M",
        "MMMMMMMMMMMM",
      },
      west = "canyon",
      east = "mountains",
      things = {
        ["1"] = { spr = "monk", talk = function(g)
          if not g.flag("LEARN4") then
            g.say("스케줄러 수도승", { "모든 태스크에는\n차례가 있지요.", "문제를 내겠습니다." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("스케줄러 수도승", "두 태스크가 서로를 기다리며\n멈췄습니다. 이것은?", { "데드락", "오버클럭", "점심시간" }, 1, "그렇습니다. 데드락이지요.", "다시 생각해 보세요.")
            g.set("LEARN4")
            g.learn("mutex", true)
            g.give("coffee", 1, true)
            g.say("스케줄러 수도승", "뮤텍스로 순서를 지키는\n법을 알려 드리지요.")
            g.say(nil, "(기술 '뮤텍스'를 배웠다!)\n(커피 1잔을 얻었다)")
            g.say("바람", "차례를 지키는 게\n이렇게 중요하구나.")
          elseif g.flag("LEARN4") and not g.flag("GATE5") then
            g.say("스케줄러 수도승", "산 위의 골렘은 서로를\n기다리다 굳어 버린\n녀석입니다.")
          elseif g.flag("GATE5") then
            g.say("스케줄러 수도승", "사막의 은둔자를\n찾아가 보세요.")
          end
        end },
        ["2"] = { spr = "larva", foe = "leak", floor = ";" },
      },
    },
    mountains = {
      name = "RTOS 산맥",
      map = {
        "MMMMMMMMMMMM",
        "M.MM;.M.;M2M",
        "M;...;MM.;.M",
        "..;M..;...G.",
        ":::::::::1G:",
        ";...M...;.G.",
        "M;.MM;..M;.M",
        "MMMMMMMMMMMM",
      },
      west = "foothill",
      east = "oasis",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE5" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "golem", foe = "deadlock", floor = ":", win = function(g)
          g.set("GATE5")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
        ["2"] = { spr = function(g) return g.flag("CHEST3") and "chest_open" or "chest" end, floor = ".", talk = function(g)
          if not g.flag("CHEST3") then
            g.say(nil, "상자를 열었다!\nJTAG 디버거를 얻었다.\n(공격력 +3)")
            g.say("바람", "JTAG 이다!\n이제 칩 속까지 들여다볼 수 있어.")
            g.set("CHEST3")
            g.give("duck", 1, true)
            g.give("jtag", 1, true)
          elseif g.flag("CHEST3") then
            g.say(nil, "빈 상자다.")
          end
        end },
      },
    },
    oasis = {
      name = "저전력 오아시스",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "KKKKKKKKKKKK",
        "Kss~~~sssssK",
        "Kss~~~s1KssK",
        "ssssssssssss",
        "::::::::::::",
        "sssKs2ssssss",
        "KsssssKsssKK",
        "KKKKKKKKKKKK",
      },
      west = "mountains",
      east = "desert",
      things = {
        ["1"] = { spr = "hermit", floor = "s", talk = function(g)
          if not g.flag("LEARN5") then
            g.say("배터리 은둔자", { "켜 있는 것만 일하는 게\n아니야. 잠드는 법을 알아야\n오래 가지.", "물어보마." })
            -- 문답: 맞힐 때까지
            repeat until g.quiz("배터리 은둔자", "꺼 놨는데 배터리가 닳는다.\n무엇을 재야 할까?", { "대기 전류", "화면 크기", "코드 줄 수" }, 1, "그래. 잠든 동안 새는\n전류를 재야지.", "아니야, 다시.")
            g.set("LEARN5")
            g.learn("sleep", true)
            g.give("drink", 1, true)
            g.say("배터리 은둔자", "제대로 재우는 법을\n알려 주지.")
            g.say(nil, "(기술 '슬립모드'를 배웠다!)\n(에너지드링크 1개를 얻었다)")
            g.say("바람", "잘 재우는 것도\n실력이구나.")
          elseif g.flag("LEARN5") and not g.flag("GATE6") then
            g.say("배터리 은둔자", "사막의 모래벌레가\n전류를 빨아먹어.\n제대로 재워야 이긴다.")
          elseif g.flag("GATE6") then
            g.say("배터리 은둔자", "이제 커널 사당으로 가거라.\n펌웨어 고수가 기다린다.")
          end
        end },
        ["2"] = { spr = "moth", foe = "watchdog", floor = "s" },
      },
    },
    desert = {
      name = "저전력 사막",
      map = {
        "KKKKKKKKKKKK",
        "KsssKssssKsK",
        "KsKsssssssKK",
        "ssssssKsssGs",
        ":::::::::1G:",
        "sssKssssssGs",
        "KssssKsssssK",
        "KKKKKKKKKKKK",
      },
      west = "oasis",
      east = "shrine",
      things = {
        G = { spr = "gate", floor = ":", hide = "GATE6" },   -- 철문: 보스를 이기면 열린다
        ["1"] = { spr = "worm", foe = "sandworm", floor = ":", win = function(g)
          g.set("GATE6")
          g.say(nil, "동쪽 철문이 열렸다!")
          g.say("바람", "버그 하나 잡았다!\n다음 지역으로 가자.")
        end },
      },
    },
    shrine = {
      name = "커널 사당",
      rest = { x = 1, y = 4 },   -- 쉼터: 쓰러지면 여기서 다시
      map = {
        "WWWWWWWWWWWW",
        "W;P..2..P;.W",
        "W.;..1;...;W",
        "...;____...W",
        "::::____;..W",
        ".;..____.;.W",
        "W.P...;..P;W",
        "WWWWWWWWWWWW",
      },
      west = "desert",
      things = {
        ["1"] = { spr = "master_fw", talk = function(g)
          while true do   -- chain: 이어서 다음 조건을 다시 찾는다
            if not g.flag("T1") then
              g.say("펌웨어 고수", { "여기까지 왔구나, 바람.\n고수가 되려면\n세 가지 수련이 남았다.", "첫째, 마음가짐이다." })
              -- 문답: 맞힐 때까지
              repeat until g.quiz("펌웨어 고수", "버그를 만나면\n가장 먼저 할 일은?", { "재현하기", "코드 다 지우기", "퇴근하기" }, 1, "그렇다. 재현해야 고칠 수 있다.", "허허, 다시 생각해 보아라.")
              g.set("T1")
            elseif g.flag("T1") and not g.flag("T2") then
              g.say("펌웨어 고수", { "둘째, 실전이다.\n이 수련용 버그의\n약점을 찾아라.", "(힌트: 멈춰 세우고\n 들여다보아라)" })
              if not g.battle("dummy") then return end
              g.set("T2")
            elseif g.flag("T2") and not g.flag("T3") then
              g.say("펌웨어 고수", "셋째, 끝을 보는 눈이다.")
              -- 문답: 맞힐 때까지
              repeat until g.quiz("펌웨어 고수", "증상이 사라졌다.\n버그를 잡은 것일까?", { "원인을 찾아야 안다", "잡았다", "모른 척한다" }, 1, "그렇다. 증상이 사라졌다고\n원인을 잡은 것은 아니다.", "그러다 다시 만난다.")
              g.set("T3")
              g.learn("rootcause", true)
              g.give("drink", 2, true)
              g.say("펌웨어 고수", "좋다. 내 비기를 전하마.")
              g.say(nil, "(기술 '근본원인'을 배웠다!)\n(에너지드링크 2개를 얻었다)")
              g.say("바람", "증상 너머의 원인을 보는 눈...\n이게 고수의 눈이구나.")
            elseif g.flag("T3") and not g.flag("WIN") then
              g.say("펌웨어 고수", "마지막 시험이다.\n부팅마다 멈추는\n저 하드폴트를 잡아 보거라!")
              if not g.battle("hardfault") then return end
              g.set("WIN")
              g.say("펌웨어 고수", { "스택 프레임에서 PC 를\n찾았구나. 널 포인터 하나가\n범인이었지.", "이제 너는 펌웨어 고수다,\n바람!" })
              g.say("바람", "버그는 무섭지 않아.\n재현하고, 관찰하고,\n고치면 돼!")
              g.say(nil, "- 끝 -\n플레이 고마워요!")
              g.finish()
              return
            elseif g.flag("WIN") then
              g.say("펌웨어 고수", "버그는 늘 다시 온다.\n그때마다 침착하게\n재현하고 관찰하거라.")
              return
            else
              return
            end
          end
        end },
        ["2"] = { spr = "altar", floor = ".", talk = function(g)
          g.say(nil, "제단에 리셋 벡터가\n새겨져 있다.")
        end },
      },
    },
  },
}
