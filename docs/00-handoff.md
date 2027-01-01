# MONO42 Studio — 전달 문서 (handoff)

다음 세션이 바로 이어받도록 **지금 상태 · 결정 · 할 일** 만 둔다. 자세한 내용은 주제 문서 ([README.md](README.md) 목차), 무엇을 왜 했는지는 커밋 기록.
기획 문서 (화면 예시): https://claude.ai/artifact/7rtqQ7teanpmMAzK5NA5RD — 「MONO42 Studio 기획」 v2. 이 문서와 다르면 이 문서가 최신.

## 1. 무엇인가

MONO42 (RP2350B 휴대용 게임기, 4.2″ RLCD 400×300 1비트) 용 게임을 **만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 관리하는** 데스크톱 앱.
AI 제작은 Claude Code 가 Studio 의 MCP 도구 · `run` 명령으로 한다 (구독 안에서 무료, API 키 방식은 TODO).

## 2. 지금 상태 (2026-12-24)

| 부분 | 상태 | 문서 |
|---|---|---|
| Studio 앱 (Rust + egui) | 3단 배치 · 편집기 · 시뮬레이터 · 터미널 · 파일 감시 · 게임패드 (Run ▸ Gamepad…) · 기기 속도 흉내 (Run ▸ Device speed, Lua + 그리기 어림) · 성능 오버레이 | 03, 06, 08, 12 |
| 런타임 (C + Lua 5.4, 기기 · PC 같은 소스) | 그리기 · 글꼴 (default · galmuri9 · 11 · 11b · neodgm, 05) · 스프라이트 (400×300, 128 KB) · 맵 · 대화창 · 저장 · 소리 · MIDI · 터치 · 진동 · 기울기 · 시각, Lua 힙 1 MB. `clip` 밖은 계산 안 함, `screen_load(dx, dy, [x, y, w, h])` 밀어서 · 사각형만 되살리기, `pattern_origin` · `sprite_capture` · 아이소 세상 `iso` (C 가 블록 세상을 어떤 각도로든 깊이 순으로) | 02, 05, 09 |
| AI 도구 | MCP (`sim_run` · `sim_explore` …), `run` 명령 (`--trace` · `--profile` 함수 · 줄 프로파일러), 프로젝트 `CLAUDE.md` | 06, 07, 12 |
| 예제 (File ▸ Examples) | baram (RPG 킷) · bugtap · tiltball · blocks · bricks · timer · piano · jukebox · **cube** (표지 `cover.pbm` · 진동, 2026-12-18) · **bball** (농구, 2027-01-02). 기본 펌웨어 내장 여부는 `cart.json` 의 `builtin` (Game info 창 · `tools/builtin-games.py`, 06 문서) 진동은 한 프레임 이하도 켜지게 고침 (02 문서) | 10, `games/*/design.md` |
| 2인용 `net` | 런타임 `m42_net.c` (버튼만 주고받기 · 어긋남 검사 · 다시 맞추기, 기기와 같은 코드), `run --link` 로 둘을 돌려 견주기, 게임이 `net.start` 를 부르면 두 번째 창. 시험 게임 `games/nettest`. 기기에도 붙었다 (펌웨어 68-4, V261224R27). 첫 게임은 CUBE 「둘이 하기」 (`games/cube/design.md`, 펌웨어 docs 69) | 15 |
| 포팅 도구 | `tools/png2sprite.py` (그림 → 스프라이트), `tools/pd2m42.py` (Playdate 게임), `tools/png2cover.py` (그림 → 표지 `cover.pbm` 200×150 1비트, cart.json `cover`) | 11, 13 |
| 기기 | 첫 보드 나옴, 펌웨어 (mono42 `firmware/`, 300 MHz · FreeRTOS SMP) 가 런타임을 고정 커밋으로 받아 이식 중 (04 문서 「런타임 가져오기」). 지금까지 런타임을 Pico 2 에서 실측 (`tools/pico-bench/`): hook 없앰 · 그리기 바이트 단위 · 스프라이트 비트 평면 · C `poly` (정수 — double 보다 3.5 배) · `iso` 장면. 게임 기준 **27 fps** (LCD 실측 26.7 Hz, 04 문서 — 게임은 `fps()` 로 읽음). 시뮬레이터 예산 (보수적): 평균 2.5 만 명령 · 한 프레임 4 만 · 플레이 중 힙 160 KB (넘으면 device est 의 Lua 에 작은 PSRAM 배율, 12 문서 「PSRAM 힙」) | 04, 07, 12 |
| 기기 업데이트 · CLI | Device ▸ Device update… — 로컬 빌드의 펌웨어, 글꼴 자산 (M42A — Studio 내장 글꼴로 직접 만듦, `mkasset.py` 와 같은 바이트 · `mono42-studio asset`) 을 USB CDC 1 패킷으로, 바뀐 64 KB 블록만 (`mono42-studio device info · check · update`). 아래 패널 DEVICE CLI 탭 = 기기 CDC 0 명령줄. Device ▸ Connect (CDC 1 열어 두고 PING · 알림 · 시계) · 도구 줄 (기기 고르기 · TARGET RAM · SD · FLASH (펌웨어 64 R27 — 플래시 설치 · RAM 실행, 크기 검사 · 진행 창) · Run / Stop 한 단추 · Push · Shot · 원격 Touch / Tilt · Mirror (기기 화면 → 시뮬레이터 패널, 펌웨어 V261219R17) · 🎮 Controller (기기 버튼 · 터치 · 기울기로 시뮬레이터, GRAB, 펌웨어 V261219R12), 기기 게임 로그 → CONSOLE, 펌웨어 62) · **Device games…** (기기 게임 목록 · Install / Update 바뀐 파일만 · Delete · 저장 받기 / 넣기 / 지우기, `mono42-studio device games · install`, 펌웨어 60 · 61). 실기기 확인 (2026-12-19) | 14 |
| 기기 BLE 연결 (펌웨어 35) | Scan ▸ DEVICE 목록의 `[BLE]` · CLI `device ble` · `device --ble …`. 업데이트 · CLI 탭 말고는 USB 와 같음 (`ble.rs`) | 14 |
| 게임 내보내기 · 가져오기 | File ▸ Export game… · Import game… — `.m42game` (zip) 한 파일, `CLAUDE.md` · `.mcp.json` · `save.m42` 빼고, 풀 때 경로 · 크기 검사 · 이름 겹치면 `-2`. CLI `export` · `import` | 06 |
| 기기 정보 (펌웨어 66) | Device ▸ Device info… · CLI `device hw` — DEV_INFO 178 · 202 B (model_id · hw_rev · hw_rev_src · 공장 serial), DEV_HW 부품 표 (모르는 kind 건너뜀). UI 켜고 끄기는 flags 로만 (b12 HW_INFO · b13 BLE · b14 WIFI) | 14 |
| 1대1 · 2대2 농구 `games/bball` (예제 · 기본 펌웨어 내장, 다듬는 중) | 3D 모션 캡처 농구 — 달리기 · 누르고 떼는 슛 (타이밍 = 세기, 게이지) · 슛 속임수 · 꺾어 제치기 · 블록 · 뺏기 · 달리기 기운 · 상대 공격 · 24 초 · 리바운드 · 11 점 승리 · 상대 여덟 (이긴 상대 저장, 지면 조금씩 봐준다) · 미니 게임 셋 (3점슛 · 자유투 · 덩크 대회) · 레이업 · 덩크 · 필살기 (「필살」 막대) · 큰 글 그림 · 전광판 · 대결 / 일시정지 화면 · 터치 카메라. **2대2**: 패스 (B 톡) · 선수 바꾸기 · 우리 편 움직임 · 도움 수비 · 가로채기. 런타임 `cam` · `v:shapes` (깊이 버퍼 몸) 를 써서 **새 런타임 펌웨어가 필요** (옛 펌웨어에 Install 하면 시작하자마자 `cam` 오류). 시험 펌웨어로 기기 실측 (RAM 실행, 평균 · 최대): 1대1 14.3 · 24.2 ms, 2대2 22.5 · 31.7 ms, 둘 다 26.6 fps (2027-01-02, 덩크 · 큰 글 · 메뉴까지 — 미니 게임 · 전광판을 넣은 판은 어림만 20.8 · 34.4 ms) | `games/bball/design.md` |
| 보류 | 길동 (`games/gildong`, 예제 목록에서 뺌) | |

