# 07. MCP 서버 (AI 제작 2단계)

Claude Code 가 MONO42 게임을 **직접 돌려 보고 화면을 보게** 하는 도구 모음. Model Context Protocol, stdio.

```
Claude Code ──(stdio JSON-RPC)──► mono42-studio mcp ──► 런타임 (창 없이, 같은 C + Lua)
     │                                   └─ sim_run 결과: 기록 · 오류 · 통계 + 화면 PNG
     └─ 파일 고치기 (Claude Code 의 파일 도구) ──► 프로젝트 폴더 ──(파일 감시)──► Studio 창 시뮬레이터
```

- 서버는 **Claude Code 가 켜는 별도 프로세스**다. Studio 창이 꺼져 있어도 도구가 돈다.
- 파일 읽기 · 쓰기 도구는 두지 않았다 (00-handoff 5.5절 초안의 `project.read/write`). Claude Code 에 이미 있고, Studio 는 파일 감시로 따라오기 때문.
- 구독 안에서 쓴다 (API 키 필요 없음). `ANTHROPIC_API_KEY` 가 있으면 API 과금이 될 수 있어 Studio 설정 창에서 경고한다.

## 연결

| 방법 | 어떻게 |
|---|---|
| **프로젝트마다 (기본)** | 새 프로젝트를 만들면 `.mcp.json` 이 같이 생긴다. 그 폴더에서 `claude` 를 켜면 처음에 쓸지 묻는다 → 승인 |
| 모든 폴더에서 | `claude mcp add --scope user mono42 -- "<mono42-studio 경로>" mcp` (AI > MCP server settings 에서 복사) |
| 다시 쓰기 | AI > Update CLAUDE.md · .mcp.json (실행 파일을 옮겼을 때 — `.mcp.json` 에 절대 경로가 들어 있다) |

`.mcp.json`:

```json
{ "mcpServers": { "mono42": { "type": "stdio", "command": "/…/mono42-studio", "args": ["mcp"] } } }
```

확인: 프로젝트 폴더에서 `claude mcp list` → `mono42: … mcp` (승인 전에는 `Pending approval`).

## 도구

| 도구 | 인자 | 돌려주는 것 |
|---|---|---|
| `sim_run` | `project` (기본 지금 폴더), `frames` (기본 120, 최대 3600), `press`, `shots` (프레임 번호, 최대 4), `scale` (1~3, 기본 2), `profile` (`all` · `N` · `시작-끝`) | 게임 기록 (끝 80줄), `-- N frames, lua heap peak …, ops/frame …`, `-- device est …` (기기 프레임 시간 어림, 12 문서 — 프레임마다 자세히는 명령 `run --trace MS`), 예산 경고, `profile` 이면 무거운 함수 20 · 줄 12 (`-- profile:` 줄들, 12 문서 「프로파일러」), 오류(파일:줄 + 스택), **화면 그림** (shots 마다, 없으면 마지막 프레임). 게임 오류면 `isError` |
| `sim_explore` | `project`, `runs` (기본 8, 최대 32), `frames` (기본 900 = 30초), `seed` (기본 1) | 오류가 나면: 몇 번째 · 몇 프레임, 오류, **재현 입력** (`sim_run` 에 그대로 넣는 `frames` · `press`), 그때 화면. 없으면: 메모리 · 명령 최대, 나온 기록 줄 종류 (어디까지 갔는지) |
| `api_reference` | — | Lua API 표 · 색 · 한도 · 글 요령 (`CLAUDE.md` 와 같은 내용) |
| `template_list` | — | 틀 이름 · 설명 · 파일 |
| `project_new` | `dir`, `title`, `template` (기본 collect) | 만든 폴더 · 파일 |

`press` 형식: `프레임:버튼` 또는 `시작-끝:버튼` (끝 포함), 쉼표로 여럿, `+` 로 동시에. 프레임은 0부터. 버튼 `up down left right a b start select`.

### Studio 창과 이어지는 도구 (`studio_*`)

사람이 보고 있는 **Studio 창의 시뮬레이터**를 보고 조작한다. Studio 가 켜져 있어야 한다 (꺼져 있으면 "Studio 가 켜져 있지 않다" 도구 오류).

| 도구 | 인자 | 하는 일 |
|---|---|---|
| `studio_status` | — | 연 프로젝트 · 편집기 파일(저장 안 함 여부) · 시뮬레이터 (running / paused / error / stopped, 프레임, 메모리, 오류) |
| `studio_screen` | `scale` | 창에 지금 보이는 화면 그림 — 사람이 "이 화면 이상해" 할 때 같은 것을 본다 |
| `studio_press` | `press`, `frames` (기본 30, 최대 900), `scale` | 창의 게임을 **지금 상태에서 이어서** 버튼을 누르며 바로 돌린다 (실시간 아님). 새 기록 줄 · 오류 · 그 뒤 화면. 프레임 번호는 지금부터 0 |
| `studio_console` | `lines` (기본 50) | 콘솔 마지막 줄들 (게임 기록 · 오류 · 파일 바뀜 알림) |
| `studio_open` | `project` | 창에서 그 프로젝트를 연다 (Claude 가 만든 프로젝트를 사람에게 보여 줄 때) |
| `studio_reload` | — | 창의 게임을 처음부터 다시 |

