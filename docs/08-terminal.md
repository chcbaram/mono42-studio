# 08. Studio 안 터미널

프로젝트 폴더에서 Claude Code 를 켜는 Studio 안 터미널 (VS Code 의 Claude Code 처럼 Studio 를 떠나지 않고).

**자리** (View > Terminal position, 저장됨):

| 자리 | 모양 |
|---|---|
| **Right (기본)** | 창 가장 오른쪽 패널 (VS Code 의 Claude Code 자리). 시뮬레이터는 그 왼쪽. View > Terminal 로 보이기 · 숨기기. 기본 폭 560, 끌어서 조절 |
| Bottom | 아래 패널의 CONSOLE · TERMINAL 탭 |

제목 막대는 다른 패널과 같은 구역 제목 (`TERMINAL`), 막대 오른쪽에 폴더 · 창 제목 · 상태(`● 실행 중` / `끝남`) · `Start Claude Code` / `Restart` · `Stop`.
편집기 · 시뮬레이터를 보면서 Claude 에게 말하고, Claude 가 파일을 고치면 시뮬레이터가 바로 다시 돈다.

## 쓰기

| 어디서 | 하는 일 |
|---|---|
| AI > **Claude Code in Studio** | 터미널(오른쪽 패널 또는 아래 탭)을 열고 Claude Code 를 켠다 |
| AI > Ask Claude Code… > **Open in Studio** | 적은 게임 설명을 첫 요청으로 켠다 (Open in terminal window 는 바깥 창) |
| TERMINAL 제목 막대 | `Start Claude Code` / `Restart` · `Stop`, 폴더 이름 · 창 제목 · 상태 |

- **터미널을 누르면 키보드를 잡는다** (커서가 꽉 찬 네모). 바깥을 누르면 놓는다 (속이 빈 네모). 잡고 있는 동안 게임 키 · 편집기는 키를 받지 않는다.
- Claude Code 가 끝나면 셸이 남는다. 상태가 `끝남` 이면 Restart.
- 아래 자리일 때 CONSOLE · TERMINAL 탭마다 패널 높이를 따로 기억한다 (터미널은 기본 380).
- 터미널 영역을 눌렀는데 글자가 안 들어가던 문제를 고쳤다: 키보드 초점을 준 id 와 실제 위젯 id 가 달라서 egui 가 다음 프레임에 초점을 풀었다. 이제 터미널 영역을 그 id 로 등록한다 (`ui.interact(rect, id, …)`).
- 켜기 전에 편집기를 저장하고, `.mcp.json` 이 없으면 만든다 → MCP 도구가 붙는다 (07 문서).

### 키

| 키 | 보내는 것 |
|---|---|
| 글자 · 한글 | 그대로 (UTF-8) |
| Enter / Shift·Option+Enter | `\r` / `ESC \r` (Claude Code 에서 줄바꿈 넣기) |
| 방향키 · Home · End · PageUp/Down · Delete | xterm 순서열 (프로그램이 application cursor 모드면 `ESC O A`) |
| Ctrl+글자 | 제어 문자 (Ctrl+C = `^C`) |
| ⌘C (macOS) | 고른 글자 복사 (마우스로 끌어 고른다) |
| Ctrl+C (Windows · Linux) | 고른 게 있으면 복사, 없으면 `^C` |
| ⌘V / Ctrl+V | 붙여넣기 (프로그램이 원하면 bracketed paste) |
| ⌘V (macOS) · Ctrl+V (Windows · Linux), **클립보드에 그림만 있을 때** | Claude Code 의 그림 붙여넣기 키를 보낸다: macOS · Linux `^V`, Windows `ESC v` (Alt+V). Claude Code 가 클립보드에서 그림을 직접 읽어 `[Image #N]` 으로 붙인다 |
| Ctrl+V (macOS) | 그대로 `^V` (Claude Code 의 그림 붙여넣기) |
| 휠 | 스크롤 기록 (5000 줄). 입력하면 맨 아래로 |

### 그림 · 파일

