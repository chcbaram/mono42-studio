# 03. Studio 앱 · 시뮬레이터

Rust + egui(eframe 0.37), macOS · Linux · Windows. 모양은 baram-can-studio 와 같은 레트로 스타일 (`theme.rs`).

## STUDIO 화면

![Studio 화면 구역](images/studio-layout.svg)

| 번호 · 영역 | 지금 되는 것 | 아직 |
|---|---|---|
| ① 메뉴 | File · Edit · Project · Run · Device · AI · View · Help (아래) | Device |
| ② PROJECT · FILES | 이름 · 폴더 · 틀 표, 프로젝트 폴더 나무 (VS Code 탐색기처럼 폴더는 뒤, 종류별 색 아이콘), 파일 감시 (06-projects.md) | |
| ② ASSETS · CHECK | 자리만 | 에셋 검사 |
| ③ EDITOR | 프로젝트 파일 편집 (고정폭), 저장 ⌘S. **`.lua` 는 문법 색** (아래), **줄 번호**, **오류 줄 표시 · 그 줄로 가기**, **찾기 · 바꾸기** (아래) | 정규식 찾기, 여러 파일에서 찾기 |
| ④ CONSOLE | 게임 `log` · `print`, 불러오기 표시, 오류(빨강, 스택 추적 포함) | MCP 도구 호출 기록 |
| ⑤ SIMULATOR | 런타임 화면, 본체 모양, 화면 버튼, 화면 마우스 = 터치, 진동하면 본체가 떨림 | 시각 · 배터리 조절 |
| ⑥ STATS | FRAME · API · BUTTONS(눌린 버튼) · GAMEPAD(켠 패드 이름) · DEVICE · DEV MAX(기기 프레임 시간 어림: 최근 1초 평균 = Lua + 그리기, 가장 긴 프레임 → fps, 한 프레임 (27 fps 면 37 ms) 을 넘으면 노랑 — 12 문서 「기기 속도 흉내」) · LUA HEAP(지금 / 한도 / 최고) · LUA OPS(프레임당 명령 수, 최근 1초 평균 · 최대. 자리 폭 고정이라 떨리지 않음) | 기기 프레임 시간 추정 |
| ⑥ TOUCH · TILT · VIBRATE | 화면을 마우스로 누른 자리 / 기울기 패드 (끌기, 두 번 눌러 평평) / 진동 세기 — 02-runtime.md "터치" · "진동 · 기울기" | |
| ⑥ CLOCK | `date()` 가 보는 시각 (PC 현지 시각 + 바꾼 만큼, 바꿨으면 노랑). 값을 누르면 글로 고침 (`2026-12-07 06:59:50` · `06:59:50` · `06:59`, Enter 정함 · Esc 그만), 단추 `-1h` `-1m` `+1m` `+1h` · `now` (PC 시각으로). 바꾼 뒤에도 흐른다, 앱을 다시 켜면 PC 시각 | |
| ⑥ SAVE | 게임 저장 파일 `save.m42` 크기 / 16 KB (없으면 `--`) | |
| ⑦ 상태 줄 | SIM 상태(실행 · 멈춤 · 오류) · Lua 힙 · MCP (`.mcp.json` 있음) | 기기 · SD 상태 |

동작하는 메뉴: File (New project · Open project · Save ⌘S · Save as template · Quit), Edit (Find ⌘F · Replace ⌘⌥F / Ctrl+H), Project (Game info… · Open design.md · Check assets), File > Examples · Save copy as · Export game · Import game (`.m42game` 한 파일, 06-projects.md), Run > Gamepad… (아래 "게임패드"), Run > Device speed · Device profile (12 문서 「기기 속도 흉내」), View > Perf overlay (아래), Run > Sound (시뮬레이터 소리를 스피커로 · 켬 끔 저장, 소리 장치가 없으면 "Sound (no audio device)" · 꺼져 있으면 SIMULATOR 제목 막대 오른쪽에 노란 「SOUND OFF」 (누르면 켬), 장치가 없으면 「NO AUDIO」 — 02-runtime.md "소리"). Studio 안 터미널은 오른쪽 끝 패널(기본) 또는 아래 패널의 CONSOLE · TERMINAL 탭 — View > Terminal · Terminal position ([08-terminal.md](08-terminal.md)), Run, View, Help (About: 버전 · 제작자 BARAM · GitHub 링크). AI (Claude Code in Studio · Ask Claude Code… · Open in terminal window · Copy command · Update CLAUDE.md · .mcp.json · MCP server settings: 이 프로젝트의 `.mcp.json` 상태 · 쓰기, 사용자 범위 등록 명령 복사, `ANTHROPIC_API_KEY` 경고 — 07 문서). 메뉴 아래 **도구 줄** (DEVICE 고르기 · Connect / Disconnect · Scan │ TARGET (RAM · SD · FLASH) · ▶ Run / ■ Stop (한 단추) · ⇪ Push (F6) · Shot · Mirror (기기 화면을 시뮬레이터 패널에) │ Touch · Tilt 원격 │ 🎮 Controller — 기기로 시뮬레이터 조작), Device ▸ Device update… (펌웨어 · 글꼴 자산 올리기) · Device games… (기기 게임 넣기 · 지우기 · 저장) · Device info… (모델 · 판 · 기능 · 부품, 펌웨어 66) · Connect / Disconnect (상태 줄 DEVICE · SD) 와 아래 패널 DEVICE CLI 탭은 [14-device-update.md](14-device-update.md). Device 의 나머지 · Check assets 는 자리만. 상태 줄 MCP: 프로젝트에 `.mcp.json` 이 있으면 `MCP .mcp.json` (연결 여부는 Claude Code 쪽이라 모른다). 프로젝트 · 틀 · 파일 감시는 [06-projects.md](06-projects.md).

