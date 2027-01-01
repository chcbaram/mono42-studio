# 06. 프로젝트 · 틀(템플릿) · Claude Code 로 만들기

게임 하나 = **폴더 하나**. Studio 는 그 폴더를 열어 편집 · 실행하고, 파일이 바깥(Claude Code 등)에서 바뀌면 바로 다시 실행한다.
그래서 Claude Code 를 프로젝트 폴더에서 켜고 장르 · 스토리를 말하면, Claude 가 파일을 고치고 → 직접 시험하고 → Studio 시뮬레이터에 바로 뜬다.

## 프로젝트 폴더

```
robo-star/
 ├─ cart.json     이름 · 판 · fps · 첫 파일 · 틀
 ├─ design.md     설계서 (사람과 Claude 가 같이 보는 문서)
 ├─ CLAUDE.md     Claude Code 안내 (Studio 가 만든다, 손으로 고치지 않음)
 ├─ .mcp.json     Claude Code 가 MONO42 MCP 서버를 붙이는 설정 (07 문서)
 ├─ main.lua      첫 파일 (cart.json 의 entry)
 ├─ story.lua     … require 로 읽는 다른 Lua 파일 (하위 폴더도 됨: data/items.lua → require("data.items"))
 └─ save.m42      게임 저장 (save.set 하면 생김, 02 문서). 틀로 저장할 때는 빠진다
```

`cart.json`:

| 키 | 기본 | 뜻 |
|---|---|---|
| `id` | — | 영문 이름 (폴더 이름에서) |
| `title` | — | 제목 (한글 가능) |
| `author` | `"BARAM"` (새 프로젝트, `DEFAULT_AUTHOR`) | 만든 사람 (기기 런처에 보일 이름). 왼쪽 PROJECT 칸에 보인다 |
| `version` | `0.1.0` | 판 |
| `api` | 1 | 런타임 API 판 |
| `fps` | 27 | 초당 프레임 (1~60). 기기 LCD 갱신 26.7 Hz 에 맞춘 값 — 게임은 `fps()` 로 읽는다 (04 문서 「화면 갱신과 게임 빠르기」) |
| `entry` | `main.lua` | 처음 불러올 파일 |
| `template` | `""` | 만들 때 쓴 틀 |
| `cover` | 없음 | 기기 런처 표지 `cover.pbm` (13 문서) |
| `builtin` | `false` | **기본 펌웨어에 내장할 게임인가**. `true` 면 펌웨어 빌드가 넣고, `false` 면 원하는 사람만 받아서 기기에 올린다. 펌웨어는 `tools/builtin-games.py` (JSON: 게임마다 id · title · version · author · fps · entry · cover · files) 로 읽는다 — files 는 기기에 필요한 것만 (Lua · 표지 · 소리, `*.md` · `*.py` · `save.m42` · Studio 가 만드는 파일 · 숨은 파일 빼고). 지금 내장: cube · blocks · bricks · bugtap · tiltball · timer · piano (2026-12-18) · bball (2027-01-02) |

**Project ▸ Game info…** (2026-12-18): title · author · version · fps · builtin (Include in default firmware) 을 고치는 창 (cover 는 상태만 보임). 왼쪽 PROJECT 칸에 BUILTIN 줄 (yes — default firmware / no — download only). 저장하면 cart.json 의 그 칸만 바꾸고 (모르는 칸은 그대로), 편집기에 cart.json 이 열려 있으면 다시 읽고 다시 실행한다. 편집기에서 cart.json 을 직접 고쳐도 된다.

## 틀 (템플릿) — 비슷한 흐름에 나만의 캐릭터 · 스토리

틀 = 새 프로젝트를 만들 때 복사하는 파일 묶음. **규칙(코드)과 내용(캐릭터 · 대사 · 숫자)을 파일로 나눠 두면**,
같은 흐름에서 내용 파일만 바꿔 다른 게임을 만들 수 있다.

