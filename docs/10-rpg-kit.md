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

- **필드**: 한 칸(20px)씩 걷는다. 화면은 위 상태 줄 + 20×14 칸. 방이 더 크면 화면이 따라간다.
- **말 걸기**: A 로 바라보는 칸의 사람 · 물건의 `talk` 를 `ui.run` 안에서 돌린다. 그래서 `g.say` · `g.ask` · `g.battle` 이 끝날 때까지 기다렸다가 다음 줄로 간다 (그동안 걷기는 멈춤).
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
| `ITEMS` heal · duck, `EQUIPS` | `items = { id = { name, heal } 또는 { name, atk } }` | 장비도 아이템 (가진 것 중 센 것). duck 은 아직 없음 |
| `FLAGS` (최대 32) | `g.flag` · `g.set` · `g.once` (아무 이름, 개수 제한 없음) | 미리 적을 필요 없음 |
| `ROOMS` 12×8 글자 맵, 동서 출구 | `rooms = { id = { map, east/west/north/south, doors } }` 20×14 (더 크면 스크롤) | 네 방향 + 문 |
| `ENTITIES` (방, x, y, 그림, 종류, 이름) | 맵 글자 + `things = { 글자 = { spr, name, talk, foe, hide, need } }` | 자리는 맵에 글자로 |
| `SCRIPTS` (조건 need/nope, 블록, 문답, 행동 set/skill/item/battle/chain/end) | `talk = function(g) … end` (if · `g.*`) | 조건 · 행동 표 대신 Lua 코드. 갈래 · 되풀이가 자유롭다 |
| `QUIZZES` | `g.quiz(who, q, 고르기, 정답, 맞을때, 틀릴때)` | 스크립트 안에 바로 |
| `INTRO` · `GATE_OPEN` | `intro = function(g)`, 문은 `hide` 깃발 | |

스크립트를 표가 아닌 **Lua 함수**로 바꾼 것이 가장 큰 차이다. 조건 · 행동 종류를 미리 정해 둘 필요가 없고, Claude Code 가 읽고 쓰기에도 이쪽이 자연스럽다.

## 한도

- Lua 메모리: 엔진 약 59 KB + 예시 이야기 · 그림 약 30 KB, 불러온 뒤 살아 있는 것 약 106 KB (한도 256 KB). 방 하나 + 대사가 대략 5 ~ 8 KB. 엔진은 쓰레기를 조금 더 자주 치우게 해 둔다 (`collectgarbage("incremental", 120)`), 예시를 끝까지 해도 최고 약 170 KB.
- 그림은 10×10 을 2 배 (20px 칸). 적은 전투에서 6 배 (`enemies.<id>.scale` 로 바꿈).
- 대사 한 쪽은 3줄 (넘치면 콘솔에 경고).

## 시험

- `crates/app/src/sim.rs` `rpg_kit_new_game_and_continue`: 제목 → 새 게임 (소개 대화창) → 걷기 → 자동 저장 → 저장을 넣고 다시 불러 이어하기 (소개 없이 필드).
- 창 없이 돌려 화면 확인 (`run --press`): 선배 대화 · 커피 받기, 현자 문답, 애벌레 전투 (이겨서 사라짐), 대장 전투 (약점 2 배) → 엔딩, 대장에게 짐 → 저장 자리 · HP 가득. 방 하나를 바로 시험하려면 `start = { room = "cave", x = 11, y = 6 }`.

## 아직 없는 것 (다음 후보)

- 「바람의 펌웨어 수련기」 전체 (7 장 · 방 13개)를 이 킷으로 옮기기 — 로드맵 2단계 "RPG 킷" 의 끝
- 대화창 초상화 (런타임 `ui.dialog` 는 `portrait` 를 받는다, 킷에서 이름 → 그림 연결만 하면 됨), 고무오리(다음 공격 2 배) 같은 특수 아이템, 경험치 · 레벨
- 움직이는 NPC · 밟으면 도는 칸 (함정 · 이벤트 칸), 음성 (`gen_voice.py`)
