# 10. RPG 킷

## RPG 킷이 무엇인가

**RPG 킷 = 이미 만들어 둔 RPG 엔진 + 바꿔 끼우는 이야기 데이터.** 새 프로젝트를 `rpg` 틀로 만들면 생긴다.

탑뷰 RPG 를 만들려면 걷기 · 충돌 · 방 넘어가기 · 대화창 · 메뉴 · 전투 · 저장을 매번 새로 짜야 한다. 그 반복되는 부분을 엔진 파일 하나(`rpg.lua`)로 만들어 두었다.
사람이나 Claude Code 는 **무엇이 어디에 있고 누가 무슨 말을 하는지**만 적으면 된다 (`story.lua`, 그림은 `art.lua`).

| | 하는 사람 | 파일 |
|---|---|---|
| 엔진: 이동 · 방 · 대화 · 문답 · 아이템 · 기술 · 전투 · 저장 · 화면 | 킷 (이미 있음) | `rpg.lua` |
| 이야기: 방 맵 · 출구 · 사람 · 대사 · 적 · 아이템 · 기술 · 진행 깃발 | 만드는 사람 / Claude | `story.lua` |
| 그림: 주인공 · 사람 · 적 · 지형 | 만드는 사람 / Claude | `art.lua` |

바탕은 nu40dk-kit `11_game` 의 RPG 「바람의 펌웨어 수련기」다. 그 게임은 C 엔진(`rpg.c`)에 데이터(`story.py` → C 헤더)를 넣어 만들었는데, 엔진이 그 게임 하나에 묶여 있었다.
RPG 킷은 그 구조를 **Lua 엔진 + Lua 데이터**로 옮겨 누구나 다른 이야기를 넣을 수 있게 한 것이다. 엔진은 런타임의 `map.*`(맵 · 충돌), `ui.*`(대화창 · 메뉴 · 차례대로 스크립트), `save.*`(저장) 위에 서 있다.

| 필드 | 문답 | 전투 |
|---|---|---|
| ![필드](images/rpg-field.png) | ![문답](images/rpg-quiz.png) | ![전투](images/rpg-battle.png) |

## 예시 모험 (틀에 들어 있는 것)

방 3개짜리 짧은 이야기로 킷의 기능을 모두 한 번씩 쓴다.

1. **바람 마을** — 선배와 대화 (첫 대화에 커피 2개, `g.once`), 표지판 (글 대사), 상자 (열면 그림이 바뀜 · 장비 오실로스코프)
2. **버그 숲** — 처음 들어오면 혼잣말 (`enter`), 숲의 현자 문답 → 기술 '중단점' (`g.quiz` · `g.learn`), 그러면 철문이 사라짐 (`hide`), 버그 애벌레 셋 (`foe`, 이기면 사라짐), 동굴 입구 (`doors`)
3. **키 씹힘 동굴** — 대장 키 씹힘 벌레 (약점 '중단점' 2 배, 다른 기술은 1/3, 도망 못 감) → 엔딩 (`g.finish`)

## 파일과 흐름

```
main.lua ── require("rpg").start(require("story"), require("art"))
              │
              ├─ art.sprites 를 sprite() 로 등록, story 를 검사 (없는 방 · 적 · 그림 · 맵 줄 길이 → 바로 오류)
              └─ init · update · draw 를 정의
                   제목 ─A─▶ (저장 있으면 이어하기 / 처음부터) ─▶ 필드 ◀──▶ 전투
                                                                 │
                                                                 └─ g.finish ─▶ 엔딩 ─A─▶ 제목
```