| 틀 | 파일 | 내용 |
|---|---|---|
| `collect` 모으기 (내장) | `main.lua` 규칙 · `story.lua` 내용 | 주인공을 움직여 물건을 목표 개수만큼 모은다. 시작 · 엔딩 대화 (`ui.run` + `ui.dialog`, "이름: 대사" 면 이름 꼬리표), 말풍선, 중간 알림, 완료 횟수 저장 |
| `rpg` RPG 킷 (내장) | `rpg.lua` 엔진 · `story.lua` 이야기 · `art.lua` 그림 | 칸 이동 · 방 · 대화 · 문답 · 아이템 · 기술 · 차례 전투 · 자동 저장 / 이어하기. 방 3개 예시 모험 ([10-rpg-kit.md](10-rpg-kit.md)) |
| `blank` 빈 틀 (내장) | `main.lua` | init · update · draw 만 |
| **내 틀** | 저장한 그대로 | File > **Save as template…** 로 지금 프로젝트를 틀로 |

- `story.lua` (모으기 틀): 제목, 주인공(이름 · 그림 · 속도 · 말), 모을 물건(이름 · 그림), 목표 개수, 시작 · 중간 · 엔딩 대사, 안내 줄. **캐릭터 · 스토리만 바꿀 때는 이 파일만.**
- 내 틀은 앱 데이터 폴더에 둔다: macOS `~/Library/Application Support/mono42-studio/templates/<이름>/` (`template.json` + 파일들). `CLAUDE.md` 는 빼고 저장하고 새로 만들 때 다시 쓴다.
- 새로 만들 때 바꾸는 것: 글자 파일 안의 `{{TITLE}}` · `{{ID}}`, `cart.json` 의 `id` · `title` · `template`.
- `story.lua` (RPG 킷): 주인공 · 기술 · 아이템 · 적 · 방 · 사람 / 물건 · 대사 스크립트. 칸 설명과 `g.*` 표는 틀의 `design.md`, 개요는 [10-rpg-kit.md](10-rpg-kit.md).
- 큰 예시: 저장소의 [`games/baram/`](../games/baram/) — 「바람의 펌웨어 수련기」 전체를 RPG 킷으로 옮긴 게임 폴더. Studio 에서 File > Open 으로 연다 (`.mcp.json` · `CLAUDE.md` · `save.m42` 는 git 에 넣지 않는다).

## Studio 에서

| 메뉴 | 하는 일 |
|---|---|
| File > New project… | 제목 · 폴더 이름(영문) · 위치 · 틀을 골라 만든다. 기본 위치 `~/Documents/MONO42`, 기본 틀 = 지금 프로젝트의 틀 |
| File > Open project… | `cart.json` 이 있는 폴더 |
| File > Save (⌘S) | 편집기 파일 저장 + 다시 실행 |
| File > Save copy as… | 지금 파일을 새 폴더로 복사하고 그 폴더를 연다 (메모리 예제를 고쳐 남길 때, `save.m42` 는 빼고) |
| File > Export game… | 지금 게임을 압축 파일 하나 (`<id>-<version>.m42game`) 로 — 아래 「내보내기 · 가져오기」 |
| File > Import game… | `.m42game` 을 고르고 풀 폴더를 고르면 그 아래 새 폴더로 풀어 연다 |
| File > Examples ▸ | 누르면 바로 메모리 프로젝트로 열려 돈다. 예제 게임 (저장소 `games/` 를 앱에 넣어 둠: 바람의 펌웨어 수련기 — 음성 빼고, 버그 잡기 — 터치, 공 굴리기 — 기울기 · 진동, 블록 쌓기 — 떨어지는 블록 퍼즐, 벽돌 깨기 — 판 · 공, 타이머 — 시계 · 포모도로 · 스톱워치 앱, 피아노 — 악기 · 데모 곡, 주크박스 — MIDI 파일 고르기 · 재생) + 내장 틀 셋. 폴더가 없으니 남기려면 Save copy as |
| File > Save as template… | 지금 프로젝트를 내 틀로 |
| (메모리 프로젝트에서 AI 메뉴) | Claude Code 는 폴더에서 일하므로, 예제 · 처음 예시처럼 폴더 없는 프로젝트에서 AI > Claude Code in Studio · Ask · Open in terminal window 를 누르면 먼저 Save copy as 로 폴더에 복사하고 이어서 켠다 (예전에는 회색으로 꺼져 있어 이유를 알 수 없었다) |
| Project > Open design.md | 설계서를 편집기에 |
| AI > Update CLAUDE.md · .mcp.json | 안내 · MCP 설정을 지금 Studio 판으로 다시 씀 (API 가 늘었거나 실행 파일을 옮겼을 때) |
| AI > Claude Code in Studio | Studio 안 터미널(오른쪽 패널 또는 아래 탭)에서 `claude` 를 켠다 (08 문서) |
| AI > Open in terminal window | 터미널 창을 띄워 이 폴더에서 `claude` 를 켠다 |
| AI > Ask Claude Code… | 만들고 싶은 게임(장르 · 스토리 · 캐릭터)을 적으면, 그 글을 첫 요청으로 `claude` 를 켠다 |
| AI > Copy command | `cd "<폴더>" && claude` 를 클립보드에 |
| AI > Terminal app (macOS) | Terminal / iTerm |

