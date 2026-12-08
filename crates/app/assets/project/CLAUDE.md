# {{TITLE}} — MONO42 게임 프로젝트

> 이 파일은 MONO42 Studio 가 만든다 (AI > Update CLAUDE.md 로 다시 씀). 고치지 말고, 메모 · 결정은 `design.md` 에.

MONO42 는 휴대용 게임기다: 4.2″ 반사형 LCD **400×300, 1비트(흑백)**, 버튼 8개 (상하좌우 · A · B · START · SELECT).
게임은 **Lua 5.4** 스크립트로 쓰고, 그리기 · 글꼴 · 스프라이트는 C 런타임이 한다. Studio 시뮬레이터와 기기가 같은 런타임을 쓴다.

## 일하는 순서

1. **`design.md` 를 먼저 읽고 고친다.** 사용자가 장르 · 스토리 · 캐릭터를 말하면 설계서부터 쓰고, 사용자에게 확인받은 뒤 코드로 간다.
2. 코드를 고친다. 이 프로젝트의 틀(`cart.json` 의 `template`)에 맞춰서:
   - 캐릭터 · 대사 · 숫자만 바뀌면 **데이터 파일(`story.lua` 등)만** 고친다. 규칙 파일(`main.lua`)은 꼭 필요할 때만.
   - 파일 구조는 `design.md` 의 "틀 구조" · "파일 구조" 절을 따른다.
3. **시험한다**: MCP 도구 `sim_run` (화면 그림이 바로 온다). 오류가 없고 화면이 의도대로인지 직접 본다. 오류면 고치고 다시.
   큰 변경 뒤에는 `sim_explore` (무작위 입력으로 오래 돌려 오류 찾기, 재현 입력을 줌).
4. 저장하면 Studio 가 파일 변경을 보고 **시뮬레이터를 바로 다시 실행**한다. 사용자가 거기서 플레이해 본다.

## 시험

이 폴더의 `.mcp.json` 이 MONO42 MCP 서버(`mono42`)를 붙인다 (처음에 Claude Code 가 쓸지 묻는다).

| 도구 | 하는 일 |
|---|---|
| `sim_run` | `frames` · `press` · `shots` 로 돌려 기록 · 오류 · 통계 · **화면 그림** |
| `sim_explore` | 무작위 입력 여러 번 → 오류와 재현 `press`, 나온 기록 줄 종류 |
| `api_reference` | 아래 API 표 |
| `template_list` · `project_new` | 틀 목록 · 새 프로젝트 |

MCP 가 없으면 같은 일을 명령으로 (그림은 PNG 파일을 열어 본다):

```sh
"{{STUDIO}}" run . --frames 300 --press "0-40:right,60:a,90:a" --png shot.png
```

| 옵션 | 뜻 |
|---|---|
| `--frames N` | N 프레임 돌린다 (30 fps, 기본 120) |
| `--press SPEC` | 누를 버튼. `프레임:버튼` 또는 `시작-끝:버튼`, 쉼표로 여럿, `+` 로 동시에 (예: `0-30:right+a,45:start`). 버튼: up down left right a b start select. 터치: `@XxY` (예: `60-62:@120x80`), 기울기: `^XxY` (g, -1 ~ 1, 예: `40-90:^0.5x0`, 그 밖의 프레임은 평평). 진동이 났으면 출력에 `-- vibrate: N frames` |
| `--png FILE` | 마지막 화면을 PNG 로 (기본 2배). `--scale N` |
| `--wav FILE` | 난 소리를 WAV 로 (16 kHz 모노). 소리가 났으면 출력에 `-- sound: …` 줄 |

출력: 게임의 `log()` · `print()` 줄, 오류(파일:줄 + 스택), 통계(Lua 힙 최고 · 프레임당 명령 수). 오류가 있으면 끝 상태 1.
같은 입력이면 늘 같은 결과다 (난수도 불러올 때마다 같은 씨앗).

## 화면 · 색