- **필드**: 걷기 방식은 `story.move` 로 고른다. 화면은 위 상태 줄 + 20×14 칸. 방이 더 크면 화면이 따라간다.
  - `"grid"` (기본, 칸 이동): 톡 누르면 `step` 칸 (1 = 한 칸, 0.5 = 반 칸) 을 `walk` 속도로 (한 칸 거리 4 프레임) 미끄러져 간다. `hold` (6 프레임) 넘게 누르고 있으면 멈칫하지 않고 이어 걷고, 떼면 가던 걸음 끝에서 멈춘다 — 늘 칸 (반 칸) 줄에 선다. 몸은 그림 칸 전체. 반 칸 어긋나 한 칸 틈에 막히면 옆으로 반 칸 맞춰서 들어간다.
  - `"free"` (px 이동, 액션 게임처럼): 누르는 동안 px 단위로 걷고 떼면 그 자리에서 바로 멈춘다. 처음엔 느리게 (`slow`, 한 칸 거리 16 프레임) 출발해 `ramp` (10 프레임) 에 걸쳐 `walk` 까지 빨라진다. 걸어서 옆 방으로 넘어가면 빠르기는 그대로. 몸은 그림보다 사방 `tile // 5` 작은 상자이고, 막히면 가장 가까운 칸 줄 쪽으로 1 px 씩 비껴 준다 (나무 사이 한 칸 길에 딱 맞추지 않아도 들어간다).
  - 위치는 `G.px` · `G.py` (그림 왼쪽 위), `G.x` · `G.y` 는 몸 가운데가 있는 칸 (문 · 쉼터 · 저장용).
  - 지형은 `m:hit`, 사람 · 물건은 칸 상자와 겹치는지로 막는다 (두 방식 같음).
  - 몸 가운데가 문 칸에 들어가면 그 방으로, 몸이 맵 끝에 닿으면 (출구가 있으면) 옆 방으로 — 옆 방에서도 옆 방향 px 자리는 그대로.
  - 적 (`touch`)을 밀면 한 번 전투. 계속 밀고 있으면 다시 걸지 않고, 떼었다 다시 밀면 다시.
- **말 걸기**: A 로 바라보는 쪽 (몸 가운데에서 0.75 칸 앞) 칸의 사람 · 물건의 `talk` 를 `ui.run` 안에서 돌린다. 그래서 `g.say` · `g.ask` · `g.battle` 이 끝날 때까지 기다렸다가 다음 줄로 간다 (그동안 걷기는 멈춤).
- **전투**: 스크립트 안의 `g.battle(id)` 가 화면을 전투로 바꾸고, 메뉴 (싸우기 · 가방 · 도망) → 기술 고르기 → 결과 대사 → 적 차례를 되풀이한다. 지면 마지막 저장으로 돌아가고 그 스크립트는 그친다.
- **자동 저장**: 방을 옮길 때와 스크립트(대화 · 전투)가 끝날 때 `save.set("game", …)`. 런타임이 1초에 한 번까지 `save.m42` 에 쓴다.

## 데이터 형식

자세한 칸 설명과 `g.*` 함수 표는 틀의 [`design.md`](../crates/app/assets/templates/rpg/design.md) "RPG 킷 사용법" 에 있다 (프로젝트에 같이 복사되어 Claude Code 도 읽는다). 요약:

```lua
-- story.lua
return {
  hero  = { name = "바람", spr = "hero", hp = 20 },
  start = { room = "village", at = "@" },
  skills  = { brk = { name = "중단점", min = 4, max = 7, msg = "브레이크포인트를 걸었다!" } },
  items   = { coffee = { name = "커피", heal = 10 } },
  enemies = { larva = { name = "버그 애벌레", spr = "larva", hp = 7, atk = 2 } },
  intro = function(g) g.say(nil, "버그를 잡으러 떠나자!") end,
  rooms = {
    forest = {
      name = "버그 숲", map = { "TTTT…", … }, west = "village", doors = { O = "cave" },
      things = {
        s = { spr = "sage", name = "숲의 현자", talk = function(g)
                if g.quiz("숲의 현자", "버그를 만나면\n가장 먼저 할 일은?", { "재현하기", "퇴근하기" }, 1,
                          "그렇지!", "다시 생각해 보게.") then g.learn("brk") end
              end },
        b = { spr = "larva", foe = "larva" },
      },
    },
  },
}
```

### 기존 `story.py` 와 견주기

| story.py | RPG 킷 | 바뀐 점 |
|---|---|---|
| `SKILLS` (이름, 최소, 최대, 메시지) | `skills = { id = { name, min, max, msg, known } }` | 번호 대신 id |
| `ENEMIES` (… 약점, 설명, 단단함) | `enemies = { id = { name, spr, hp, atk, msg, weak, info, hard, boss } }` | `boss` (도망 못 감) 추가 |
| `ITEMS` heal · duck, `EQUIPS` | `items = { id = { name, heal } · { name, boost = 2 } · { name, atk } }` | 장비도 아이템 (가진 것 중 센 것) |
| `FLAGS` (최대 32) | `g.flag` · `g.set` · `g.once` (아무 이름, 개수 제한 없음) | 미리 적을 필요 없음 |
| `ROOMS` 12×8 글자 맵, 동서 출구 | `rooms = { id = { map, east/west/north/south, doors } }` 20×14 (더 크면 스크롤) | 네 방향 + 문 |
| `ENTITIES` (방, x, y, 그림, 종류, 이름) | 맵 글자 + `things = { 글자 = { spr, name, talk, foe, hide, need } }` | 자리는 맵에 글자로 |
| `SCRIPTS` (조건 need/nope, 블록, 문답, 행동 set/skill/item/battle/chain/end) | `talk = function(g) … end` (if · `g.*`) | 조건 · 행동 표 대신 Lua 코드. 갈래 · 되풀이가 자유롭다 |
| `QUIZZES` | `g.quiz(who, q, 고르기, 정답, 맞을때, 틀릴때)` | 스크립트 안에 바로 |
| `INTRO` · `GATE_OPEN` | `intro = function(g)`, 문은 `hide` 깃발 + 보스의 `win` 에서 대사 | |
| 체크포인트 방 · 레벨 업 · 초상화 | 방의 `rest`, 주인공 `grow`, `faces` | |

