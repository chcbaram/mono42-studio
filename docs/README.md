# MONO42 Studio 문서

MONO42(RP2350B 휴대용 게임기, 4.2″ RLCD 400×300 1비트)용 게임을 만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 관리하는 데스크톱 앱.

![MONO42 전체 구조](images/overview.svg)

게임은 Lua 로 만든다. 주요 기능 (전체 표는 [02-runtime.md](02-runtime.md) "Lua API"):

![MONO42 Lua API 한눈에](images/api-overview.svg)

처음이면 [09-game-lifecycle.md](09-game-lifecycle.md) 부터: 게임이 어떤 파일로 저장되고 어떻게 실행되는지 그림으로 설명한다.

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
| [09-game-lifecycle.md](09-game-lifecycle.md) | **그림으로 보는 구조**: 전체 블록도, 게임 파일 (`save.m42` 포함), 런타임 계층, 실행 과정 (불러오기 → 프레임 반복 → 끝내기) |
| [10-rpg-kit.md](10-rpg-kit.md) | **RPG 킷**: 무엇인가 (엔진 `rpg.lua` + 이야기 `story.lua` + 그림 `art.lua`), 예시 모험, 흐름, 데이터 형식, 기존 `story.py` 와 견주기, 「바람의 펌웨어 수련기」 전체 옮김 (`games/baram/`), 한도 |
| [11-playdate.md](11-playdate.md) | **Playdate 게임 옮기기**: 다른 점, 순서 (`tools/pd2m42.py` · 호환 층 `playdate.lua`), 조사한 후보 · 라이선스, 1-Bit Fantasy 시험 결과 (호환 층 대응표 · 힙 590 KB) |
| [12-device-speed.md](12-device-speed.md) | **기기 속도 실측** (Pico 2): hook → 타이머, 그리기 바이트 단위, 스프라이트 비트 평면, C `poly` 전후, SRAM 실행 · 오버클럭, 메모리 배치 (SRAM 먼저 · PSRAM), `OPS_BUDGET` 근거 (`tools/pico-bench/`) |
| [14-device-update.md](14-device-update.md) | **기기 업데이트 · 기기 CLI**: Device ▸ Device update… (펌웨어 · 글꼴 자산을 USB 로, 64 KB 블록 견주기), `mono42-studio device` 명령, 글꼴 자산 M42A 만들기 (`mono42-studio asset`), 기기 연결 · Device games (게임 넣기 · 지우기 · 저장), 패킷 프로토콜 (`crates/proto`), 아래 패널 DEVICE CLI 탭 |
| [15-net.md](15-net.md) | **기기 둘이 같이 하기 `net`**: Lua 함수, 지킬 것, 어긋남 맞추기, 시뮬레이터 두 개 (`run --link` · 두 번째 창), 시험 결과 |
| [13-cover.md](13-cover.md) | **게임 표지**: 카트의 `cover.pbm` (PBM P4 200×150 1비트, cart.json `cover`), ai-img 로 생성 → `tools/png2cover.py` |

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
| 9절 5번 한글 IME 확인 | 완료 — 편집기 · 터미널에서 사용자가 확인 (2026-12-06) |
| 게임 저장 `save.*` | 완료 — `save.m42` (Lua 값 글자, 16 KB, 1초에 한 번 쓰기) |
| 타일 맵 `map.*` · 대화창 · 메뉴 `ui.*` | 완료 — 글자 줄 맵 · 충돌, 대화창 · 메뉴 · `ui.run` 차례대로 |
| RPG 킷 (`rpg` 틀) | 완료 — 엔진 + 방 3개 예시. 「바람의 펌웨어 수련기」 전체 (방 13개)를 `games/baram/` 으로 옮겨 끝까지 플레이 확인 |
| 소리 `snd.*` · 터치 `touch*` · 진동 · 기울기 | 완료 — 합성 4 채널 + WAV 음성, 터치 한 점 (대화창 · 메뉴도 톡), `vibrate` 무늬 · `tilt()`. 예제 File > Examples |
| 기기 | PCB 아트웍 중. 런타임은 arm 컴파일만 확인 (`tools/arm-check.sh`) |