## 3. 확정된 결정

| 항목 | 결정 |
|---|---|
| 앱 | 데스크톱만 (macOS · Linux · Windows), Rust + egui, baram-can-studio 와 같은 레트로 스타일. 웹앱 보류 |
| 게임 | Lua 5.4 스크립트 + C 런타임. 런타임 C 소스 한 벌을 펌웨어 (arm) 와 시뮬레이터 (Rust 에 정적 링크) 에 |
| 확장 | API 를 언어 중립 호스트 함수 표로 — WebAssembly 게임은 나중에 같은 표 위에 |
| 기기 펌웨어 | rp2350-pico2 구조 (bsp/hw/ap), 호스트는 `ap/modules/ui/app/game/m42/` (런처 경계 `game.h`), 런타임은 복사하지 않고 고정 커밋으로 받는다. 런처 + 앱 (04 문서) |
| 메모리 | SRAM 에 뜨거운 코드 · 뜨거운 코드 약 80 KB (lvm · ltable · lgc … · m42_lua · m42_iso, 펌웨어 55 단계 — 약 40 % 빨라짐) · Lua 힙 앞부분 160 KB, 넘치면 PSRAM (두 단계 할당기 — 코드가 SRAM 이라 느려짐은 작다, 실측). 큰 스프라이트는 PSRAM (`M42_SPR_POOL_ATTR`). 12 문서 「메모리 배치」 (2026-12-11, 힙 전부 PSRAM 에서 바꿈) |
| 배포 | 원작 게임만. 상용 ROM 배포 안 함 |

