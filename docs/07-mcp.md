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
| 다시 쓰기 | Project > Update CLAUDE.md · .mcp.json (실행 파일을 옮겼을 때 — `.mcp.json` 에 절대 경로가 들어 있다) |

`.mcp.json`:

```json
{ "mcpServers": { "mono42": { "type": "stdio", "command": "/…/mono42-studio", "args": ["mcp"] } } }
```

확인: 프로젝트 폴더에서 `claude mcp list` → `mono42: … mcp` (승인 전에는 `Pending approval`).

## 도구

| 도구 | 인자 | 돌려주는 것 |
|---|---|---|
| `sim_run` | `project` (기본 지금 폴더), `frames` (기본 120, 최대 3600), `press`, `shots` (프레임 번호, 최대 4), `scale` (1~3, 기본 2) | 게임 기록 (끝 80줄), `-- N frames, lua heap peak …, ops/frame …`, 예산 경고, 오류(파일:줄 + 스택), **화면 그림** (shots 마다, 없으면 마지막 프레임). 게임 오류면 `isError` |
| `sim_explore` | `project`, `runs` (기본 8, 최대 32), `frames` (기본 900 = 30초), `seed` (기본 1) | 오류가 나면: 몇 번째 · 몇 프레임, 오류, **재현 입력** (`sim_run` 에 그대로 넣는 `frames` · `press`), 그때 화면. 없으면: 메모리 · 명령 최대, 나온 기록 줄 종류 (어디까지 갔는지) |
| `api_reference` | — | Lua API 표 · 색 · 한도 · 글 요령 (`CLAUDE.md` 와 같은 내용) |
| `template_list` | — | 틀 이름 · 설명 · 파일 |
| `project_new` | `dir`, `title`, `template` (기본 collect) | 만든 폴더 · 파일 |

`press` 형식: `프레임:버튼` 또는 `시작-끝:버튼` (끝 포함), 쉼표로 여럿, `+` 로 동시에. 프레임은 0부터. 버튼 `up down left right a b start select`.

### sim_explore 의 무작위 입력

사람이 할 법한 입력을 흉내 낸다: 방향 하나를 3~32 프레임 누르기가 반, 방향 + A, A · B · START 짧게 누르기, 가만히. 버튼 사이에 1~4 프레임 떼어 `btnp` 가 다시 잡히게 한다.
씨앗이 같으면 같은 입력이라 결과도 같다 (런타임 난수도 불러올 때마다 같은 씨앗).

### 기기 예산 경고 (추정)

| 항목 | 문턱 | 근거 |
|---|---|---|
| Lua 메모리 최고 | 한도(256 KB)의 75% | 기기 Lua 힙과 같은 한도 |
| 프레임당 Lua 명령 최대 | 150,000 (`OPS_BUDGET`) | **가정값**. 150 MHz M33 에서 30 fps 한 프레임에 Lua 가 쓸 만한 양. 기기가 나오면 실측으로 바꾼다 |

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

stdout 에는 JSON-RPC 만 쓴다 (런타임 기록은 결과 안에). 수동 시험:

```sh
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"sim_run","arguments":{"frames":60}}}' \
  | mono42-studio mcp
```

## 다음

- **Studio 창과 이어지는 도구** (`studio_*`): 지금 창의 시뮬레이터 화면 보기, 창에서 입력 넣기, 콘솔 읽기 — Studio 가 로컬 소켓을 열고 MCP 프로세스가 전달하는 방식
- `assets_check` (스프라이트 크기 · 글자 수 · 대사 한 줄 폭), `device_push_run` (기기 USB, 5.6절 프로토콜 뒤)
- 기기 실측으로 `OPS_BUDGET` 바꾸기