- 좌표 (0,0) = 왼쪽 위, x 0~399, y 0~299. 정수로 자른다. 화면 밖은 잘린다.
- 색 `c`: **0 = 흰색, 1 = 검정, `gray(n)` = 회색** (n 0 흰색 ~ 16 검정, 점 무늬 디더). 생략하면 1 (`cls` 만 0).
- 회색은 점 무늬라 작은 글자 · 가는 선에는 쓰지 않는다. 바탕 · 그림자 · 넓은 면에.

## Lua API

생명주기: `init()` 은 불러올 때 한 번, 그 뒤 30 fps 로 `update()` → `draw()`. 전역 함수로 정의한다.

| 함수 | 설명 |
|---|---|
| `cls([c])` | 화면 전체를 c 로 |
| `pset(x, y, [c])` / `pget(x, y)` | 점 찍기 / 읽기 (0 · 1) |
| `line(x0, y0, x1, y1, [c])` | 선 |
| `rect(x, y, w, h, [c], [fill])` | 사각형. `fill` 이 참이면 채움 |
| `circ(x, y, r, [c], [fill])` | 원 |
| `gray(n)` → 색 | 회색 색 값 (0 ~ 16) |
| `text(x, y, s, [c 또는 opt])` → 폭 | 글자 (바탕 투명, `\n` 줄바꿈). `opt = { c=, font=, scale=, outline=, wrap= }`: 색 · 글꼴 · 정수 배 · 테두리 색 · 이 폭(px)에서 줄바꿈 |
| `text_width(s, [opt])` → 폭, 높이 | 그리지 않고 크기만 (가운데 맞춤 · 상자 크기) |
| `font([name])` → 이전 이름 | 글꼴 바꾸기: `"default"` (16px, 굵음) · `"galmuri11"` (16px 줄, 보통) · `"galmuri9"` (12px 줄, 작음). 셋 다 한글 · 영문 · ★♥▶ 같은 기호 (`"default"` 는 기호를 galmuri11 에서 빌림) |
| `font_height()` → px | 지금 글꼴의 줄 높이 |
| `sprite(name, rows)` → w, h | 스프라이트 정의. `rows` = 같은 길이 문자열 목록, 또는 줄바꿈으로 나눈 글 하나 (`[[` … `]]`, 줄 앞뒤 빈칸 · 빈 줄은 무시). `#` 검정, `o` 흰색, `:` 회색 25%, `+` 50%, `%` 75%, `.` 투명. 최대 400×300 (화면 한 장 — 타이틀 · 컷신 그림도), 256개 |
| `spr(name, x, y, [{flip=, flipy=, scale=}])` | 스프라이트 그리기 (좌우 · 상하 뒤집기, 정수 배) |
| `btn(k)` / `btnp(k)` | 누르고 있음 / 이번 프레임에 막 눌림. `k` = `"up" "down" "left" "right" "a" "b" "start" "select"` |
| `touch()` / `touchp()` / `touchr()` → x, y | LCD 터치 (한 점, 화면 픽셀): 닿아 있음 / 이번 프레임에 막 닿음 (톡) / 막 뗌 (마지막 자리). 아니면 `nil` — `local x, y = touchp() if x then … end`. 시뮬레이터에서는 화면을 마우스로 누른다. 대화창은 화면 어디든 톡 = A, 메뉴는 항목을 톡 = 고름 (런타임이 해 준다) |
| `vibrate(ms, [세기])` / `vibrate({켬, 끔, 켬, …}, [세기])` | 진동 모터. ms 동안 (최대 5000, `0` = 멈춤) 또는 무늬 (ms, 16 칸까지). 세기 0~1 (기본 1). 시간은 프레임 단위 (30 fps 면 33 ms) 라 더 짧은 칸은 뭉쳐진다. 시뮬레이터는 본체가 떨린다 |
| `vibrating()` → 참/거짓 | 지금 떨고 있나 |
| `tilt()` → x, y, z | 기울기 (g). 놓은 판 = `0, 0, 1`. x + = 오른쪽이 내려감, y + = 아래(사람 쪽)가 내려감 — 공 굴리기는 `vx = vx + x * k`. 시뮬레이터는 STATS 의 TILT 패드를 끈다 (두 번 누르면 평평) |
| `time()` / `frame()` | 불러온 뒤 지난 초 / 프레임 수 (실제 시각이 아님) |
| `date()` → 표 | 현지 시각 `{year, month, day, hour, min, sec, wday, yday}` (`wday` 1 = 일요일). 모르면 `nil`. Studio 는 PC 시각, 창 없이 시험 (`run` · `sim_run`) 은 2026-01-01 (목) 09:00:00 부터 프레임으로 센다 |
| `rnd([n])` | `n` 이 있으면 0 ~ n-1 정수, 없으면 0 ≤ x < 1 |
| `log(fmt, ...)` / `print(...)` | Studio 콘솔 · 시험 명령 출력에 기록. `log` 는 인자가 둘 이상이면 `string.format` |
| `save.set(k, v)` | 게임 저장 (기기를 꺼도 남는다). `k` = 글 (1 ~ 64 바이트), `v` = 불 · 수 · 글 · 표(글 · 정수 열쇠, 안에 같은 값들), `nil` 이면 지움. 그 자리에서 값을 복사해 둔다 (나중에 표를 고쳐도 저장은 그대로 → 바뀌면 다시 `set`). 함수 · 무한 · NaN · 자기를 담은 표는 오류 |
| `save.get(k, [기본값])` → 값 | 저장한 값 (부를 때마다 새 표). 없으면 기본값 (없으면 `nil`) |
| `save.keys()` / `save.clear()` | 저장된 열쇠 목록 (정렬) / 모두 지움 |
| `map.new(rows, legend, [opt])` → 맵 | 타일 맵. `rows` = 같은 길이 글 목록, **글자 하나 = 칸 하나** (ASCII 만). `legend` = 글자 → `{ spr = "이름", fill = 색, solid = true, flip =, scale = }` (`.` 과 빈칸은 범례 없으면 빈 칸). `opt = { tile = 16, solid_edges = true }` (칸 크기 px, 맵 밖을 막힌 칸으로 볼지 — 방 출구가 있으면 `false`) |
| `m:draw([x, y])` | 칸 (0,0) 을 화면 (x, y) 에. 보이는 칸만 그린다 (스크롤은 x, y 를 음수로) |
| `m:get(cx, cy)` / `m:set(cx, cy, ch)` | 칸 글자 읽기 (밖이면 `nil`) / 바꾸기 (문 열기 등, 범례에 있는 글자만). **칸 좌표는 0부터** |
| `m:solid(cx, cy)` / `m:hit(px, py, w, h)` | 막힌 칸인가 / 맵 안 픽셀 상자(맵 왼쪽 위 = 0,0)가 막힌 칸에 닿나 — 움직이기 전에 새 자리로 검사 |
| `m:cell(px, py)` → cx, cy | 픽셀 → 칸 (`px // tile`) |
| `m:find(ch)` → cx, cy / `m:all(ch)` → `{ {x=, y=}, … }` | 그 글자가 있는 첫 칸 (없으면 `nil`) / 모든 칸 — 맵 글자로 NPC · 물건 자리를 적어 두고 찾는다 |
| `m.w` · `m.h` · `m.tile` | 칸 수 · 칸 크기 |
| `ui.dialog(who, pages, [done 또는 opt])` | 화면 아래 대화창 (글 3줄, `who` 는 이름 꼬리표, `nil` 이면 안내). `pages` = 글 또는 글 목록, A 로 다음 쪽 · 닫기. `opt = { portrait = "스프라이트", done = 함수 }` |
| `ui.menu(items, [done 또는 opt])` → 번호, 글 | 가운데 메뉴. 위 · 아래 고르기, A 정하기, B 그만 (`nil`). `opt = { index =, cancel = false, x =, y =, done = }` |
| `ui.ask(who, text, items, [done 또는 opt])` → 번호, 글 | 대화창에 물음 + 위 오른쪽에 고르기 |
| `ui.run(function() … end)` | 대화 · 메뉴를 **차례대로** (코루틴). 안에서는 `ui.dialog` 가 닫힐 때까지 기다리고 `ui.menu` · `ui.ask` 가 고른 번호를 돌려준다. 이벤트 · 컷신에 |
| `ui.wait(n)` / `ui.busy()` / `ui.close()` | `ui.run` 안에서 n 프레임 쉬기 / 무엇이 열려 있나 / 모두 닫기 |
| `ui.font([name])` → 이전 이름 | 대화창 · 메뉴 글꼴 (기본 `"galmuri11"`). 게임 글꼴과 맞출 때 |
| `ui.dialog` · `ui.ask` 의 `opt.page` | `function(i, 글)` — 쪽이 보일 때마다 (대사 음성 등) |
| `snd.tone(hz, ms, [opt])` → 채널 | 소리 하나. `opt = { wave = "square" \| "tri" \| "saw" \| "sine" \| "noise", vol = 0~1 (기본 0.5), to = 끝 Hz (미끄러짐), ch = 1~4 }`. 채널을 안 주면 빈 채널 |
| `snd.play(notes, [opt])` → 채널 | 음표 글: `"C5 E5 G5:200 - A4"` (이름 · `#`/`b` · 옥타브(생략하면 앞 음표) · `:ms`, `-` 쉼표, `440:100` Hz 로도). `opt = { len = 음표 기본 ms (120), wave =, vol =, ch =, loop = true (배경 음악) }`. 64 음표까지 |
| `snd.voice(file, [opt])` → 참/거짓, 까닭 | WAV 재생 (PCM 8 · 16비트, 모노 · 스테레오, 아무 표본율 — 16 kHz 모노 16비트 권장). 대사 음성 · 긴 효과음. 하나씩 (새로 틀면 앞의 것은 멈춤) |
| `snd.stop([ch])` / `snd.busy([ch])` | 멈춤 · 나는 중인가. `ch` = 1~4 · `"voice"` · `"notes"` (악기 음) · `"midi"` · 없으면 모두 |
| `snd.midi(file, [opt])` → `true, 길이(초)` / `false, 까닭` | 표준 MIDI 파일 (`.mid`, 형식 0 · 1, 프로젝트 안 경로) 을 악기 음으로 재생 (8 음 동시, 10 번 채널 = 드럼). `opt = { loop =, vol = 0~1, tempo = 0.125~4 배 }`. 길이는 1 배 기준. 효과음 채널과 따로라 배경 음악으로 |
| `snd.midi_time()` → 초 / `nil` | MIDI 재생 뒤 지난 시간 (멈춰 있으면 nil). 끝났는지는 `snd.busy("midi")` |
| `snd.volume([v])` → 이전 값 | 전체 소리 크기 0~1 |
| `snd.inst(part, [악기])` → 이전 이름 | 파트 1~16 (MIDI 채널처럼, 10 = 드럼) 의 악기: `piano` `epiano` `organ` `lead` `strings` `brass` `flute` `bass` `guitar` `bell` `chip` `drums` 또는 MIDI 악기 번호 0~127. `snd.insts()` = 이름 목록 |
| `snd.note_on(part, note, [세기])` / `snd.note_off(part, [note])` | 악기 음 누름 / 뗌 (8 음 동시). `note` = MIDI 번호 (60 = C4) 또는 `"C4"` `"D#5"`, 세기 0~1 (기본 0.8). 뗄 때까지 울린다 (`piano` · `guitar` · `bell` 은 저절로 사라짐). `note` 를 빼면 그 파트 모두. 드럼 (10): 36 북 · 38 스네어 · 42 하이햇 · 46 열린 하이햇 · 49 심벌 |
| `snd.play` · `snd.tone` 의 `opt.inst` | 음표 글 · 소리 하나를 악기 소리로 (예: `snd.play("C5 E5 G5", { inst = "bell" })`). `snd.stop("notes")` · `snd.busy("notes")` = 악기 음만 |
| `require(name)` → 값 | 프로젝트 안 다른 Lua 파일 (`"story"` → `story.lua`, `"data.items"` → `data/items.lua`). 한 번만 실행되고 돌려준 값을 기억 |