## 4. 대상 하드웨어

RP2350B (M33 ×2, 150 MHz, SRAM 520 KB) · 플래시 16 MB · PSRAM 8 MB · ST7305 RLCD 400×300 1비트 (SPI1, TE GPIO35) · 버튼 8 (D-pad, A, B, Start, Select) · MAX98357A I2S · 진동 · IMU (I2C0 0x6A) · RTC · 연료 게이지 · 터치 (I2C1) · microSD (PIO 4비트) · nRF52840 · USB-C CDC. 핀 · 구조는 04 문서.

## 5. 미결정

1. ~~fb 비트 뜻~~ — 정함 (2026-12-18): 런타임 형식 (1 = 검정) 그대로, 기기 LCD 드라이버 · 런처 경계가 따름 (04 문서)
2. Lua 숫자 형식: `LUA_32BITS` (정수 32 · float) 로 시뮬레이터 · 기기 같이 바꿀지 — 실측: Lua 1.1 ~ 1.6 배 빠름 (12 문서)
3. 런타임 함수 이름을 펌웨어 규칙 (모듈 접두 camelCase) 으로 바꿀지
4. 공통 UI 크레이트 (`baram-ui`) 로 분리할지
5. 게임 레지스트리 (GitHub) 공개 범위
6. baram 대사 음성 배포 방법 (저장소에서 뺌 — Releases 첨부 · Git LFS)

## 6. 다음 할 일

1. **CUBE 다듬기** (사용자와): 기기 어림 (기기 실측 계수) 평균 스테이지 1 ~ 7 에서 11 ~ 14 ms, 정해진 시험 입력에서는 가장 무거운 프레임 31 ms, 무작위 플레이 (스테이지마다 6 × 899 프레임) 에서는 4 · 5 · 7 스테이지에 한 프레임 (37 ms) 을 넘는 것 10 개 (최대 43 ms) — 정적인 것은 모두 C 아이소 렌더러 `iso` (도는 프레임 9 ~ 28 ms), 화면 밀기 · 주차 · 무늬 원점. 회전 끝난 프레임 18 ~ 30 ms (`w:rotate`). 런타임 poly 줄 다듬기로 기기 `iso` 장면 28.9 → 22.3 ms (docs/12). 남은 것: 힙 (7 스테이지 최고 약 600 KB), 그리고 게임 요소 (벽면 무늬 · 스테이지 늘리기 · 적 캐릭터) — `games/cube/design.md` 「성능」 · 「개선 할 일」. `--profile` 로 본 `heroXray` 16 %. 런타임 `fog` 는 Rust 테스트 남음. 기기에서 코어 1 이 그리기 명령 목록을 그리는 구조 (Lua 몫 17 → 약 30 ms) 는 3 번과 같이 검토
   - **27 fps 로 바꾼 뒤** (2026-12-16): baram 은 걸음이 4 프레임 그대로라 10 % 느림, 길동은 초 계산만 고침 (움직임 10 % 느림) — 해 보고 정한다. baram 기기 어림이 평균 48 ms (가로줄 5 만, 2 배 확대 그림) 라 실기기 전에 확대 스프라이트 그리기를 줄여야 한다
