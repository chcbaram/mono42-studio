# 03. Studio 앱 · 시뮬레이터

Rust + egui(eframe 0.37), macOS · Linux · Windows. 모양은 baram-can-studio 와 같은 레트로 스타일 (`theme.rs`).

## STUDIO 화면

```
┌ File  Edit  Project  Run  Device  AI  View  Help ───────────────────────────────────┐
│ PROJECT      │ EDITOR — MAIN.LUA  (* = 고쳤지만 안 돌림)   │ SIMULATOR                  │
│  main.lua    │                                              │  ┌──────────────────┐     │
│  cart.json   │  편집기 (main.lua)                           │  │ 노란 본체 + 화면  │     │
│  design.md   │                                              │  │ D-pad  B A        │     │
│ ASSETS       │                                              │  │  SELECT START     │     │
│ CHECK        ├──────────────────────────────────────────────┤  └──────────────────┘     │
│              │ CONSOLE  (log · print · 오류는 빨강)         │ STATS                      │
├──────────────┴──────────────────────────────────────────────┴────────────────────────────┤
│ ○ DEVICE none │ SD -- │ SIM 30 fps │ LUA 22 KB │ ○ MCP off      F5 run  F8 pause  F10 step │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

| 영역 | 지금 되는 것 | 아직 |
|---|---|---|
| PROJECT · ASSETS · CHECK | 자리만 | 프로젝트 폴더 열기, 파일 감시, 에셋 검사 |
| EDITOR | 프로젝트 파일 편집 (고정폭), 저장 ⌘S. **`.lua` 는 문법 색** (아래), **줄 번호**, **오류 줄 표시 · 그 줄로 가기**, **찾기 · 바꾸기** (아래) | 정규식 찾기, 여러 파일에서 찾기 |
| CONSOLE | 게임 `log` · `print`, 불러오기 표시, 오류(빨강, 스택 추적 포함) | MCP 도구 호출 기록 (4단계) |
| SIMULATOR | 런타임 화면, 본체 모양, 화면 버튼 | 진동 흔들림, 기울기 · 시각 · 배터리 조절 |
| STATS | FRAME · API · BUTTONS(눌린 버튼) · LUA HEAP(지금 / 한도 / 최고) · LUA OPS(프레임당 명령 수, 최근 1초 평균 · 최대. 자리 폭 고정이라 떨리지 않음) | 기기 프레임 시간 추정 |
| (STATS) TOUCH · TILT · VIBRATE | 화면을 마우스로 누른 자리 / 기울기 패드 (끌기, 두 번 눌러 평평) / 진동 세기 (진동하면 본체가 떨림) — 02-runtime.md "터치" · "진동 · 기울기" | |
| (STATS) SAVE | 게임 저장 파일 `save.m42` 크기 / 16 KB (없으면 `--`) | |
| 상태 줄 | SIM 상태(실행 · 멈춤 · 오류) · Lua 힙 | 기기 · SD · MCP 상태 |

동작하는 메뉴: File (New project · Open project · Save ⌘S · Save as template · Quit), Edit (Find ⌘F · Replace ⌘⌥F / Ctrl+H), Project (Open design.md · Check assets), File > Examples · Save copy as (06-projects.md), Run > Sound (시뮬레이터 소리를 스피커로 · 켬 끔 저장, 소리 장치가 없으면 "Sound (no audio device)" — 02-runtime.md "소리"). Studio 안 터미널은 오른쪽 끝 패널(기본) 또는 아래 패널의 CONSOLE · TERMINAL 탭 — View > Terminal · Terminal position ([08-terminal.md](08-terminal.md)), Run, View, Help (About: 버전 · 제작자 BARAM · GitHub 링크). AI (Claude Code in Studio · Ask Claude Code… · Open in terminal window · Copy command · Update CLAUDE.md · .mcp.json · MCP server settings: 이 프로젝트의 `.mcp.json` 상태 · 쓰기, 사용자 범위 등록 명령 복사, `ANTHROPIC_API_KEY` 경고 — 07 문서). Device · Check assets 는 자리만. 상태 줄 MCP: 프로젝트에 `.mcp.json` 이 있으면 `MCP .mcp.json` (연결 여부는 Claude Code 쪽이라 모른다). 프로젝트 · 틀 · 파일 감시는 [06-projects.md](06-projects.md).

## 실행 흐름

```
편집기 main.lua ──F5──► Sim::load ──► m42_vm_load (스프라이트 · 기록 · 난수 초기화, init())
                                        │
egui 화면 갱신마다  Sim::tick ──► 지난 시간만큼 30 fps 프레임 (한 번에 최대 3)
                                        │  버튼 = 키보드 | 본체 마우스
                                        ▼
                                  m42_vm_frame (update · draw)
                                        │
                           프레임버퍼 → 텍스처 (정수 배율, NEAREST) → 본체 화면