**대화창 · 메뉴가 열려 있거나 `ui.run` 이 도는 동안은 런타임이 입력을 맡고 `update()` 를 부르지 않는다** (`draw()` 는 부르고 그 위에 대화창을 그린다). 그래서 대화를 닫은 A 가 게임에 다시 들어가지 않는다. 대화창을 직접 그리지 말고 `ui.*` 를 쓴다.

```lua
-- NPC 앞에서 A: 차례대로 말하고 묻는다
if btnp("a") and near_npc then
  ui.run(function()
    ui.dialog("선배", {"바람, 수련을 떠난다고?", "그럼 하나만 묻자."})
    if ui.ask("선배", "printf 는 쓸 줄 알지?", {"물론", "아니요"}) == 1 then
      ui.dialog(nil, "(커피 두 잔을 얻었다)")
      save.set("coffee", 2)
    end
  end)
end
```

표준 라이브러리: `string` · `table` · `math` · `utf8` · `coroutine` · base. **없음**: `io` · `os` · `package` · `debug` · `dofile` · `loadfile` (파일 · OS 에 닿지 않는다).

## 한도

| 항목 | 값 | 넘으면 |
|---|---|---|
| Lua 메모리 | 1 MB | 메모리 오류로 멈춤 → 큰 표를 프레임마다 새로 만들지 않는다 |
| 프레임당 Lua 명령 | 2천만 | "frame too long" 오류로 멈춤 (무한 반복) |
| 스프라이트 | 256개, 그림 공간 128 KB (한 점 4비트 — 128×128 하나 8 KB, 400×300 하나 60 KB) | `no room` 오류 |
| 저장 | 16 KB (파일 크기) | `save is full` 오류 |
| 맵 | 255 × 255 칸, 맵 하나 = 칸 수 바이트 + 약 1 KB (Lua 메모리) | `map.new` 오류 |
| 소리 | 합성 채널 4 + 음성 1, 16 kHz 모노 | 빈 채널이 없으면 가장 오래된 것을 바꾼다 |