- 왼쪽 패널 (baram-can-studio 처럼 구역 제목 글자 · 이름표 · 아이콘이 같은 세로줄): PROJECT 구역 = `NAME` · `FOLDER` (한 줄 — 홈은 `~`, 넘치면 앞 폴더를 `…/` 로 접어 프로젝트 폴더 이름은 늘 보임, 마우스를 올리면 전체 경로) · `TEMPLATE` (만들 때 고른 틀) 표. FILES 구역 = 폴더 구조 (VS Code 탐색기 참조: 가는 꺾쇠 · 들여쓰기 안내선 · 종류별 색 아이콘 — lua 파랑 · json 노랑 · md 청록 · wav 분홍 물결 · 저장 회색). 파일 먼저, 폴더는 뒤에 (처음엔 접힘, 지금 연 파일이 든 폴더는 펼침, 오른쪽에 파일 수). 편집기로 못 여는 파일은 흐리게, 고른 파일은 패널 폭 전체를 칠함. 왼쪽 패널 전체가 위아래로 스크롤 (오른쪽 시뮬레이터 패널도 — 크게 하면 STATS 가 아래로 넘친다).
- **파일 감시**: 0.5초마다 폴더를 훑는다 (숨은 파일 빼고, 깊이 4 · 500개까지). `.lua` · `cart.json` 이 바뀌면 콘솔에 `↻ 바뀜: …` 을 남기고 다시 실행. 편집기에 연 파일이 바뀌면 다시 읽는다 — 편집기에 저장 안 한 것이 있으면 덮지 않고 경고.
- F5 는 저장 안 한 편집기 내용으로 돌린다 (파일은 그대로).
- 지난 프로젝트를 다음에 다시 연다. 프로젝트가 없으면 메모리 예시(모으기 틀).
- 개발용: `MONO42_PROJECT=DIR` 이면 그 프로젝트로 시작.

## 터미널에서 Claude Code (`terminal.rs`)

| OS | 방법 |
|---|---|
| macOS | 임시 폴더에 실행 스크립트(`.command`)를 쓰고 `open -a Terminal` (또는 iTerm) |
| Windows | Windows Terminal(`wt -d <폴더> pwsh …`), 없으면 새 PowerShell 창. PowerShell 7(`pwsh`)이 PATH 에 있으면 그것, 없으면 Windows PowerShell 5.1(`powershell`) — **아직 실제 Windows 에서 확인 안 함** |
| Linux | `$TERMINAL` (있으면, `-e`) → x-terminal-emulator → gnome-terminal · konsole · xfce4-terminal · mate-terminal · tilix · terminator · lxterminal · kitty · alacritty · wezterm · foot · ghostty → xterm. PATH 에 있는 첫 것 (`terminal::LINUX_TERMS`) — **확인 안 함** |