## 실행 흐름

![시뮬레이터 실행 흐름](images/sim-flow.svg)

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
- 본체 버튼은 마우스로 눌러도 된다. 키보드 · 게임패드로 누른 버튼도 본체에서 눌린 모양으로 보인다.

## 성능 오버레이 (`crates/app/src/perf.rs`)

**View ▸ Perf overlay** 를 켜면 시뮬레이터 화면 왼쪽 위에 녹색 글자로 겹친다 (게임 화면 · 캡처에는 들어가지 않는다).

| 줄 | 뜻 |
|---|---|
| FPS | 최근 1초에 실제로 돈 프레임 · 기기 어림 fps (Device speed 를 켜면 `(device speed)`: 실제 FPS 가 곧 기기 어림) |
| OPS | 프레임당 Lua 명령 (최근 1초 평균 · 최대) |
| CPU | 기기 부하 = 기기 어림 시간 ÷ 한 프레임 (27 fps 면 37 ms) (평균 · 최대). 100 % 넘으면 그 프레임은 27 fps 를 놓친다 — 빨강 |
| lua + draw | 기기 어림 시간을 Lua · 그리기 (고정 몫 포함) 로 나눈 것 |
| 막대 | 최근 1초 프레임마다 부하 (가는 선 = 100 %, 넘은 막대는 빨강) |

## 게임패드 (`crates/app/src/gamepad.rs`)

Xbox 패드 같은 게임패드를 USB · Bluetooth 로 연결하면 바로 시뮬레이터 버튼으로 들어간다 (키보드 · 마우스와 합친다).

| 읽는 쪽 | 패드 |
|---|---|
| `gilrs` (macOS · Windows · Linux, 꽂고 뽑기 감지) | 아래를 뺀 모든 패드 |
| macOS GameController 프레임워크 (`objc2-game-controller`) | macOS 의 Xbox · PlayStation · Switch Pro 패드 (USB vendor 045e · 054c · 057e) |

- macOS 에서 Xbox 패드는 HID 로 보이지만 버튼이 표준 단추가 아니라 제조사 전용 값 하나(page 0xFF00)로 들어와서 `gilrs` 로는 아무것도 안 들어온다. 그래서 GameController 로 읽는다 (2026-12-13, Xbox Series 유선으로 확인).
- 두 쪽 모두 매 프레임 패드 모습(눌린 단추 · 축 값)을 떠서 쓴다. 매핑 받기 = 지난 프레임과 비교해 새로 눌린 입력.

| 기기 버튼 | 기본 배치 (Xbox 이름) |
|---|---|
| UP · DOWN · LEFT · RIGHT | D-pad, 왼쪽 스틱 (반 넘게 기울임) |
| A | A, Y |
| B | B, X |
| START | Menu (≡) |
| SELECT | View (⧉) |

**Run > Gamepad…** 창:

| 구역 | 하는 일 |
|---|---|
| PADS | 연결된 패드 목록. `Use` 를 끄면 그 패드는 시뮬레이터에 안 들어간다. 이름을 누르면 아래 MAPPING 에서 고친다. ● = 지금 뭔가 눌림, 오른쪽 = 읽는 쪽 · 매핑 출처 (`GameController` · `SDL mapping` · `driver` · `no mapping`) |
| MAPPING | 기기 버튼마다 붙은 패드 입력. 입력을 누르면 지운다, `+` 를 누르고 패드 단추를 누르거나 스틱을 크게 기울이면 붙는다. 지금 눌린 입력은 초록 |
| Swap A/B | A · B 줄을 맞바꾼다 (Nintendo 배치 패드) |
| Reset to default | 이 패드의 매핑을 기본 배치로 |

- 매핑은 패드 종류(gilrs UUID, GameController 는 `gc:제조사:종류`)마다 따로 앱 설정(`gamepad` 키, JSON)에 저장한다. 고친 적 없는 패드는 기본 배치 (`(default)` 로 표시).
- 흔한 패드는 SDL 매핑으로 표준 이름(A · B · D-pad …)이 된다. 매핑이 없는 패드는 단추가 원시 코드 `#번호` 로 잡힌다 (그 OS · 그 패드에서만 맞음).
- 패드 진동은 아직 없다 (`gilrs` 가 macOS 진동을 지원하지 않음).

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
| `MONO42_CLICKS=24,14@1500;…` | 그 시각 (ms) 에 창 좌표 (논리 px) 를 클릭 — 메뉴를 열어 둔 화면 등 (예: `24,14` = File 메뉴) |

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