저장은 바뀐 뒤 프레임 끝에 파일로 쓰되 1초(30 프레임)에 한 번까지만이다 (기기 SD 카드를 아낀다). 그래도 `save.set` 은 점수 · 단계 · 설정이 바뀔 때만 부른다 (프레임마다 부르지 않는다).
`run` 명령 · MCP 시험은 늘 **빈 저장**에서 시작하고 파일을 쓰지 않는다 (같은 입력이면 같은 결과). 이어 하기를 시험하려면 한 번 돌리는 동안 `save.set` 다음 `save.get` 으로.

기기 CPU 는 150 MHz Cortex-M33 이다. `draw()` 에서 점을 하나씩 수만 개 찍기보다 `rect` · `spr` · `text` 를 쓴다.

## 글 · 대사

- 한 줄에 들어가는 글자: galmuri11 로 한글 약 30자 (400px). 대화창은 `wrap` 으로 줄바꿈한다.
- 회색 바탕 위 글자는 `outline = 0` (흰 테두리)으로 읽히게.

## 파일

| 파일 | 내용 |
|---|---|
| `cart.json` | 이름 · 판 · fps · 첫 파일(`entry`) · 틀(`template`) |
| `design.md` | 설계서 — 사람과 같이 보는 문서 |
| `main.lua` 등 `*.lua` | 게임 코드 · 데이터 |
| `CLAUDE.md` | 이 파일 (Studio 가 다시 씀) |
| `save.m42` | 게임 저장 (Studio 에서 플레이하면 생김, Lua 값 글자). 고쳐도 되고, 지우면 새 게임. Studio Run > Clear save data |
