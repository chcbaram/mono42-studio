# {{TITLE}} — MONO42 게임 프로젝트

> 이 파일은 MONO42 Studio 가 만든다 (Project > Update CLAUDE.md 로 다시 씀). 고치지 말고, 메모 · 결정은 `design.md` 에.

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
| `--press SPEC` | 누를 버튼. `프레임:버튼` 또는 `시작-끝:버튼`, 쉼표로 여럿, `+` 로 동시에 (예: `0-30:right+a,45:start`). 버튼: up down left right a b start select |
| `--png FILE` | 마지막 화면을 PNG 로 (기본 2배). `--scale N` |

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
| `font([name])` → 이전 이름 | 글꼴 바꾸기: `"default"` (16px, 굵음) · `"galmuri11"` (16px 줄, 보통) · `"galmuri9"` (12px 줄, 작음). 셋 다 한글 · 영문 · ★♥▶ 같은 기호 |
| `font_height()` → px | 지금 글꼴의 줄 높이 |
| `sprite(name, rows)` | 스프라이트 정의. `rows` = 같은 길이 문자열 목록. `#` 검정, `o` 흰색, `:` 회색 25%, `+` 50%, `%` 75%, `.` 투명. 최대 128×128, 128개 |
| `spr(name, x, y, [{flip=, flipy=, scale=}])` | 스프라이트 그리기 (좌우 · 상하 뒤집기, 정수 배) |
| `btn(k)` / `btnp(k)` | 누르고 있음 / 이번 프레임에 막 눌림. `k` = `"up" "down" "left" "right" "a" "b" "start" "select"` |
| `time()` / `frame()` | 불러온 뒤 지난 초 / 프레임 수 |
| `rnd([n])` | `n` 이 있으면 0 ~ n-1 정수, 없으면 0 ≤ x < 1 |
| `log(fmt, ...)` / `print(...)` | Studio 콘솔 · 시험 명령 출력에 기록. `log` 는 인자가 둘 이상이면 `string.format` |
| `require(name)` → 값 | 프로젝트 안 다른 Lua 파일 (`"story"` → `story.lua`, `"data.items"` → `data/items.lua`). 한 번만 실행되고 돌려준 값을 기억 |

표준 라이브러리: `string` · `table` · `math` · `utf8` · `coroutine` · base. **없음**: `io` · `os` · `package` · `debug` · `dofile` · `loadfile` (파일 · OS 에 닿지 않는다).

## 한도

| 항목 | 값 | 넘으면 |
|---|---|---|
| Lua 메모리 | 256 KB | 메모리 오류로 멈춤 → 큰 표를 프레임마다 새로 만들지 않는다 |
| 프레임당 Lua 명령 | 2천만 | "frame too long" 오류로 멈춤 (무한 반복) |
| 스프라이트 | 128개, 그림 공간 32 KB | `no room` 오류 |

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