스크립트를 표가 아닌 **Lua 함수**로 바꾼 것이 가장 큰 차이다. 조건 · 행동 종류를 미리 정해 둘 필요가 없고, Claude Code 가 읽고 쓰기에도 이쪽이 자연스럽다.

## 「바람의 펌웨어 수련기」 전체를 옮김 — `games/baram/`

| 마을 (초상화 대화) | 광장 (철문 · 버그) | 하드폴트 전투 |
|---|---|---|
| ![마을](images/baram-village.png) | ![광장](images/baram-square.png) | ![전투](images/baram-battle.png) |

킷이 실제 게임 하나를 끝까지 담을 수 있는지 보려고, 원본 게임 전체 (7 장 · 방 13 개 · 스승 7 · 버그 14 · 문답 8 · 대사 전부 · 그림 59 장)를 옮겼다.
Studio 에서 `games/baram` 폴더를 열면 바로 플레이된다. 설계서는 [`games/baram/design.md`](../games/baram/design.md) (원본과 다른 점 표 포함).

- **변환기** `tools/port-baram.py`: 원본 `story.py` · `gen_assets.py` 를 읽어 `story.lua` · `art.lua` 를 만든다. 한 번 옮길 때 쓴 것 — 이제 Lua 파일이 원본.
  - 스크립트 표 (조건 need · nope, 블록, 문답, 행동, chain · end) → `talk = function(g)` 의 `if … elseif …` (chain 이면 `while` 로 다시 찾기). 문답은 `repeat until g.quiz(…)` (맞힐 때까지).
  - 엔티티 (방, x, y) → 맵에 숫자 글자 + `things`, 그 칸의 원래 타일은 `floor`. 표지판 · 문 · 상자 · 제단 타일도 `things`.
  - 경계 문자 · 풀 무늬(칸 자리 계산)는 맵 글자로 굳혔다. 그림 글자 `# . x -` → `# o + :`, 공백 → 투명.
- **옮기며 킷에 넣은 것** (예시 모험도 그대로 돈다):
  칸 크기 · 배율 (`tile` · `scale`), 글꼴 (`font`: 기본 `"default"` = 원본 게임기 16×16 한글, 대화창 · 메뉴도 `ui.font` 로 같이) · 걷기 방식 (`move`: `"grid"` 칸 · `"free"` px) · 속도 (`walk`: 한 칸 거리 프레임, 기본 4) · 칸 이동 걸음 (`step`: 1 · 0.5) · 이어 걷기 (`hold`: 6 프레임) · px 이동 가속 (`slow` 16 · `ramp` 10), 걸음 그림 · 옆모습 (`hero_side` · `…2`), 초상화 (`faces`), 레벨 업 (`grow`), 다음 공격 2 배 아이템 (`boost`),
  도망 70 % (`run_chance`, 보스는 못 함), 쉼터 (`rest`: 쓰러지면 진행은 두고 그곳으로), 사람 · 물건 밑 바닥 (`floor`), 걸어 들어가면 싸우기 (`touch`),
  전투 문구 바꾸기 (`words`, 받침 맞춤), 시험용 `start` (`flags` · `skills` · `items` · `lv` · `dir`).
- **런타임**: `sprite(name, [[ 줄들 ]])` — 그림을 글 하나로도 받고 크기 (w, h) 를 돌려준다. 줄마다 Lua 글 하나씩이던 것이 그림 하나에 글 하나가 되어 메모리가 줄었다.
- 확인 (창 없이 `run`): 시작 → 소개 대화 (초상화), 광장 잔상 유령 전투 → 철문 열림 · 레벨 업, 13 방 끝까지 걷기, 커널 사당 수련 3 단계 (문답 → 수련용 버그 → 문답 · 근본원인) → 하드폴트 → 엔딩, 하드폴트에게 짐 → 쉼터 · HP 가득. 시험 `baram_game_runs` (엔진이 틀과 같은지 · 불러와 필드까지 · 힙 240 KB 아래).