```

오류가 나면 시뮬레이터 아래에 첫 줄을 빨갛게 보이고, 전체는 콘솔에 남긴다. 다시 돌리려면 고치고 F5.

## 조작

| 키 | 동작 |
|---|---|
| F5 | 편집기 내용을 불러 처음부터 실행 (편집기에서 키보드를 놓아 방향키가 바로 게임으로) |
| F8 | 멈춤 / 다시 |
| F10 | 한 프레임 (멈춤 상태로) |
| 화살표 | D-pad |
| X / Z | A / B |
| Enter / Shift | START / SELECT |

- 편집기에 글자를 입력하는 중에는 게임 키가 먹지 않는다. 편집기 밖을 누르거나 F5.
- 본체 버튼은 마우스로 눌러도 된다. 키보드로 누른 버튼도 본체에서 눌린 모양으로 보인다.

## 시뮬레이터 화면

- 400×300 1비트를 **실제 픽셀 기준 정수 배율**로 키운다 (1비트 픽셀이 뭉개지지 않게). Retina 에서는 2배.
- 화면 시작점도 **실제 픽셀 경계에 맞춘다** (`shell::snap`). 안 맞추면 배율이 정수여도 어떤 줄은 두 번 · 어떤 줄은 한 번 그려져 디더 무늬에 가로 줄무늬가 생기고 글자 획 굵기가 들쭉날쭉했다 (2026-12-06 고침).
- View > **RLCD look**: 반사광 느낌의 회녹색 바탕 / 끄면 순수 흑백.
- View > **Device frame**: 본체 모양을 두른다 (기본 켬). 창이 좁아 본체가 안 들어가면 화면만.
- 오른쪽 패널 최소 폭은 본체(또는 화면)가 1pt = LCD 1픽셀 이상으로 들어가는 폭.

### 본체 모양 (`shell.rs`)

그림 파일이 아니라 도형으로 그린다. 배치 · 색은 2026-12-06 기기 그림 시안에서 쟀다 (화면 폭 750 px = LCD 400 으로 환산).

| 부분 | 위치 (LCD 픽셀 단위, 본체 508 × 544) | 색 |
|---|---|---|
| 본체 | 둥근 모서리 22 | 노랑 `#F8E35A` |
| 화면 테두리 | (18, 17) ~ (490, 364), 화면은 (54, 40) 부터 400 × 300 | 검정 `#1E1E1E` |
| D-pad | 가운데 (107, 448), 팔 45 · 반폭 16.5 | 짙은 회색 `#3A3A3C` |
| B · A | (352, 447) · (420, 447), 반지름 22 | 자주 `#9C3662` |
| SELECT · START | (226, 503) · (281, 503), 40 × 15, 이름은 아래에 인쇄 | 회색 `#868682` |

실제 케이스가 정해지면 `shell.rs` 위쪽 상수만 바꾼다. 버튼이 본체 밖으로 나가면 컴파일할 때 걸린다 (`const` 검사).

## 앱 아이콘 (`icon.rs`)

노란 본체 · 검은 화면 테두리 · 화면 속 로봇 하나 · D-pad · A/B · SELECT/START 를 코드로 그린다 (본체와 같은 색 상수).
16 ~ 32 px 에서도 알아보게 화면 안은 로봇과 땅 한 줄만.

- 실행 중: 창 · Dock · 작업 표시줄 아이콘
- 배포: `cargo run -- icon DIR` → PNG(1024) · `.icns`(macOS, 32~1024) · `.ico`(Windows, 16~256)

## 개발용 캡처 (`dev.rs`)

| 환경 변수 | 뜻 |
|---|---|
| `MONO42_SCREENSHOT=out.png` | 잠시 뒤 창을 PNG 로 저장하고 닫는다 (창 크기는 저장하지 않음) |
| `MONO42_SCREENSHOT_WAIT_MS=1500` | 캡처까지 기다리는 시간 |
| `MONO42_SCREENSHOT_HOLD=a,right` | 그 버튼을 누른 채로 (눌린 모양 · 게임 반응 확인) |

나중에 MCP `sim.screenshot` 과 문서용 그림에도 쓴다.

## 편집기 문법 색 (`crates/app/src/highlight.rs`)

`.lua` 파일만 색칠한다 (md · json 은 그대로).

**줄 번호** (모든 파일): 편집기 왼쪽 칸. 폭은 자리수에 맞춘다 (최소 2자리). 자동 줄넘김으로 이어진 줄에는 번호를 안 붙인다 (`PlacedRow::ends_with_newline` 다음 줄만 새 번호). 커서가 있는 줄 번호는 밝게 (편집기에 초점이 있을 때). 보이는 줄만 그린다. 작은 Lua 5.4 토크나이저 → egui `LayoutJob` (syntect 같은 큰 라이브러리 없이).