- 스크립트: 폴더로 이동 → `claude` 찾기 (GUI 앱은 PATH 가 짧아 사용자 셸에 묻고, 없으면 `~/.local/bin/claude`) → 실행 → 끝나면 셸이 남는다. 못 찾으면 설치 주소를 보인다.
- 첫 요청은 파일로 넘긴다 (따옴표 · 줄바꿈 · 한글이 셸 인용에 걸리지 않게). 시험이 가짜 `claude` 로 폴더 · 인자를 확인한다.
- 켜기 전에 편집기를 저장하고, `.mcp.json` 이 없으면 만든다 (예전 프로젝트).
- 메모리 예시(폴더 없음)에서는 꺼져 있다.
- 다음 (큰 작업): Studio 안 터미널 패널 (PTY + 터미널 해석 + egui 그리기, 한글 IME 확인과 같이).

## 내보내기 · 가져오기 (`gamefile.rs`)

게임 하나를 **파일 하나** 로 주고받는다. 확장자 `.m42game`, 속은 보통 zip (Deflate) 이라 압축 프로그램으로도 열린다.

- 담는 것: `cart.json` 과 게임 파일 전부 (lua · 그림 · design.md · 표지 …), 안에서는 `<id>/<경로>` (풀면 폴더 하나).
- 빼는 것: 자동으로 만드는 `CLAUDE.md` · `.mcp.json`, 숨은 파일 (`.` 으로 시작), 플레이 기록 `save.m42` (명령줄 `--with-save` 로만 담음).
- 이름: 기본 `<id>-<version>.m42game` (예: `cube-0.1.0.m42game`). 메모리 프로젝트 (예제) 도 내보낼 수 있다. 고치던 글은 먼저 저장해 담는다. 다 만든 뒤 임시 파일 → 이름 바꾸기로 써서 반쪽 파일이 남지 않는다.
- 가져오기: 고른 부모 폴더 아래 `<id>` 폴더로 푼다. 이미 있으면 `<id>-2`, `-3` … (덮어쓰지 않음). 안이 한 폴더 아래면 그 폴더를 벗기고, `cart.json` 이 없거나 읽히지 않으면 거절. 푼 뒤 `CLAUDE.md` · `.mcp.json` 은 이 Studio 판으로 새로 쓰고 연다.
- 검사: 경로 `..` · 절대 경로는 거절 (폴더 밖으로 못 씀), 파일 2000 개 · 푼 크기 256 MB 까지 (적힌 크기를 믿지 않고 읽으며 셈).

```sh
mono42-studio export DIR [OUT.m42game] [--with-save]   # OUT 이 없으면 지금 폴더에 <id>-<version>.m42game
mono42-studio import FILE.m42game [PARENT_DIR]         # PARENT 가 없으면 지금 폴더
```

예: cube (파일 8 개 102 KB) → 37 KB.

![](images/file-menu-export.png)

## 창 없이: `new` · `run`

```sh
mono42-studio new DIR [--template collect|rpg|blank|<내 틀>] [--title "별 줍는 로봇"]
mono42-studio run DIR [--frames 120] [--press "0-40:right,60:a"] [--png shot.png] [--scale 2]
```

- `run` 출력: 게임 기록(`log` · `print`), `-- N frames, lua heap peak …, ops/frame avg … max …`, 오류면 `-- ERROR` + 파일:줄 · 스택.
- 끝 상태: 0 정상, 1 게임 오류, 2 명령 오류 (없는 폴더 · 잘못된 `--press` 등).
- `--press`: `프레임:버튼` 또는 `시작-끝:버튼` (끝 포함), 쉼표로 여럿, `+` 로 동시에. 프레임은 0부터.
- 같은 입력이면 늘 같은 결과 (난수 씨앗 고정) → Claude 가 고친 뒤 같은 입력으로 다시 확인할 수 있다.
- MCP `sim.run` · `sim.screenshot` (로드맵 4단계)이 생기기 전 단계. `CLAUDE.md` 의 시험 명령이 이것이다 (실행 파일 절대 경로가 들어감).