`sim_run` 과 다른 점: `sim_run` 은 새로 불러 처음부터 (같은 입력 = 같은 결과, **저장도 빈 것에서 · 파일은 쓰지 않음**), `studio_*` 는 사람이 하던 그 상태 그대로 (저장도 프로젝트의 `save.m42`).

연결 방식 (`crates/app/src/link.rs`):

```
Studio 창 ── 켜질 때 127.0.0.1:빈 포트 열기 ──► studio-link.json {port, token, pid} (앱 데이터 폴더, 권한 0600)
MCP 프로세스 ── 파일 읽기 → 접속 → 한 줄 JSON {"token","cmd","args"} ──► Studio (UI 스레드에서 처리) ──► 한 줄 JSON 응답
```

- 내 컴퓨터 안(127.0.0.1)에서만 열리고, 파일의 token 이 맞아야 받는다. Studio 를 닫으면 파일을 지운다.
- Studio 를 둘 켜면 나중에 켠 것과 이어진다.
- 응답 30초 제한 (창이 멈춰 있을 때).

### sim_explore 의 무작위 입력

사람이 할 법한 입력을 흉내 낸다: 방향 하나를 3~32 프레임 누르기가 반, 방향 + A, A · B · START 짧게 누르기, 가만히. 버튼 사이에 1~4 프레임 떼어 `btnp` 가 다시 잡히게 한다.
씨앗이 같으면 같은 입력이라 결과도 같다 (런타임 난수도 불러올 때마다 같은 씨앗).

### 기기 예산 경고 (추정)

| 항목 | 문턱 | 근거 |
|---|---|---|
| Lua 메모리 최고 | 한도(1 MB)의 75% | 기기 Lua 힙과 같은 한도 |
| 플레이 중 Lua 메모리 최고 (참고) | 160 KB (`HEAP_FAST`) | 기기 내장 SRAM 에 드는 힙 (12 문서 「PSRAM 힙」, 기기처럼 지역 변수 이름 몫을 뺀 값). 넘으면 PSRAM 을 같이 써서 Lua 가 조금 느려진다 (CUBE 230 KB 에서 약 1.2 배) — device est 가 프레임마다 힙으로 반영 |
| 프레임당 Lua 명령 평균 | 25,000 (`OPS_BUDGET`) | 27 fps 를 지키는 **보수적** 예산 (12 문서 「예산」): 명령 하나 0.7 µs (Pico 2 실측 중 가장 느린 값) · Lua 는 한 프레임 37 ms 의 절반 아래 (17 ms). 경고에 기기 추정 ms 를 붙인다 |
| 가장 무거운 한 프레임 | 40,000 (`OPS_PEAK`) | 약 28 ms — 그 프레임도 37 ms 안에 |

## 한도 (응답 크기 · 사용량)

| | 값 |
|---|---|
| 프레임 | 한 번에 3600 (2분) |
| 화면 그림 | 한 번에 4장, 800×600 흑백 PNG 한 장 약 10 KB |
| 무작위 시험 | 32 번 |
| 기록 | 끝 80 줄 (`sim_explore` 는 다른 줄 80 가지) |

## 코드

| 파일 | 내용 |
|---|---|
| `crates/mcp/src/lib.rs` | 프로토콜: JSON-RPC 2.0 줄 단위, `initialize` (판 2025-06-18 · 2025-03-26 · 2024-11-05) · `ping` · `tools/list` · `tools/call`, 알림 무시, 그림은 base64. `Handler` 트레이트. 시험 3개 |
| `crates/app/src/mcp_tools.rs` | 도구 5개 구현, 무작위 입력 · 재현 문자열. 시험 5개 (그림 2장, 오류 찾고 재현 입력으로 같은 오류, 잘못된 인자) |
| `crates/app/src/cli.rs` | `run_project` · `RunReport` · `encode_png` — `run` 명령과 같이 쓴다 |
| `crates/app/src/project.rs` | `.mcp.json` · `api_reference` |
| `crates/app/src/link.rs` | Studio 창 ↔ MCP 프로세스 연결 (서버 · 클라이언트). 시험: 왕복 · token 거부 · 파일 권한 · 닫으면 지움 |
| `crates/app/src/app.rs` `handle_link` | Studio 쪽 요청 처리 (status · screen · console · press · open · reload) |

stdout 에는 JSON-RPC 만 쓴다 (런타임 기록은 결과 안에). 수동 시험:

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"sim_run","arguments":{"frames":60}}}' \
  | mono42-studio mcp
```

## 다음

- `assets_check` (스프라이트 크기 · 글자 수 · 대사 한 줄 폭), `device_push_run` (기기 USB, 5.6절 프로토콜 뒤)
- 기기 실측으로 `OPS_BUDGET` 바꾸기