## 한도

- Lua 메모리 (한도 256 KB): 엔진 약 73 KB. 예시 모험은 불러온 뒤 약 110 KB · 최고 약 170 KB, `games/baram` 은 약 156 KB · 최고 약 207 KB.
  - 엔진은 맨 앞에서 쓰레기를 자주 치우게 하고 (`collectgarbage("incremental", 110)` — 기본은 살아 있는 것의 2 배까지 쌓아 둔다), 그림을 등록한 뒤 글자 그림을 버린다.
  - 이것 없이 처음 옮겼을 때는 `art.lua` 를 읽는 순간 최고치가 한도 (256 KB) 에 닿았다 (줄마다 글 하나 + 표 + 쓰레기).
  - 더 큰 게임: 장마다 파일을 나눠 그 장에 들어갈 때 읽기, 또는 한도를 올리기 (기기 Lua 힙은 PSRAM 8 MB 에 둔다, 04 문서).
- 그림은 칸 크기 / 배율 (기본 10×10 을 2 배 = 20px 칸, baram 은 16×16 을 2 배 = 32px 칸). 적은 전투에서 `enemies.<id>.scale` (기본 폭 64px 쯤).
- 대사 한 쪽은 3줄 (넘치면 콘솔에 경고).

## 시험

- `crates/app/src/sim.rs` `rpg_kit_new_game_and_continue`: 제목 → 새 게임 (소개 대화창) → 걷기 → 자동 저장 → 저장을 넣고 다시 불러 이어하기 (소개 없이 필드).
- `baram_game_runs`: `games/baram/rpg.lua` 가 틀의 `rpg.lua` 와 같은지 (엔진을 고치면 `cp crates/app/assets/templates/rpg/rpg.lua games/baram/`), 불러와 필드까지, 힙.
- 창 없이 돌려 화면 확인 (`run --press`): 예시는 선배 대화 · 커피, 현자 문답, 애벌레 전투 (부딪혀 시작 · 이겨서 사라짐), 대장 → 엔딩, 대장에게 짐 → 저장 자리.

## 소리 · 표지

- **효과음**: 원본 `rpg.c` 의 beep 과 같은 높이 · 길이를 `snd.play` 음표 글로 (`rpg.lua` 맨 위 `SOUNDS`) — 적이 나타남 `A4:80`, 기술 · 도망 `E5:40`, 가방 `A5:40`, 이김 `C6:120`, 맞음 `A3:60`, 문답 맞음 `C6:80` · 틀림 `A3:80`. `story.sounds = { win = "C5 E5 G5 C6:200", hurt = false }` 로 바꾸거나 끈다, `sound = false` 면 모두 끔.
- **대사 음성**: `g.say` · `g.ask` 의 쪽마다 `<voice>/<CRC32>.wav` 를 찾아 튼다 (`story.voice`, 기본 `"v"`, `false` 면 끔). CRC32 = 쪽 글 (줄을 `\n` 으로 이은 UTF-8, zlib 과 같음) — 원본 `gen_voice.py` · `rpg.c voicePage` 와 같은 규칙이라 원본 음성을 그대로 쓴다. 파일이 없으면 조용히. 쪽을 넘기거나 창을 닫으면 멈춘다. 쪽 넘김은 런타임 대화창 `opt.page`.
- **표지** `story.cover = { subtitle = "…", border = "T", vs = "hardfault" }`: 원본 제목 화면 배치 — 위 · 아래에 `border` 타일 줄, 두 줄 테두리 상자 안 제목 · 부제, 주인공 (약 80px) VS 적 (약 96px) 과 이름. 없으면 큰 제목 + 주인공 하나.
- `games/baram`: 표지 = 바람 VS 하드폴트. 음성은 `tools/port-baram.py … --voice` 로 원본 `out/rpg/v` 에서 지금 대사에 쓰이는 것만 `games/baram/v/` 로 (100 개, 약 11 MB). 저장소에는 넣지 않는다 (`.gitignore`) — 대사를 고치면 CRC 가 바뀌어 파일이 쓸모없어지고, 원본에서 언제든 다시 만들 수 있어서. 없으면 효과음만 난다.

## 아직 없는 것 (다음 후보)

- 움직이는 NPC · 밟으면 도는 칸 (함정 · 이벤트 칸), 경험치 (지금 레벨은 이길 때마다 1)
- 실제 기기에서 메모리 · 속도 재기 (PSRAM 위 Lua 힙)
