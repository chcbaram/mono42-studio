# MONO42 Studio 문서

MONO42(RP2350B 휴대용 게임기, 4.2″ RLCD 400×300 1비트)용 게임을 만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 관리하는 데스크톱 앱.

| 문서 | 내용 |
|---|---|
| [00-handoff.md](00-handoff.md) | 기획 결정 · 설계 초안 · 미결정 사항 · 로드맵 · **진행 기록** (세션 사이 전달용, 가장 최신) |
| [01-structure.md](01-structure.md) | 저장소 구조, 크레이트 · 폴더 역할, 빌드 · 실행 · 시험 방법 |
| [02-runtime.md](02-runtime.md) | 게임 런타임 (C + Lua 5.4): 계층, 파일, **Lua API (지금 되는 것)**, 한도 · 안전장치, 기기 설정 |
| [03-studio.md](03-studio.md) | Studio 앱: 화면 배치, 시뮬레이터 · 본체 모양 · 입력, 단축키, 개발용 캡처, 앱 아이콘 |
| [04-device.md](04-device.md) | 기기 쪽 구조 (안): 펌웨어 구조, 런처 + 앱, 런타임이 들어가는 자리, 맞출 것 |
| [05-fonts.md](05-fonts.md) | 글꼴: 내장 글꼴, Lua 에서 쓰기 (배율 · 테두리 · 줄바꿈), `.m42f` 형식, 변환 명령 · 부분 집합 |
| [06-projects.md](06-projects.md) | 프로젝트 폴더 · 틀(템플릿) · 파일 감시 · 창 없이 시험(`run`) · Claude Code 로 만들기 |
| [07-mcp.md](07-mcp.md) | MCP 서버: Claude Code 연결 (`.mcp.json`), 도구 `sim_run` (화면 그림) · `sim_explore` (무작위 시험) 등, 예산 경고 |
| [08-terminal.md](08-terminal.md) | Studio 안 터미널: Claude Code 를 TERMINAL 탭에서, 키 · 한글 IME · 복사 · 붙여넣기, 구조 |

## 지금 상태 (2026-12-06)

| 로드맵 | 상태 |
|---|---|
| 9절 1번 워크스페이스 | 완료 |
| 9절 2번 Studio 뼈대 (테마 · 메뉴 · 상태 줄 · 3단 배치) | 완료 + 시뮬레이터 본체 모양 · 앱 아이콘 |
| 9절 3번 PC 쪽 런타임 (C + Lua) · 시뮬레이터 | 완료 — 편집기의 `main.lua` 가 시뮬레이터에서 돈다 |
| 회색 디더 · 글꼴 | 완료 — `gray(n)` 17단계, Galmuri 9 · 11 + `.m42f` 변환기 |
| AI 제작 1단계: 프로젝트 폴더 · 틀 · 파일 감시 · `CLAUDE.md` · `run` | 완료 — Claude Code 가 폴더에서 고치면 시뮬레이터에 바로 |
| AI 제작 2단계: MCP 서버 | 완료 — Claude Code 가 직접 돌려 보고 화면을 본다 |
| 9절 4번 API v1 · RPG 킷 데이터 형식 문서 | 다음 (00-handoff 6절 6~8번을 먼저 정한다) |
| 9절 5번 한글 IME 확인 | Studio 안 터미널에 IME 연결 (08 문서). 실제 타이핑 확인은 사용자 |
| 기기 | PCB 아트웍 중. 런타임은 arm 컴파일만 확인 (`tools/arm-check.sh`) |