## Claude Code 로 만들기 (지금 되는 흐름)

1. Studio: File > New project… (틀: 모으기 또는 빈 틀)
2. AI > **Ask Claude Code…** 에 "우주 고양이가 생선을 모으는 게임. 엔딩은 …" 을 적고 Open in terminal
   (또는 Open Claude Code in terminal 로 켜서 거기에 말한다)
3. 처음이면 Claude Code 가 MCP 서버(mono42)를 쓸지 묻는다 → 승인
4. Claude 는 `CLAUDE.md` 를 따라 `design.md` → `story.lua` (필요하면 `main.lua`) → MCP `sim_run` 으로 시험 · 화면 확인 (MCP 가 없으면 `run` 명령 + PNG)
5. 저장할 때마다 Studio 시뮬레이터가 다시 실행 → 사람이 플레이

`CLAUDE.md` 내용: 기기 · 화면 · 색, 일하는 순서(설계서 먼저, 데이터 파일 우선), 시험 명령, Lua API 표 전체, 한도, 글 · 대사 요령, 파일 표.
API 표는 시험(`claude_md_lists_every_api_function`)이 런타임 API 목록과 맞는지 본다 — 런타임에 함수를 더하면 `crates/app/assets/project/CLAUDE.md` 도 고쳐야 시험이 통과한다.

## 런타임 `require`

- `require("story")` → `story.lua`, `require("data.items")` → `data/items.lua`. 이름은 영문 · 숫자 · `_`, `.` 은 폴더. `..` 등은 거부.
- 처음 한 번만 실행하고 돌려준 값을 기억한다 (nil 이면 true). 서로 require 하면 `require loop` 오류.
- 파일은 호스트가 준다: `m42_vm_set_reader(fn, ctx)`. 시뮬레이터는 프로젝트의 `*.lua` 전부를 메모리로 (`Vm::set_files`), 기기는 SD 카트 폴더에서 읽게 된다 (04 문서).

## 코드

| 파일 | 내용 |
|---|---|
| `crates/app/src/project.rs` | `Cart` · `Template` · `Project` (열기 · 만들기 · 파일 · 감시 상태 · 틀 저장), `CLAUDE.md` 만들기 |
| `crates/app/src/cli.rs` | `new` · `run`, `--press` 읽기, PNG 쓰기, `load_project` (앱과 같이 씀) |
| `crates/app/assets/templates/` | 내장 틀 (`collect` · `rpg` · `blank`) |
| `crates/app/assets/project/CLAUDE.md` | `CLAUDE.md` 원본 |
| `runtime/src/m42_lua.c` | `require` · `m42_vm_set_reader` |

## 게임 저장 (`save.m42`)

| 어디서 | 저장 |
|---|---|
| Studio 시뮬레이터 | 프로젝트 폴더의 `save.m42` 에서 이어 하고, 바뀌면 거기에 쓴다 (1초에 한 번까지, F5 · 프로젝트 바꾸기 · 끝내기 때 남은 것). PROJECT 목록에 보이고 편집기로 열어 고칠 수 있다 |
| Run > **Clear save data** | `save.m42` 를 지우고 처음부터 (새 게임) |
| `run` 명령 · MCP `sim_run` · `sim_explore` | **늘 빈 저장**, 파일을 쓰지 않는다 (같은 입력 → 같은 결과) |
| 기기 | SD 게임: SD `/games/<폴더>/save.m42`. 내장 게임: 플래시 lfs `save/<id>.m42` (머리 12 B — magic "M4SV" · 길이 · crc, 뒤에 내용. 펌웨어 5e1df64, 2026-12-19) |

- 내장 `collect` 틀은 다 모은 횟수를 `clears` 로 저장해 엔딩에 "N번째 완료" 를 보인다.
- 자세한 흐름은 [09-game-lifecycle.md](09-game-lifecycle.md).