2. `LUA_32BITS` 결정 (5절 2번) — 정하면 예산 다시 재기
3. **CUBE 힙** (2026-12-18): 목표 「플레이 중 살아 있는 힙 200 KB 안」 (펌웨어가 Lua 힙 SRAM 몫을 200 KB 로 — 스크롤 6 기기 32 → 25 ms). 가림 표본 한 벌 · 입자 배열 표 · 기기에서 지역 변수 이름 버리기 (`M42_STRIP_LOCALS`) 로 스테이지 6 약 300 → 190 KB (GC 직전 약 220 KB, `games/cube/design.md` 「살아 있는 힙」). 런타임 고정 버퍼 속성 훅 (`M42_LOG_ATTR` · `M42_SCREEN_SAVE_ATTR` · `M42_SPR_TABLE_ATTR` · `M42_FOG_ATTR`, 02 문서) 과 fog 임시 버퍼 16 KB 없앰, `w:draw` 보이는 칸 캐시 (결과 같음 — 기기 l_draw 7.3 % 중 줄어드는 몫은 칸 훑기뿐, 나머지는 칸 그리기)
4. 실기기 측정 (펌웨어 50 단계 `m42 bench` 결과가 오면): bench_* · 예제 4 개 · CUBE 4 · 5 · 7 스테이지, 스프라이트 풀 · Lua 힙 SRAM / PSRAM 비교 (300 MHz). 그 값으로 docs/12 기기 어림 계수 · 예산을 다시 맞추고 baram 확대 그림 · CUBE 무거운 프레임을 정한다. 이 저장소가 고정 커밋을 바꾸면 펌웨어 세션에 알린다
5. API v1 확정 문서 — 지금 기준은 `crates/app/assets/project/CLAUDE.md`
6. 네이티브 앱 구조 → 게임보이 에뮬레이터 (Peanut-GB, MIT) · Doom (rp2040-doom, GPL 주의 · Freedoom)
7. **기기 연동 다음 단계** (14 문서, 사용자 대기): 실측 (STATS 의 DEV REAL) 으로 기기 어림 (devspeed) 계수 맞추기 — molly 어림 30.8 ms · 실측 19.9 ms, bball 어림 12.3 ms · 실측 7.7 ms, Device games 창 Install 에 대상 (SD · FLASH) 고르기, 기기 버튼 · 터치로 컨트롤러 모드 손 확인. 됨 (2026-12-19): 연결 · 게임 창 · 도구 줄 · 원격 Touch / Tilt · Controller · Mirror · TARGET RAM / SD / FLASH · 진행 창 · 기기 실측 STATS (DEV REAL · REAL MAX · DEV HEAP)
8. TODO (보류, 사용자 2026-12-24): 압축해서 보내기 (mono42 `firmware/docs/35-ble.md` 14절). 됨 (2026-12-24, 14 문서): 무선 모듈 업데이트 · GitHub 릴리스에서 받기 · 새 보드 세팅 (부트로더 업데이트도 여기). 새 보드 세팅은 다른 보드에서도 됐다 (사용자 확인), 윈도우 · 통째로 빈 보드는 확인 필요
9. **CUBE 2인용** (펌웨어 69 단계, 15 문서): 로봇마다 상태 한 벌 · 꾸밈용 난수는 `draw()` 로 · 스테이지. 고칠 곳은 펌웨어 `firmware/docs/68-device-link.md` 6절
10. **농구** (사용자와): 새 런타임 (3D 카메라 `cam` · 몸 `cam.shape` · `v:shapes` · 굵은 선 `stroke`, 02 문서) 를 펌웨어 upstream 에 반영해야 기본 펌웨어에 농구가 든다 (지금 기기는 로컬 시험 빌드, 버전 글은 V261224R32 그대로), 2대2 최대 32.7 ms · 필살기 때 35.9 ms 줄이기 (한도 37), 시간 계수 `STROKE` · `CAM_PT` 따로 재기, 2대2 를 해 보고 다듬기 → 3대3 여부, 레이업 · 덩크 클립. 시험 펌웨어를 올린 직후 LCD 반쪽에 로고가 남은 적이 한 번 있다 (다시 켜면 정상, 까닭 모름) — `games/bball/design.md`
11. 필요할 때: Studio 한 / 영 전환, 여러 점 터치, 자이로

## 7. 일하는 방식

- 단계마다 주제 문서와 이 문서의 2 · 6 절을 고친다. 진행 기록은 따로 두지 않는다 (커밋 메시지에).
- 설명 · 문서는 한국어. 커밋에 Claude 서명 없음.