- **그림 붙여넣기:** 터미널로는 그림 데이터를 보낼 수 없다. 그래서 egui 가 "그림 붙여넣기"(`Event::PasteImage`: 클립보드에 글자 없이 그림만)를 주면 Claude Code 의 그림 붙여넣기 키를 대신 보낸다. 키는 code.claude.com 의 interactive-mode 문서 기준 (macOS · Linux Ctrl+V, Windows Alt+V). Windows · Linux 에서는 egui 가 Ctrl+V 를 붙여넣기로 바꿔 버려서 키가 그대로 가지 않기 때문.
- **파일 끌어 놓기:** 터미널 위에 끌고 오면 테두리 · 안내가 뜨고, 놓으면 경로를 입력한다 (여럿이면 빈칸으로, 끝에 빈칸 하나). macOS · Linux 는 터미널 앱처럼 특수 문자 앞에 `\`, Windows 는 `"…"`. 붙여넣기와 같은 길 (bracketed paste). Claude Code 에 그림 경로를 주면 그 그림을 본다.
- 확인: 그림 붙여넣기는 사용자가 macOS 에서 확인했다 (2026-12-06). 끌어 놓기로 경로를 넣을 때 Claude Code 가 바로 `[Image #N]` 으로 바꾸는지는 문서에 없다.

### 한글 입력 (IME)

- 터미널이 키보드를 잡으면 egui 에 IME 를 켜 달라고 한다 (`IMEPurpose::Terminal`, 후보 창은 커서 옆).
- **조합 중인 글자**는 커서 자리에 밑줄로 보이고 아직 보내지 않는다. **확정되면** 보낸다 (macOS 는 조합 중 키가 앱에 오지 않는다 — egui-winit).
- 00-handoff 9절 5번 "한글 IME 확인" 과 같은 일. **사용자가 실제 타이핑으로 확인했다** (2026-12-06, macOS).

## 구조 (`crates/app/src/term.rs`)

```
Studio ──(portable-pty: macOS·Linux pty / Windows ConPTY)──► /bin/bash 스크립트 (claude 찾기 → 실행 → 셸)
   ▲                                                            │
   │  읽는 스레드: 출력 → vt100 해석 (화면 격자 · 색 · 넓은 글자 · 스크롤 기록) → 화면 깨우기
   │             프로그램의 물음에 답함 → PTY 로
   └─ egui 그리기 · 키 / IME / 붙여넣기 → PTY 로
```

| 부분 | 내용 |
|---|---|
| 프로그램 | 바깥 창과 같은 스크립트 (`terminal::pty_command`). Windows 는 `pwsh` (없으면 `powershell`) `-NoExit -Command claude`. `TERM=xterm-256color`, `COLORTERM=truecolor`, LANG 에 UTF-8 이 없으면 `en_US.UTF-8` |
| 크기 | 패널 크기 ÷ 글자 칸 → 바뀌면 PTY · 해석기 크기를 같이 바꾼다 |
| 그리기 | 바탕 · 고르기 → 글자 (같은 색 좁은 글자는 이어서 한 번, 넓은 글자는 두 칸 가운데) → 커서 / 조합 글자. 글꼴은 BaramCanMono (D2Coding 기반, 한글 = 영문 2칸) |
| 상자 선 | `─│┌┐└┘├┤┬┴┼` 와 둥근 `╭╮╰╯`, 겹선은 글꼴 대신 선으로 (줄 사이가 끊기지 않게) |
| 색 | 기본 글자 #d4d4d4 · 바탕 #181818, ANSI 16색 (VS Code 와 비슷), 256색, truecolor, 굵게 = 밝은 색, 흐리게, 뒤집기, 밑줄 |
| 물음에 답하기 | 커서 위치 (`CSI 6n`), 상태 (`CSI 5n`), 장치 속성 (`CSI c` · `CSI > c`), 글자 · 바탕색 (`OSC 10/11 ;?`) |
| 끝 | 탭을 닫거나 Restart · Stop · Studio 종료 때 프로그램을 끝낸다 |

개발용: `MONO42_TERM_POS=bottom|right` 로 자리, `MONO42_TERM_START=1` 이면 Studio 가 켜질 때 터미널을 켠다, `MONO42_TERM_CMD="..."` 이면 claude 대신 그 명령 (`bash -c`).

## 시리얼 (DEVICE CLI 탭)

같은 `Term` 이 셸 대신 시리얼 포트도 받는다 (`Term::open_serial`, 115200, 읽기 50 ms 마다 시간 넘김은 끝이 아님). 기기 CLI 는 줄바꿈을 LF 로만 보내서 읽는 쪽이 CR 을 붙인다. 아래 패널 DEVICE CLI 탭이 쓴다 — [14-device-update.md](14-device-update.md).

## 시험

| 시험 | 내용 |
|---|---|
| `term::tests::pty_hangul_and_input` | 실제 PTY: 빨간 "한글" 출력이 두 칸 넓은 글자 · 색으로 들어오는지, "안녕" 입력이 프로그램에 가는지, 끝나면 `exited` |
| `term::tests::answers_queries` | 커서 위치 · 장치 속성 · 배경색 물음에 답 |
| `term::tests::keys` · `colors` | 키 → 바이트, 256색 표 |

화면 확인: 색 · 256색 · truecolor · 뒤집기 · 한글 · 상자 선, 그리고 **실제 Claude Code 첫 화면** (폴더 신뢰 묻기)이 패널에 제대로 그려지는 것을 캡처로 봤다.

## 아직

- 긴 대화에서의 속도
- Windows ConPTY · Linux 는 코드만 (실기 확인 전)
- 마우스 보고 (프로그램이 마우스를 원할 때), 글자 크기 따로, 탭 여러 개
- 링크 누르기 (OSC 8 / URL)