| 종류 | 예 | 어두운 / 밝은 테마 (VS Code 기본 색과 비슷) |
|---|---|---|
| 키워드 | `local function if then end` | 보라 |
| `true` `false` `nil` | | 파랑 |
| 숫자 | `24` `0x1F` `3.5e-2` | 연두 / 초록 |
| 문자열 | `"a"` `'b'` `[[ … ]]` `[==[ … ]==]` | 주황 / 빨강 |
| 주석 | `-- …` `--[[ … ]]` | 초록 |
| **MONO42 API** | `spr` `btnp` `sprite` `print` `require` … | 노랑 / 갈색 |
| Lua 기본 · 표준 라이브러리 | `ipairs` `pairs` `math` `string` `self` | 청록 |

- API 이름은 런타임 C 소스(`runtime/src/m42_lua.c` 의 `api[]` 표)에서 빌드할 때 읽는다 → API 를 늘리면 색도 저절로 따라온다. 런타임이 바꿔 끼운 `print` 도 API 색.
- `.` `:` 뒤 이름은 필드라 색칠하지 않는다 (`p.spr`, `obj:cls()`). 이어 붙이기 `..` 뒤는 다시 색칠.
- 시험: 종류 나누기, 긴 문자열 · 주석, 필드, 아무 글(끝나지 않은 문자열 · 한글 · 이모지)에도 조각이 빈틈없이 글자 경계로 이어지는지.

## 오류 줄로 가기

| 어디서 | 하는 일 |
|---|---|
| CONSOLE 의 오류 · 스택 추적 줄 | `main.lua:12` 처럼 위치가 있는 줄은 가리키면 밑줄 · 손 모양, 누르면 그 파일 · 그 줄로. 스택 추적은 줄마다 따로 누른다 |
| SIMULATOR 아래 오류 한 줄 | 같다 |
| 편집기 | 지금 오류가 이 파일의 줄이면 그 줄을 옅은 빨강, 줄 번호를 빨강으로 |

- 가기: 다른 파일이면 지금 파일을 저장하고 연다 → 커서를 그 줄 앞에 → 그 줄이 편집기 가운데 오게 스크롤 → 편집기가 키보드를 잡는다.
- 위치 읽기: `highlight::lua_location` — 줄에서 처음 나오는 `이름.lua:줄`. 런타임 오류, 스택 추적, `require` 한 파일의 문법 오류 모두 이 꼴이다. 프로젝트에 없는 파일이면 콘솔에 알림.
- 빨간 표시는 글자 위에 옅게 덧칠한다 (편집기 바탕이 나중에 그려져서 밑에 깔 수 없다).
- 확인: 일부러 오류를 넣은 프로젝트에서 스택 추적 줄을 눌러 197줄로 스크롤 · 빨간 표시, 3줄(파일 처음 쪽)도 빈틈 없이.

## 찾기 · 바꾸기 (`crates/app/src/find.rs`)

편집기 제목 아래에 찾기 막대 (VS Code 처럼). 지금 연 파일 하나에서, 글자 그대로 찾는다 (정규식 없음).

```
[⌄] [Find______________] Aa ab  3 / 12  ↑ ↓ ×
    [Replace___________] Replace  All
```

| 키 · 단추 | 하는 일 |
|---|---|
| ⌘F (Windows · Linux Ctrl+F) | 찾기 막대 열기. 편집기에서 한 줄 안을 골라 두었으면 그 글로 찾는다. 커서 뒤 첫 곳부터 |
| ⌘⌥F (Windows · Linux Ctrl+H) · `⌄` | 바꾸기 줄까지 (macOS 의 ⌘H 는 "숨기기" 라 쓰지 않는다) |
| Enter · ↓ · ⌘G · F3 | 다음 (끝이면 처음으로) |
| Shift+Enter · ↑ · ⇧⌘G · Shift+F3 | 이전 |
| `Aa` · `ab` | 대 · 소문자 가리기 · 낱말 전체만 (`_` 와 한글도 낱말 글자) |
| 바꾸기 칸에서 Enter · Replace | 지금 것을 바꾸고 다음으로 |
| All | 모두 바꾸기 (`N replaced`) |
| Esc · × | 닫기 → 편집기가 지금 찾은 곳을 고른 채 키보드를 잡는다 |

- 찾은 곳은 모두 옅은 주황, 지금 것은 진하게 + 테두리. 지금 것으로 커서를 옮기고 편집기 가운데로 스크롤한다.
- 터미널이 키보드를 잡고 있으면 이 키들은 터미널 프로그램 몫 (Ctrl+F · Ctrl+H · Esc 를 가로채지 않는다).
- 되돌리기: 바꾼 뒤 편집기에서 ⌘Z. 찾기 막대에서 여러 번 바꾼 것은 한 번에 되돌아간다 (편집기 되돌리기 기록은 편집기가 키보드를 잡았을 때 쌓인다).
- 시험 (`find::tests`): 대 · 소문자, 낱말, 겹치지 않게, 한글 · 바이트 → 글자 번호, 모두 바꾸기 (`a` → `aa` 처럼 바꾼 글이 다시 걸리는 경우), 다음 위치.
- 확인: 실제 앱에서 ⌘F · ⌘⌥F · Enter 로 오가기 · 스크롤 · Replace · All · Esc · ⌘Z 를 캡처로 봤다.
