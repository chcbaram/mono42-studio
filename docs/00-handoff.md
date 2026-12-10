# MONO42 Studio — 전달 문서 (handoff)

> 작성: 2026-12-06. 기획 대화에서 정한 내용을 다른 세션(Claude Code 등)이 이어받도록 정리한 문서.
> 기획 문서(화면 예시 포함): https://claude.ai/artifact/7rtqQ7teanpmMAzK5NA5RD — 「MONO42 Studio 기획」 v2
> 주제별 정리는 `docs/README.md` 목차 (01 구조 · 02 런타임 · 03 Studio · 04 기기). 단계마다 이 문서 9절 진행 기록과 주제 문서를 같이 고친다.
> 이 문서와 기획 문서가 다르면 **이 문서가 최신**이다 (기획 문서 v2 이후 egui 확정, 웹앱 보류).

---

## 1. 한 줄 요약

MONO42(RP2350B 휴대용 게임기, 4.2″ RLCD 400×300 1비트)용 게임을 **만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 받아서 관리하는** 데스크톱 앱.
AI 제작은 **Claude Code / Claude 데스크톱이 Studio의 MCP 도구로** 한다 (구독 안에서 무료, API 키 방식은 TODO).

## 2. 확정된 결정

| 항목 | 결정 | 이유 |
|---|---|---|
| 앱 형태 | **데스크톱 앱만**. 웹앱은 보류 | 웹(GitHub Pages)은 MCP 연결 불가(로컬 도우미 필요), WebSerial은 Chrome·Edge만 |
| 지원 OS | **macOS · Linux · Windows 모두** | |
| UI 엔진 | **Rust + egui (eframe)** | baram-can-studio 의 테마·글꼴·시리얼·빌드 흐름 재사용, 3개 OS 동일 렌더링, Rust 한 언어 |
| UI 모양 | **baram-can-studio 와 같은 레트로 스타일** | `crates/app/src/theme.rs` DARK/LIGHT 팔레트, BaramCanMono 글꼴, 구역 제목 막대 + 왼쪽 강조선, 각진 1px 테두리, 메뉴 막대·상태 줄 |
| AI 연동 | **기본 = MCP 서버 (무료)**. 내장 채팅(API 키) = **TODO** (메뉴 자리만) | API 키는 구독과 별도 과금. Claude Code 는 구독 사용량 안에서 MCP 도구 사용 |
| 게임 언어 | **Lua 5.4 스크립트 + 네이티브 C 엔진** | 무거운 일(그리기·글꼴·맵·믹서)은 C, 규칙·장면 흐름만 Lua. 핫 리로드, 샌드박스, AI 가 잘 씀 |
| 언어 무관 확장 | API 를 **언어 중립 호스트 함수 표(ABI)** 로 정의. WebAssembly 게임은 나중에 같은 표 위에 | "언어 상관없이 구동" 목표를 열어 둠 |
| 런타임 공유 | **게임 런타임 C 소스 한 벌**을 펌웨어(arm)와 PC 시뮬레이터(Rust 에 정적 링크) 양쪽에 빌드 | 시뮬레이터에서 되면 기기에서도 됨 |
| 배포 대상 | 원작(MONO42용) 게임만. 상용 GB ROM 배포 안 함 | 에뮬용 ROM 은 사용자가 SD 에 직접 |

### 확인이 남은 것 (결정 전 체크)
- **egui 한글 입력(IME)**: baram-can-studio 입력칸에서 macOS·Windows·Linux 한글 조합이 자연스러운지 확인. 약하면 대사 편집 등 한글 많은 곳은 "외부 편집기로 열기"로 보완 (결정을 뒤집을 정도는 아님).
- egui 코드 편집기는 기본 수준(줄 번호·Lua 강조). 큰 수정은 Claude Code / VS Code, Studio 는 보기·간단 수정·**파일 변경 감시로 즉시 반영**.

## 3. 대상 하드웨어 (MONO42)

| 항목 | 내용 |
|---|---|
| MCU | RP2350B (Cortex-M33 ×2, 150 MHz, SRAM 520 KB) |
| 메모리 | QSPI 플래시 W25Q128 (16 MB), PSRAM APS6404L (8 MB, XIP_CS1 = GPIO0) |
| 화면 | 4.2″ 반사형 LCD YDP420HT004-V3, ST7305, **400×300 1비트**, SPI1 (GPIO8 DC, 9 CS, 10 SCK, 11 MOSI), TE = GPIO35 |
| 버튼 | 8개: D-pad 4, A, B, Start, Select (게임보이 수준, 메뉴 버튼 없음 → 펌웨어 조합키, 예: Select+Start 1초 = 메뉴) |
| 소리 | MAX98357A I2S 모노 앰프 (PIO I2S: BCLK 45, LRCLK 46, DIN 26) |
| 기타 | 진동 모터, IMU (I2C0 0x6A), RTC RV-8803 (0x32), 연료 게이지 MAX17048 (0x36), 터치(I2C1) |
| 저장 | microSD 4비트 (PIO, D0~D3 = GPIO28~31) |
| 무선 | nRF52840 모듈 E73-2G4M08S1C, RP2350 과 UART0 (GPIO16~19) + SWD (GPIO12/13) |
| 연결 | USB-C (RP2350 USB CDC) → Studio 와 통신 |

※ 펌웨어/게임 런타임은 아직 없음. 기기(PCB)는 아트웍 중.

## 4. 참고 자산 (재사용할 것)

### 4.1 nu40dk-kit 11_game (e-paper 400×300 게임기, 같은 해상도)
경로: `/Users/hancheol/hdd/git/nu40dk-kit/firmware/11_game`

| 파일 | 가져올 것 |
|---|---|
| `nu40dk-kit-game/src/ap/modules/game/app_api.h` | 앱 ↔ 런처 경계 구조체 `app_api_t` (fb 1bpp, readKey, refresh, print(한글), beep, voicePlay …). MONO42 API v1 의 출발점. e-paper 갱신 모드(FAST/CLEAN …)는 RLCD 에선 일반 갱신으로 바꿈 |
| `src/ap/modules/game/rpg/rpg.c` | RPG 「바람의 펌웨어 수련기」 엔진: 칸 이동, 방 넘김, 대화창(초상화), 문답, 턴제 전투, 깃발·체크포인트. **RPG 킷 엔진**으로 일반화할 대상 |
| `tools/rpg/story.py` | 데이터 형식: 기술·적·아이템·장비·깃발·방(12×8 문자 맵)·문답. 대사 한 줄 22자, 한 쪽 3줄. **AI 가 생성할 게임 데이터 형식의 원형** |
| `tools/rpg/gen_assets.py` | 16×16 글자 그림 타일·스프라이트, 32×32 초상화·전투 그림 → C 헤더. 맵 연결·막힌 방 검사. Studio 의 에셋 검사기로 Rust 이식 |
| `tools/rpg/gen_voice.py` | 대사 페이지 → TTS WAV (edge-tts, 16 kHz 모노). 파일명 = 페이지 글자 CRC32 → `/rpg/v/XXXXXXXX.WAV` |
| `docs/08_launcher.md` | 런처 메뉴 구조(MAIN/EMUL/GAMES/CONTROLLER/SETTINGS/INFO), 레트로 터미널 UI |

### 4.2 baram-can-studio (Rust egui 앱)
경로: `/Users/hancheol/hdd/git/baram-can-studio`

| 파일 | 가져올 것 |
|---|---|
| `crates/app/src/theme.rs` | `Palette` (DARK / LIGHT), `Tone`, `apply()`, `install_fonts()` (BaramCanMono), `section` 제목 막대, 메뉴 스타일 |
| `crates/app/assets/fonts/` | BaramCanMono (D2Coding 기반, OFL) |
| `docs/40-ui-design.md` | 레트로 원칙: 고정폭 글꼴, 각진 모서리, 1px 테두리, 짙은 회색 바탕, 대비 약 10:1 |
| 시리얼·워커 구조, i18n, settings, `.github/workflows` | 3개 OS 빌드·릴리스 흐름 |

→ 테마·위젯을 공통 크레이트(가칭 `baram-ui`)로 뺄지, 처음엔 복사할지는 **미결정** (6절).

## 5. 설계 초안

### 5.1 구조
```
MONO42 Studio (egui, 3개 OS)
 ├─ STUDIO 화면: PROJECT/ASSETS/CHECK | EDITOR + MCP 도구 호출 기록 | SIMULATOR + STATS
 ├─ LIBRARY 화면: 1비트 썸네일 격자, 설치됨/새 버전/내 프로젝트, 해보기·설치·복제
 ├─ SIMULATOR 디버그: 프레임 시간 막대, 로그, 변수, 한 프레임씩, 입력 기록·재생, 세이브 스테이트, GIF
 ├─ DEVICE 화면: 설치 목록, SD 용량, 전송, 세이브 백업, 화면 캡처, 펌웨어(UF2)
 ├─ MCP 서버 (Claude Code / Claude 데스크톱이 연결)
 └─ 공통 게임 런타임 (C + Lua 5.4) ── 같은 소스 ──► MONO42 펌웨어
                                    USB CDC ◄──────► MONO42 기기 (SD /games/<id>/)
게임 레지스트리: GitHub 저장소 하나 (mono42-games, index.json + 카트), 올리기 = PR
```
메뉴 막대: File · Project · Run · Device · AI · View · Help. 상태 줄: 기기 연결 · SD · SIM fps · Lua 힙 · MCP 상태 · 단축키(F5 run, ⌘S save, F6 push).

### 5.2 런타임 계층
1. 게임 스크립트 (`main.lua`: 규칙·장면·대사 흐름) — 2단계에 `.wasm`
2. MONO42 API (언어 중립 호스트 함수 표)
3. 네이티브 엔진 (C): 1비트 블리터, 한글 16×16 글꼴, 타일맵, 믹서, 킷 엔진(RPG → 퍼즐 → 횡스크롤)
4. 하드웨어 층: 기기(ST7305·I2S·버튼·IMU·SD) / PC 시뮬레이터(egui 텍스처·오디오·키보드·게임패드)

### 5.3 카트 형식
게임 하나 = 폴더 하나 (배포 시 zip = `.m42`). 기기 SD `/games/<id>/`. 세이브는 게임별 키-값 파일(업데이트해도 유지).
```json
{
  "id": "bug-hunter", "name": "버그 사냥꾼", "version": "0.7.0", "author": "chcbaram",
  "api": 1, "kit": "rpg", "entry": "main.lua", "icon": "icon.txt", "fps": 30,
  "needs": ["vibrate", "voice"],
  "size": { "lua_heap_kb": 256, "assets_kb": 900 }
}
```

### 5.4 API v1 초안 (Lua)
```lua
-- 생명주기: init() / update() / draw()
cls(c)                 -- 0 흰색, 1 검정
spr(name, x, y, opt)   -- scale, flip, mask
map.load(id) / room:draw(x, y) / room:walkable(x, y)
text(x, y, s, opt)     -- 영문 8x16, 한글 16x16
rect / line / circ / pset
btn(k) / btnp(k)       -- up down left right a b start select
sfx(name) / tone(hz, ms) / voice(text)   -- voice: 글자 CRC32 → WAV  (→ snd.tone · snd.play · snd.voice, 02-runtime.md)
save.set(k, v) / save.get(k)
vibrate(ms)  tilt()  time()  rnd(n)   -- vibrate · vibrating · tilt (02-runtime.md "진동 · 기울기")
touch()                -- LCD 터치 (I2C1) → touch · touchp · touchr (02-runtime.md)
ui.dialog(who, pages)  ui.menu(items)   -- 킷 공통 UI
log(fmt, ...)
```

### 5.5 MCP 도구 (Studio 가 제공)
`project.read` / `project.write`, `assets.check`, `sim.run(keys, frames)` (헤드리스), `sim.screenshot`, `sim.log`, `sim.budget` (기기 프레임 시간 추정), `sim.explore` (막힌 길 탐색), `device.push_run`.
- 새 프로젝트 생성 시 `CLAUDE.md`(API 설명, 킷 규칙, 시험 방법) 자동 생성 → Claude Code 가 그 폴더에서 작업.
- AI 흐름: 요청 → `design.md` 설계서(사람이 Studio 에서 확인) → 에셋(글자 격자) → 코드(Lua) → 자동 시험 → 사람이 플레이.
- **주의**: 시스템에 `ANTHROPIC_API_KEY` 가 있으면 Claude Code 가 구독 대신 API 로 과금 → Studio MCP 설정 화면에서 경고.
- 자동 시험 반복 횟수 상한, 스크린샷은 필요할 때만 (구독 사용 한도 고려).

### 5.6 USB 프로토콜 (펌웨어 CLI · USB CDC 위)
`ls`, `put`(청크 + CRC), `get`, `run`, `stop`, `shot`(화면 1비트 15 KB), `log`. 세 OS 모두 `serialport` 크레이트.

### 5.7 시뮬레이터 사양
- 400×300 1비트 픽셀 동일, RLCD 반사광 보기 / 순수 흑백 보기
- 입력: 키보드, 게임패드, 화면 버튼 / 소리: 같은 믹서 코드
- 진동(화면 흔들림), IMU 기울기 슬라이더, RTC 시각, 배터리
- 성능 예산: Lua 명령 수 + 엔진 호출 비용으로 기기 프레임 시간 추정, 기기 벤치마크로 보정
- 메모리: Lua 힙·에셋을 기기 한도로 제한

### 5.8 기기 쪽 구조 (안, 2026-12-06)
nu40dk-kit `11_game` 의 **런처 + 앱** 구조를 따른다 (같은 bsp/hw/ap 계층, 펌웨어는 rp2350-pico2 구조).
```
ap/modules/
 ├─ launcher/      MAIN / EMUL / GAMES / SETTINGS / INFO, 게임 중 PAUSE (Select+Start 등 조합키)
 ├─ emul/gb/       Game Boy 에뮬레이터 (11_game 것 이식)
 └─ game/
     ├─ app_api.h  런처 ↔ 앱 경계 app_api_t (MONO42 판)
     ├─ m42_app.c  Lua 카트 실행기 = app_def_t 하나: SD /games/<id>/ → m42_vm_load → 프레임마다
     │             api 버튼 → m42_btn_set → m42_vm_frame → fb → refresh
     ├─ m42/       mono42-studio runtime/ 폴더째 (하드웨어 코드 없음)
     └─ <네이티브 C 게임> app_def_t
```
- GAMES 목록 = 펌웨어에 들어간 네이티브 앱 + SD 의 Lua 카트(`/games/*/cart.json`)
- 하드웨어 경계는 `app_api_t` 하나. Studio 시뮬레이터는 `m42_app.c` 몫(프레임 돌리기)만 Rust 로 하고 런타임은 같은 소스
- 맞출 것: **fb 비트 뜻** (app_api: 1 = 흰색, 지금 runtime: 1 = 검정 → 하나로), `app_api_t` 를 버튼 8개 · RLCD 갱신으로 (OK/BACK · e-paper 모드 정리), PAUSE 는 런처 몫

## 6. 미결정 사항

1. **공통 UI 크레이트**: baram-can-studio 테마·위젯을 `baram-ui` 로 분리할지, 복사 후 나중에 합칠지
2. **기존 RPG**: 네이티브 C 앱으로 남길지, RPG 킷 + 데이터로 다시 만들지 (추천: 다시 만들기 = 킷 검증용)
3. **스크립트 언어**: Lua 확정 여부, WebAssembly 를 언제 열지 (추천: Lua 먼저, ABI 는 언어 중립)
4. **레지스트리 공개 범위**: 공개 저장소로 열지, 처음엔 개인용으로 둘지
5. 웹앱: 보류. 재개 시 구성 = GitHub Pages + 로컬 도우미 `mono42-bridge`(MCP·헤드리스 시뮬·시리얼)
6. **fb 비트 뜻**: runtime 을 app_api 쪽(1 = 흰색)으로 맞출지 (추천: 맞춘다, Lua 색 값 0 흰 / 1 검정은 그대로)
7. **Lua 숫자 형식**: `LUA_32BITS`(정수 32 · float) 로 시뮬레이터 · 기기 같이 바꿀지 (추천: 바꾼다, M33 FPU 는 single 만)
8. **런타임 함수 이름**: 펌웨어 규칙(`m42Text` 모듈 접두 camelCase)으로 바꿀지

## 7. 로드맵 (기간 미정, 단계마다 기기에서 확인 후 다음으로)

| 단계 | 내용 |
|---|---|
| 1 런타임 | C 엔진 + Lua 5.4 를 RP2350B 에 올려 벤치마크(스프라이트 200개, 한글 대사, 소리 동시). 같은 소스를 PC 에서 빌드해 동일 화면 확인. API v1 확정 |
| 2 RPG 킷 | 「바람의 펌웨어 수련기」를 킷 엔진 + 데이터로 다시 만들어 기기·시뮬레이터 양쪽에서 끝까지 플레이 |
| 3 Studio 뼈대 | egui 앱(3개 OS): 테마 재사용, STUDIO 화면(에디터·시뮬레이터), USB 전송·실행·캡처 |
| 4 AI 연동 | MCP 서버·도구, CLAUDE.md 템플릿, design.md 확인 화면, 자동 시험. 내장 채팅(API 키)은 TODO |
| 5 라이브러리 | GitHub 레지스트리, 설치·업데이트·세이브 백업, 올리기 PR, 퍼즐·횡스크롤 킷 |
| 6 선택 | 웹 버전, WebAssembly 게임, BLE 무선 전송, 내장 채팅 |

**기기 없이 지금 시작할 수 있는 일**: 3단계 Studio 뼈대 + PC 쪽 런타임(C + Lua, SDL 없이 Rust 에 링크)으로 시뮬레이터 먼저. 1단계의 기기 벤치마크는 PCB 도착 후.

## 8. 위험

- Lua 속도: 객체 많은 액션 게임은 프레임 밀릴 수 있음 → 충돌·이동 반복 계산은 엔진 API 로
- 메모리: SRAM 520 KB 를 화면 버퍼·소리·엔진이 나눔 → Lua 힙·큰 에셋은 PSRAM, 자주 그리는 타일은 SRAM 캐시
- AI 품질: 빈 프로젝트 생성은 들쭉날쭉 → 킷 + 설계서 확인 + 자동 시험으로 범위 좁힘
- egui 한글 IME (2절 확인 항목)

## 9. 다음 세션에서 먼저 할 일 (제안, 2026-12-06 갱신)

처음 계획의 1~5 (워크스페이스 · 테마 · 런타임 최소 API · 시뮬레이터 · 한글 IME) 는 끝났다. 지금 되는 것: 런타임 API (그리기 · 글꼴 · 스프라이트 · 맵 · 대화창 · 저장 · 소리 · 터치 · 진동 · 기울기), RPG 킷, 예제 셋 (File > Examples), MCP · CLI 시험 도구. 아래는 남은 것.

1. **기기 연결 · RUN/STOP** (Device 메뉴, 5.6절 USB 프로토콜) — 사용자가 보류함. 꺼내기 전에 물어본다
2. **실기기 (PCB 도착 후)**: 런타임을 펌웨어로 (rp2350-pico2 구조 bsp/hw/ap, `runtime/` 은 `ap/modules/` 아래). 호스트가 할 일 — 프레임마다 `m42_btn_set` · `m42_touch_set` (터치 I2C1) · `m42_tilt_set` (IMU I2C0 0x6A) 넣기, `m42_vm_frame` 뒤 `m42_vibe()` → 모터, `m42_snd_mix` → I2S DMA, `m42_snd_set_stream` → SD 읽기. 메모리 · 속도 실측 (baram 힙 최고 약 223 KB / 시험 한도 240 KB — 지켜볼 것, `OPS_BUDGET` 추정값 바꾸기)
3. API v1 확정 문서 (README 표의 "다음") — 지금 API 표는 `crates/app/assets/project/CLAUDE.md` 가 기준
4. Studio 한 / 영 전환 — 지금은 메뉴 · 패널 글자 영문, 안내 · 콘솔 글은 한국어로 섞여 있음 (사용자 질문, 아직 없음)
5. baram 대사 음성 배포 — 저장소에서 뺐다 (`.gitignore`). 필요하면 Releases 첨부 · Git LFS 중에서 정한다
6. 필요할 때: 여러 점 터치 · 끌기 몸짓, 자이로
7. **네이티브 앱 구조** (아래 8 · 9 의 앞일): 지금 게임은 모두 Lua 카트. C 로 된 앱 (에뮬레이터 · Doom) 을 펌웨어에 넣고 런처에서 고르는 방식 · 화면 · 버튼 · 소리 · 파일 연결 (런타임과 같은 `m42_*` 호스트 함수) 을 먼저 정한다. 시뮬레이터에서도 같은 C 코드를 돌릴지 (Rust 에 링크) 함께
8. **게임보이 에뮬레이터 포팅** (계획, 사용자 2026-12-08): Peanut-GB (MIT, 헤더 하나, DMG 만) — 160×144 를 2 배 = 320×288 로 400×300 안에, 4 단 회색은 디더. RP2040 에서도 70 fps 이상 (RP2040-GB · Pico-GB, MIT). 소리는 minigb_apu (MIT). 상용 ROM 은 배포 못 함 → 동봉은 공개 게임만: Tobu Tobu Girl (코드 MIT · 그림 소리 CC BY 4.0), µCity (GPLv3 · CC BY-SA, DMG 에서 도는지 확인). ROM 은 SD 에서 고른다
9. **Doom 포팅** (계획, 사용자 2026-12-08): kilograham/rp2040-doom 기반 (RP2040 264 KB 에서 DOOM1.WAD 전체, 압축 WHD 형식) — RP2350 + PSRAM 8 MB 면 여유. 1 비트 디더 화면. 라이선스: chocolate-doom 에서 온 코드 GPLv2, 새 코드 BSD-3 → **GPL 코드를 펌웨어와 한 바이너리로 묶으면 펌웨어 전체가 GPL 조건** — 별도 앱으로 둘지 정한다. 데이터는 Freedoom (BSD) 이 안전 (원본 shareware WAD 는 재배포 조건 확인)

### 진행 기록
- **2026-12-06 — 1번 · 2번 완료**
  - 워크스페이스: `crates/app`(mono42-studio, eframe 0.37), `crates/runtime-sys`(`cc` 로 `runtime/src/*.c` 정적 링크), `crates/mcp`(도구 이름 목록만), `crates/proto`(no_std, 화면 크기 · CRC32), `runtime/`(`include/m42.h`, `src/m42_fb.c`: 1비트 FB · `cls` · `pset`), `runtime/lua/`(비어 있음, 3번에서 Lua 5.4 원본)
  - 앱: `theme.rs` · BaramCanMono 글꼴을 baram-can-studio 에서 복사(공통 크레이트 분리는 여전히 6절 1번 미결정). 메뉴 막대(File · Project · Run · Device · AI · View · Help), 상태 줄, STUDIO 3단(PROJECT/ASSETS/CHECK | EDITOR + MCP 기록 | SIMULATOR + STATS)
  - 시뮬레이터 패널: C 런타임 프레임버퍼 → egui 텍스처(정수 배율, NEAREST). View > RLCD look 으로 반사광 / 순수 흑백. F5 · Run 메뉴로 멈춤 · 한 프레임씩 · 리셋
  - 테마 · 글자 크기 · RLCD 보기는 eframe 저장소에 저장
  - 개발용 캡처: `MONO42_SCREENSHOT=out.png cargo run` → 창을 PNG 로 저장하고 닫음 (`crates/app/src/dev.rs`)
  - 시뮬레이터 본체 모양 (`crates/app/src/shell.rs`): 도형으로 그린 화면 테두리 · D-pad · SELECT · START · B · A. 배치 · 색은 2026-12-06 기기 그림 시안(노란 본체, 자주색 A/B). View > Device frame (기본 켬, 저장). 본체 버튼 = 화면 버튼 입력 (마우스로 누르기, 키보드로 눌린 버튼도 눌린 모양. 게임패드는 아직). 키: 화살표, X = A, Z = B, Enter = START, Shift = SELECT (편집기에 입력 중이면 무시). 배치 수치는 임시 — 케이스가 정해지면 `shell.rs` 위쪽 상수만 바꾼다. 패널이 좁으면 자동으로 화면만
  - 앱 아이콘 (`crates/app/src/icon.rs`): 노란 본체 + 화면 속 로봇을 코드로 그린다. 실행 중 창 · Dock 아이콘, `mono42-studio icon DIR` 로 배포용 PNG(1024) · `.icns` · `.ico`
  - 보드 없이 계속 가능: 3번(PC 쪽 C + Lua 런타임), 4번(문서). 기기 벤치마크 · USB 실측만 PCB 도착 후
- **2026-12-06 — 3번 완료 (PC 쪽 C + Lua 런타임)**
  - `runtime/lua/src`: Lua **5.4.9** 원본 그대로 (sha256 · 뺀 파일은 `runtime/lua/VERSION.md`). 5.5 도 나와 있지만 2절 결정(5.4)을 따랐다
  - `runtime/src`: `m42_fb.c`(cls · pset · pget · line · rect · circ), `m42_font.c` + `m42_font_data.h`(nu40dk-kit 조합형 16×16 한글 · 8×16 영문, UTF-8 경로만), `m42_spr.c`(글자 격자 스프라이트: `#` 검정 · `o` 흰색 · 그 밖 투명, 뒤집기 · 정수 배), `m42_btn.c`(btn · btnp, 자체 xorshift 난수 — 불러올 때마다 같은 씨앗), `m42_log.c`(기록 고리 버퍼), `m42_lua.c`(VM · API 바인딩)
  - Lua API (지금 되는 것): `cls pset pget line rect circ text text_width sprite spr btn btnp time frame rnd log print`. 생명주기 `init / update / draw`. 자세한 인자는 `m42_lua.c` 머리말
  - 안전장치: Lua 힙 한도(기본 256 KB, 넘으면 memory 오류), 프레임당 Lua 명령 2천만 넘으면 "frame too long" 오류로 멈춤, io · os · package · debug · dofile · loadfile 없음, 텍스트 청크만
  - Rust: `runtime-sys::Vm` (전역 런타임을 Mutex 로 잡는 손잡이). 앱 `sim.rs`: 30 fps 시간 맞추기, 콘솔 기록, 오류 보관
  - 앱: 편집기 `main.lua` 를 F5 로 불러 실행 (고친 뒤 안 돌렸으면 제목에 `*`), F8 멈춤, F10 한 프레임. 오류는 시뮬레이터 아래 빨간 줄 + 콘솔. STATS 에 Lua 힙 · 프레임당 명령 수. 예시 게임 `crates/app/assets/sample/main.lua`
  - 아직: `sfx/tone/voice`, `save`, `vibrate/tilt`, `map`, `ui.dialog/menu` (5.4절 초안 나머지), 프로젝트 폴더 열기 · 파일 감시
- **2026-12-06 — 펌웨어 구조 결정**: 기기 펌웨어는 사용자의 **rp2350-pico2 펌웨어 구조**(`/Users/hancheol/hdd/git/rp2350-pico2/firmware/rp2350-pico2-fw`: pico-sdk CMake, `bsp → hw(driver, hw_def.h 의 _USE_HW_xxx) → ap`, `GLOB_RECURSE ap/*.c common/*.c`)를 그대로 쓴다
  - nu40dk-kit `11_game` 도 같은 구조다 (Zephyr 빌드, `src/ap/modules/game/` 에 `app_api.h` · `rpg/` · `voice.c`, `GLOB_RECURSE src/ap/modules/*.c`). 런타임 자리도 그에 맞춰 `ap/modules/` 아래 (예: `ap/modules/game/m42/`)
  - 런타임은 하드웨어 코드가 없어 `ap` 아래 모듈로 넣는다 (`runtime/src` · `runtime/include` · `runtime/lua/src` 를 폴더째). 그래서 Lua 폴더에서 쓰지 않는 파일을 지웠다 (GLOB 이 다 빌드하므로)
  - 호스트 설정 `m42_config.h` (있으면 `m42.h` 가 읽는다): Lua 할당기 `M42_REALLOC/M42_FREE` (PSRAM 용), 버퍼 크기 `M42_SPR_POOL_BYTES` · `M42_LOG_LINES` · `M42_HEAP_LIMIT_DEFAULT` 등
  - `tools/arm-check.sh`: arm-none-eabi-gcc 15.3, Cortex-M33, 펌웨어와 같은 `-Wall` 로 컴파일 통과 (경고 0). 크기: 코드 약 110 KB (Lua 90 KB), 고정 RAM 약 64 KB (화면 15 KB · 스프라이트 37 KB · 기록 12 KB)
- **2026-12-06 — 문서 정리**: `docs/README.md`(목차 · 상태), `01-structure.md`, `02-runtime.md`(Lua API 표 포함), `03-studio.md`, `04-device.md` 추가. `runtime/README.md` 갱신
- **2026-12-06 — 회색 디더 (공간 디더링)**: `gray(n)` (0 흰색 ~ 16 검정, Bayer 4×4 17단계) 를 모든 그리기 색 자리에, 스프라이트 글자 `:` 25% · `+` 50% · `%` 75% (스프라이트는 한 점 4비트, 무늬는 스프라이트 원점 고정). 시험 2개 추가, 예시 게임에 회색 바탕 · 그림자 · 17단계 띠. 자세한 것은 02-runtime.md
  - **TODO 시간 디더링** (프레임 번갈아 켜기): 기기 RLCD 에서 깜빡임 실험 뒤 결정, ST7305 회색 지원 여부 확인
- **2026-12-06 — 글꼴 (추천안)**: 자체 비트맵 형식 `.m42f` + 변환기 + 런타임 렌더링. 자세한 것은 05-fonts.md
  - `crates/assets` 새 크레이트: BDF 읽기 · `.m42f` 쓰기 · 글자 범위 (`ko` · `ascii` · `all` 또는 파일에 쓰인 글자만 = 부분 집합). 명령 `mono42-studio font IN.bdf OUT.m42f`
  - 런타임 `m42_font.c` 다시 씀: 글꼴 등록부(최대 8개, 데이터 복사 없음), 비례폭, 배율 · 테두리 · 줄바꿈, `default`(기존 16px 조합형) 유지
  - Lua: `text(x, y, s, {c, font, scale, outline, wrap})`, `text_width` → 폭, 높이, `font()`, `font_height()`
  - 내장: Galmuri9 (12px, 335 KB) · Galmuri11 (16px, 408 KB), 한국어 세트, OFL 1.1. `tools/gen-fonts.sh` 로 다시 만듦 (체크섬 확인). 예시 게임 하나 분량 부분 집합은 3.8 KB
  - 예시 게임: 제목 · 점수 galmuri11, 안내 galmuri9, A 버튼 말풍선 (줄바꿈 · 테두리)
  - 시험: runtime-sys 14개, assets 4개 통과. clippy 경고 0, arm-check 경고 0 (런타임 코드 약 21 KB)
  - 남은 것: TTF 변환, Studio 글꼴 미리보기 · 부분 집합 화면, 카트 `fonts/` 불러오기
- **2026-12-06 — STATS LUA OPS 떨림 고침**: 프레임마다 값 · 글자 길이가 바뀌어 좌우로 떨렸다 → 최근 1초 평균 · 최대를 자리 폭 고정으로 (`sim.rs` `ops_stats`). LUA HEAP 숫자도 자리 폭 고정
- **2026-12-06 — GitHub 공개**: https://github.com/chcbaram/mono42-studio (public). About 창에 저장소 링크 (`Cargo.toml` `repository` 값)
- **2026-12-06 — 라이선스**: 루트 `LICENSE` (MIT, Hancheol Cho (BARAM)). 남의 것은 각자 라이선스 — Lua (MIT), Galmuri · BaramCanMono (OFL 1.1)
- **2026-12-06 — AI 제작 1단계: 프로젝트 폴더 · 틀 · 파일 감시 · CLAUDE.md · 창 없이 시험** (06-projects.md)
  - 프로젝트 = 폴더 (`cart.json` · `design.md` · `CLAUDE.md` · `*.lua`). File > New / Open / Save(⌘S), 지난 프로젝트 다시 열기, PROJECT 구역 파일 목록
  - **틀(템플릿)**: 규칙(`main.lua`)과 내용(`story.lua`: 캐릭터 · 그림 · 대사 · 목표)을 나눠 같은 흐름에 나만의 캐릭터 · 스토리. 내장 `collect`(모으기) · `blank`, **Save as template** 로 내 틀 (앱 데이터 폴더). 예시 게임은 `collect` 틀로 옮김 (대화창 · 알림 · 엔딩 추가)
  - 파일 감시 (0.5초 폴링): `.lua` · `cart.json` 이 바깥에서 바뀌면 다시 실행, 연 파일은 다시 읽음 (저장 안 한 편집 있으면 경고만)
  - 런타임 `require` + `m42_vm_set_reader` (호스트가 파일을 줌, 기기는 SD 카트 폴더). 이름은 영문 · 숫자 · `_` · `.` 만 (폴더 밖 거부)
  - 하위 명령 `new` · `run` (`--frames --press --png`): Claude Code 가 MCP 없이도 스스로 돌려 보고 PNG 를 본다. `CLAUDE.md` 에 이 명령(실행 파일 절대 경로)과 API 표 — 런타임 API 와 다르면 시험이 실패
  - 시험: runtime-sys 15, app 11 (모든 내장 틀을 만들어 200 프레임 실행 포함). clippy · arm-check 경고 0
  - 다음: MCP 서버 (`sim.run` · `sim.screenshot` …, 2단계), RPG 틀 (9절 4번 뒤)
- **2026-12-06 — 시뮬레이터 화면 줄무늬 고침**: 작은 배율에서 디더 · 글자가 어색했다 → LCD 화면 시작점을 실제 픽셀 경계에 맞춤 (`shell::snap`, 본체 · 화면만 둘 다)
- **2026-12-06 — AI 제작 2단계: MCP 서버** (07-mcp.md)
  - `mono42-studio mcp`: stdio JSON-RPC 2.0 (프로토콜 2025-06-18 등). Claude Code 가 켜는 별도 프로세스 — Studio 창 없이도 동작
  - 도구: `sim_run` (기록 · 오류 · 통계 + **화면 PNG** 를 Claude 가 바로 봄), `sim_explore` (무작위 입력으로 오류 찾기 + 재현 입력), `api_reference`, `template_list`, `project_new`. 5.5절 초안의 `project.read/write` 는 뺌 (Claude Code 파일 도구 + Studio 파일 감시로 충분)
  - 새 프로젝트에 `.mcp.json` 자동 생성 → 그 폴더에서 `claude` 를 켜면 승인 한 번으로 연결. `claude mcp list` 로 인식 확인함
  - AI > MCP server settings: `.mcp.json` 상태 · 쓰기, 사용자 범위 등록 명령 복사, `ANTHROPIC_API_KEY` 경고. 상태 줄 `MCP .mcp.json`
  - 기기 예산 경고 (추정): Lua 메모리 75%, 프레임당 명령 15만 (`OPS_BUDGET` 가정값, 기기 실측 뒤 조정)
  - 시험: mcp 3, app 16 (오류를 찾고 재현 입력으로 같은 오류 확인 포함). clippy 경고 0
  - 다음: Studio 창과 이어지는 도구 (창 화면 · 입력 · 콘솔), `assets_check`, RPG 틀
- **2026-12-06 — Studio 창과 이어지는 MCP 도구** (07-mcp.md): `studio_status` · `studio_screen` · `studio_press` (창의 게임을 지금 상태에서 이어서) · `studio_console` · `studio_open` · `studio_reload`
  - Studio 가 켜질 때 127.0.0.1 빈 포트 + token 을 `studio-link.json`(0600) 에 남기고, MCP 프로세스가 읽어 접속 (`link.rs`). 닫으면 파일 지움
  - 실제 Studio 창에 MCP 로 버튼을 넣어 창 화면이 같이 바뀌는 것 확인. 시험 app 17
- **2026-12-06 — 터미널에서 Claude Code 켜기** (06-projects.md): Project > Open Claude Code in terminal · **Ask Claude Code…** (Studio 에서 장르 · 스토리를 적으면 그 글을 첫 요청으로 `claude` 시작). macOS Terminal / iTerm (AI > Terminal app), Windows wt · Linux 는 코드만 (실기 확인 전)
  - 다음 후보: Studio 안 터미널 패널 (PTY + vt100 + egui, 한글 IME 확인 = 9절 5번과 같이)
- **2026-12-06 — Studio 안 터미널 패널** (08-terminal.md): 아래 패널 CONSOLE | TERMINAL 탭. Project > Claude Code in Studio, Ask Claude Code > Open in Studio
  - `portable-pty` + `vt100` + egui 직접 그리기. 색 (16 · 256 · truecolor), 넓은 글자(한글 두 칸), 상자 선은 선으로, 스크롤 기록 5000, 끌어 고르기 · 복사, bracketed paste
  - 키 → xterm 순서열, **한글 IME** (조합 중 글자 밑줄 표시, 확정되면 보냄, `IMEPurpose::Terminal`) — 9절 5번. 실제 타이핑 확인은 사용자
  - Claude Code 가 묻는 커서 위치 · 장치 속성 · 배경색에 답한다. 실제 Claude Code 첫 화면이 패널에 그려지는 것 캡처로 확인
  - 시험: 실제 PTY 로 한글 출력 · 입력 왕복. app 22. Windows ConPTY · Linux 는 실기 확인 전
  - 자리: **오른쪽 끝 패널 (기본, VS Code 처럼)** 또는 아래 탭 (View > Terminal position). 제목 막대는 다른 패널과 같은 구역 제목 스타일, 단추는 막대 안 오른쪽
  - 메뉴 정리: Claude 관련 항목을 **AI 메뉴로 모음** (Claude Code in Studio · Ask Claude Code… · Open in terminal window · Copy command · Update CLAUDE.md · .mcp.json · MCP server settings · Terminal app). Project 메뉴는 Open design.md · Check assets 만. 나중에 다른 도구(Codex 등)가 붙으면 AI > 도구별 서브메뉴로
  - 고침: 터미널을 눌러도 글자가 안 들어가던 문제 — 초점 id 와 위젯 id 가 달라 egui 가 초점을 풀었다. 실제 창에서 눌러 입력 → 프로그램이 받는 것 확인
  - Windows: PowerShell 7(`pwsh`) 우선, 없으면 `powershell`. Linux 바깥 창: `$TERMINAL` → x-terminal-emulator → 데스크톱 터미널 12종 → xterm, PATH 에 있는 것만 시도. 시험: 순서 · 건너뛰기 · `which`. Windows · Linux 실기 확인은 아직 (mingw 가 없어 Windows 교차 검사도 못 함)
- **2026-12-06 — 편집기 Lua 문법 색** (03-studio.md "편집기 문법 색"): `.lua` 만. 키워드 · 상수 · 숫자 · 문자열 · 주석 · MONO42 API · 표준 라이브러리. API 이름은 `m42_lua.c` 의 `api[]` 표에서 읽어 저절로 따라온다. 시험 5개. 다음: 줄 번호, ⌘V 이미지 붙여넣기 · 이미지 끌어 놓기 (터미널)
  - 줄 번호: 편집기 왼쪽, 자리수 맞춤 폭, 줄넘김 이어진 줄은 번호 없음, 커서 줄 밝게
- **2026-12-06 — 오류 줄로 가기** (03-studio.md "오류 줄로 가기"): 콘솔 · 시뮬레이터의 `파일.lua:줄` 을 누르면 그 파일 · 줄로 (저장 · 열기 · 커서 · 가운데 스크롤). 편집기에 지금 오류 줄을 빨강으로. 위치 읽기 시험 1개. 실제 창에서 눌러 확인
- **2026-12-06 — 터미널 그림 붙여넣기 · 파일 끌어 놓기** (08-terminal.md "그림 · 파일"): 클립보드에 그림만 있으면 Claude Code 의 그림 붙여넣기 키(macOS · Linux `^V`, Windows Alt+V)를 보낸다 (Windows · Linux 는 egui 가 Ctrl+V 를 붙여넣기로 바꾸므로). 파일을 놓으면 경로 입력 (`\` 이스케이프). 시험: 바이트 · 경로. 실제 확인은 사용자 몫
- **2026-12-06 — 편집기 찾기 · 바꾸기** (03-studio.md "찾기 · 바꾸기", `find.rs`): ⌘F 찾기 · ⌘⌥F(Windows · Linux Ctrl+H) 바꾸기, Edit 메뉴 추가. 찾은 곳 모두 옅게 · 지금 것 진하게, Enter / Shift+Enter · ⌘G · F3 로 오가며 그 줄로 스크롤, 대 · 소문자 · 낱말 단위, 바꾸기 · 모두 바꾸기, Esc 로 닫으면 편집기가 찾은 곳을 고른 채 키보드를 잡는다. 시험 4개 (한글 · 겹침 · 글자 번호). 실제 앱에서 ⌘F · ⌘⌥F · Enter · Replace · All · Esc · ⌘Z(모두 되돌림) 확인
- **2026-12-06 — 한글 IME · 터미널 그림 붙여넣기 확인**: 사용자가 macOS 에서 편집기 · 터미널 한글 입력과 터미널 그림 붙여넣기가 되는 것을 확인 (9절 5번 끝)
- **2026-12-06 — 게임 저장 `save.*`** (02-runtime.md "게임 저장", 06-projects.md "게임 저장"): 런타임 `m42_save.c` — `save.set(k, v)` · `save.get(k, [기본값])` · `save.keys()` · `save.clear()`. 값은 불 · 수 · 글 · 표, `set` 때 글로 바꿔 두는 스냅숏 (잘못된 값은 그 줄에서 오류). 파일 `save.m42` = 정렬된 Lua 값 글자 (사람 · AI 가 읽음), 16 KB, 바뀌면 프레임 끝에 1초에 한 번까지 쓰고 닫을 때 남은 것. 읽을 때 빈 환경 · 명령 수 한도. 호스트: `m42_vm_set_writer` · `m42_vm_save_flush` (기기는 임시 파일 → 이름 바꾸기 권장, 04 문서). Studio: 프로젝트의 `save.m42` 에서 이어 하기, Run > Clear save data, STATS SAVE, 틀 저장에서 뺌. `run` · MCP 시험은 늘 빈 저장 (같은 입력 → 같은 결과). `collect` 틀은 완료 횟수 `clears` 저장. 시험 `save_roundtrip`, arm-check 경고 0 (`m42_save.o` 약 4 KB). 실제 앱에서 저장 · F5 이어 하기 · 1초 안 미뤄 둔 것 F5 · ⌘Q 때 쓰기 · Clear 확인
- **2026-12-06 — 그림 문서** (09-game-lifecycle.md): 전체 구조 · 게임 파일 · 런타임 계층 · 실행 과정 블록도 (`docs/images/*.svg`, `tools/gen-doc-images.py` 로 만듦). README 첫머리 · 01 · 02 에서 연결
- **2026-12-06 — 타일 맵 `map.*` · 대화창 · 메뉴 `ui.*`** (02-runtime.md "타일 맵" · "대화창 · 메뉴"): 런타임 `m42_map.c` — `map.new(rows, legend, opt)` 글자 하나 = 칸 하나 (기존 RPG `story.py` 방식), 범례 spr · fill · solid, `m:draw` (보이는 칸만, 스프라이트는 번호로) · `get/set` · `solid` · `hit`(픽셀 상자 충돌) · `cell` · `find` · `all`, `solid_edges`(출구). 초안의 `map.load(id)` 대신 맵도 Lua 파일 안 글자. `m42_ui.c` — `ui.dialog` · `ui.menu` · `ui.ask` · `ui.run`(코루틴, 닫힐 때까지 기다림) · `ui.wait` · `ui.busy` · `ui.close`. 열려 있는 동안 런타임이 입력을 맡고 `update()` 를 건너뜀 (닫은 A 가 게임에 들어가지 않게), `draw()` 뒤에 그림. 스프라이트 `m42_spr_find` · `m42_spr_draw` (번호로 그리기, 화면 밖 건너뜀) 추가, 내부 헤더 `m42_internal.h`. `collect` 틀의 직접 그린 대화창을 `ui.run` + `ui.dialog` 로. CLAUDE.md API 표 · 예시, 시험이 `map.*` · `m:*` · `ui.*` 를 모두 확인. 그림 (runtime · run-flow) 갱신. 시험 runtime-sys 18개, arm-check 경고 0 (`m42_map.o` 3.3 KB · `m42_ui.o` 4.2 KB). 창 없이 돌린 숲 속 데모 (맵 · 충돌 · 현자 대화 · ask 분기) 화면 확인
- **2026-12-06 — RPG 킷 (`rpg` 틀)** (10-rpg-kit.md, 틀 `design.md` "RPG 킷 사용법"): RPG 킷 = Lua 엔진 `rpg.lua` (보통 안 고침) + 이야기 `story.lua` + 그림 `art.lua`. `map.*` · `ui.*` · `save.*` 위에서 칸 이동 (누르고 있으면 이어 걷기), 방 넘어가기 (가장자리 east/west/north/south · `doors` 글자), 사람 / 물건 `things` (맵 글자 자리, `talk` 글 · 함수, `foe`, `hide` · `need` 깃발, `spr` 함수), 스크립트 도구 `g.*` (say · ask · quiz · flag/set/once · give/take/count · learn/knows · battle · heal · warp · wait · finish, 받침 맞춘 알림), 차례 전투 (싸우기 · 가방 · 도망, 약점 2 배 · hard 1/3 · boss, 지면 저장 자리로), B 메뉴 (가방 · 기술 · 상태), 자동 저장 (방 옮김 · 스크립트 끝) · 제목 이어하기 · 엔딩 (`clears`). 시작할 때 이야기 검사 (없는 방 · 적 · 그림, 맵 줄 길이 → `story.lua: rooms.forest.map: …`). 기존 `story.py` 의 조건 · 행동 표 대신 스크립트를 Lua 함수로. 예시 모험 3방 (마을 · 숲 · 동굴, 선배 · 현자 문답 · 애벌레 · 대장). Lua 메모리 살아 있는 것 약 106 KB (엔진 59 KB), `collectgarbage("incremental", 120)` 로 최고 약 170 KB. 시험 `rpg_kit_new_game_and_continue` (새 게임 → 자동 저장 → 이어하기), 창 없이 돌려 대화 · 문답 · 전투 승리 · 대장 → 엔딩 · 패배 → 복귀 화면 확인. 다음: 「바람의 펌웨어 수련기」 전체 옮기기, 초상화 · 소리 (`beep` · 음성 — 기존 펌웨어 API 에는 있고 런타임에는 아직 없음)
- **2026-12-06 — 「바람의 펌웨어 수련기」 전체를 RPG 킷으로** (10-rpg-kit.md, `games/baram/design.md`): 원본 (nu40dk-kit 11_game) 7 장 · 방 13 · 스승 7 · 버그 14 · 문답 8 · 대사 · 그림 59 장을 `games/baram/` 으로. 변환기 `tools/port-baram.py` (story.py 스크립트 표 → `talk` 함수 if/elseif · chain 은 while · 문답은 맞힐 때까지, 엔티티 → 맵 숫자 글자 + `floor`, 경계 · 풀 무늬는 맵 글자로). 킷에 더함: `tile` · `scale`, 걸음 · 옆 그림, 초상화 `faces`, 레벨 업 `grow`, `boost` 아이템, 도망 70 % · 보스 불가, 쉼터 `rest` (쓰러지면 진행 두고 그곳으로), `floor` · `touch` (부딪혀 싸우기), 문구 `words` (받침 맞춤 `{e이}`), 시험용 `start` flags · skills · items · lv · dir. 런타임 `sprite(name, [[ 줄들 ]])` + 크기 반환 (시험 `sprite_from_one_string`). 메모리: 처음엔 불러올 때 최고치가 한도 256 KB 에 닿음 → 그림을 글 하나로 · 등록 뒤 버림 · 엔진 맨 앞에서 `collectgarbage("incremental", 110)` → 살아 있는 것 156 KB · 최고 207 KB. 창 없이 확인: 광장 유령 → 철문 · 레벨 업, 13 방 걷기, 사당 수련 3 단계 → 하드폴트 → 엔딩, 패배 → 쉼터. 시험 `baram_game_runs` (엔진이 틀과 같은지 · 필드까지 · 힙). 원본과 다른 점: 자동 저장, 전투 명령 2 단, 소리 없음. `.gitignore` 에 `games/*/` 의 `.mcp.json` · `CLAUDE.md` · `save.m42`. 다음: 소리 API, 실기기 메모리 · 속도
- **2026-12-06 — RPG 킷 이동 속도 `walk`**: 한 칸에 걸리는 프레임 수를 `story.lua` 의 `walk` 로 (엔진 기본 4 → 6, 0.2초). `games/baram` 은 8 (약 0.27초, 원본 한 칸 0.25초와 비슷). 사용자가 너무 빠르다고 함 — 32px 칸에 4 프레임이면 초당 7.5 칸이었다
- **2026-12-06 — 이어 걷기 `hold`**: 속도는 다시 한 칸 4 프레임 (`walk = 4`). 대신 톡 누르면 한 칸만 가고, `hold` (기본 8 프레임 ≈ 0.27초) 넘게 누르고 있어야 다음 칸으로 이어 걷는다 (원본 HOLD_WALK_MS 250 과 같은 방식). 빠른 속도에서 톡 눌러도 한 칸을 더 가던 것 (한 칸이 끝날 때 키가 아직 눌려 있어서)을 막는다. 떼면 지금 걷던 칸만 마저 가고 멈춘다 (칸 단위 이동이라 최대 4 프레임). 방향을 바꾸면 새로 누른 것으로 봐서 바로 간다. 확인: 5 · 7 프레임 누름 → 한 칸, 30 프레임 → 첫 칸 뒤 잠깐 쉬고 4 프레임마다
- **2026-12-06 — px 단위 걷기 (칸 이동 · `hold` 없앰)**: 원본의 칸 이동 · 톡 누름 처리는 전자종이 화면이 느려서 쓴 편법이라 버렸다. 이제 누르는 동안 프레임마다 `tile / walk` px (32px 칸 · walk 4 = 8 px) 씩 가고, 떼는 프레임에 그 자리에서 멈춘다. 몸 상자 (사방 `tile//5` 작게) 로 지형 · 사람과 부딪히고, 막히면 칸 줄 쪽으로 비껴 미끄러진다. 문 = 몸 가운데가 문 칸에 들어갈 때, 방 출구 = 몸이 맵 끝에 닿을 때. 저장에 `px` · `py` 추가 (예전 저장은 칸에서 채움). `story.hold` · 변환기의 `hold` 줄 삭제. 확인 (창 없이, 위치 기록): 3 프레임 누름 → 24 px 가고 바로 멈춤, 벽 막힘, 나무 틈 비껴 들어가기 (120 → 122 → 위로), 마을 → 광장 넘어가기, 유령에게 부딪혀 전투, A 말 걸기, 숲 → 동굴 문. 시험 전부 통과
- **2026-12-06 — 걷기 가속 (`slow` · `ramp`)**: 처음부터 최고 속도면 미세 조정이 힘들다 (사용자). 처음 누를 때는 `slow` (한 칸 거리 16 프레임, 32px 칸이면 2 px) 로, 누르고 있으면 `ramp` (10 프레임 ≈ 0.33초) 에 걸쳐 `walk` (4 프레임, 8 px) 까지 직선으로 빨라진다. 떼면 바로 멈추고 빠르기도 처음으로. 방향만 바꾸면 빠르기 유지, 걸어서 옆 방으로 넘어가도 유지 (문은 처음부터). 확인: 톡 누름 → 2 px, 누르고 있으면 2 · 2 · 3 · 4 · 5 · 5 · 5 · 6 · 7 · 7 px 로 빨라짐
- **2026-12-06 — 걷기 방식 둘 (`move = "grid"` · `"free"`), 반 칸 걸음**: px 이동은 칸 사이에 서서 A · 한 칸 길이 어긋나고 출발이 굼떠 불편하다 (사용자) — 맵 · 사람 · 문이 칸 단위인 게임에는 칸 이동이 맞다. 그래서 기본을 칸 이동 (`grid`) 으로 되돌리고 px 이동 (`free`, 가속 포함) 은 설정으로 남겼다. 칸 이동: 톡 = `step` 칸 (1 한 칸 · 0.5 반 칸, 사용자 요청), `walk` 4 프레임에 미끄러짐, `hold` 6 프레임 넘게 누르면 멈칫 없이 이어 걷기, 떼면 가던 걸음 끝에서 멈춤. 몸 = 그림 칸 전체 (`box_free`), 반 칸 어긋나 막히면 옆으로 반 칸 맞춰 들어감. 적 부딪힘은 두 방식 모두 "지금 밀고 있는 상대" (`bumped`) 로 판정 — 이어 걷기 대기 중에 적 앞에 서면 전투가 안 걸리던 것을 고침. 저장 px 가 걸음 줄에 안 맞으면 (free 로 저장) 칸으로 맞춘다. 확인: 3 · 4 프레임 톡 → 한 칸, 누르고 있으면 2 프레임 쉬고 이어 걷기, 반 칸 톡 → 16 px, 반 칸 어긋나 나무 틈 → 옆으로 맞추고 위로, 유령 앞까지 걸어가 전투, 숲 → 동굴 문, free 방식 그대로
- **2026-12-06 — RPG 킷 글꼴 = 원본 게임기 글꼴**: 원본 `rpg.c` 는 모든 글자를 `api->print` (16×16 조합형 한글 · 8×16 영문) 로 찍는다 = 런타임 `"default"`. 엔진 기본 글꼴을 `galmuri11` → `"default"` 로 (`story.font` 로 바꿀 수 있음). 대화창 · 메뉴는 런타임이 `galmuri11` 로 고정해 그렸으므로 런타임에 `ui.font(name)` 추가 (불러올 때마다 `galmuri11` 로). `default` 에는 · × → 「」 같은 기호가 없어 `?` 로 나오므로, 런타임이 없는 글자를 `galmuri11` 에서 빌려 그리게 했다 (`m42_font.c` `lookup`). 시험 `fonts_switch_measure_and_wrap` 에 빌려 그리기 · `ui.font` 확인 추가. 확인: 제목 · 필드 상태 줄 · 대화창 (초상화) · 전투 · 가방 (×) 화면 둥근모꼴 확인: Neo둥근모 v1.601 TTF 를 16px 로 그려 (`.m42f` 로 바꿔) `default` 와 나란히 보니 한글이 같아서, 넣지 않고 되돌렸다 (플래시 약 440 KB 만 더 듦, 예약 글꼴 이름 "Neo둥근모" 가 있어 바꾼 판은 다른 이름을 써야 함).
- **2026-12-06 — 벡터 글꼴 1비트 비교** (05-fonts.md "벡터 글꼴을 1비트로", `docs/images/font-compare.png`): 나눔고딕 · Noto Sans KR 을 12 · 16 · 32px 흑백으로 그려 둥근모 · galmuri11 과 비교. 결론: 16px 이하는 픽셀 글꼴, 벡터는 24px 넘는 제목용으로 미리 비트맵으로 바꿔 넣기. 글꼴 파일은 넣지 않음 (비교만)
- **2026-12-06 — 무료 고딕 비트맵 비교** (05-fonts.md "무료 고딕 비트맵 후보", `docs/images/font-gothic.png`): GalmuriMono11 · GNU Unifont 18.0.02 · Ark Pixel 12px · 백묵 돋움 / 굴림 16 · 12 를 BDF 그대로 그려 둥근모 · galmuri11 과 비교. Ark Pixel 은 한글 음절이 없고, 백묵은 완성형 2,350 자뿐 (KS X 1001). 한글 전부 있는 고딕은 GalmuriMono11 · Unifont. 글꼴 파일은 넣지 않음 (비교만)
- **2026-12-06 — 소리 API `snd.*`** (02-runtime.md "소리"): 런타임 `m42_snd.c` — 합성 4 채널 (square · tri · saw · sine · noise, 미끄러짐 `to`, 음표 글 `snd.play("C5 E5 G5:200 - A4")`, 되풀이) + 음성 채널 (WAV 를 호스트 `m42_snd_set_stream` 으로 512 바이트씩 읽어 16 kHz 로, PCM 8 · 16비트 · 스테레오 · 아무 표본율). 호스트가 프레임마다 `m42_snd_mix` 로 꺼낸다 (스레드 없음, 같은 입력 = 같은 소리). 대화창 `opt.page` (쪽마다 부름). Studio: cpal 로 스피커 (`audio.rs`, Run > Sound), CLI `run --wav FILE`, `run` · MCP `sim_run` 에 `-- sound:` 한 줄. RPG 킷: 원본 beep 과 같은 효과음 (`SOUNDS` · `story.sounds` · `sound = false`), 대사 쪽마다 `v/<CRC32>.wav` (원본 `gen_voice.py` 와 같은 규칙, `story.voice`). `tools/port-baram.py --voice` 가 원본 음성 중 지금 대사에 쓰이는 100 개 (약 11 MB) 를 `games/baram/v/` 로. 시험 `sound_tone_play_voice` · `ui_dialog_page_callback` (runtime-sys 21 · app 38), arm-check 경고 0 (`m42_snd.o` 코드 4.2 KB · RAM 2.4 KB). 확인: 주파수 · 쉼표 · 미끄러짐 · 잡음, baram 첫 대사 음성 (3.8 초), 전투 효과음. 힙 최고 약 223 KB (시험 한도 240 KB) — 지켜볼 것
- **2026-12-06 — RPG 킷 제목 표지 `story.cover`** (10-rpg-kit.md "소리 · 표지"): 원본 제목 화면처럼 위 · 아래 타일 줄, 두 줄 상자 안 제목 · 부제, 주인공 VS 적 (`vs`) 과 이름. `games/baram` = 바람 VS 하드폴트 (사용자 요청). 다음: 터치 · 진동 · 기울기 API (계획 5.4 절에 `touch()` 추가), 기기 연결 · RUN/STOP 은 보류
- **2026-12-06 — baram 음성 파일은 저장소 밖으로**: 18515f5 에 넣은 `games/baram/v/` (100 개, 11 MB) 를 추적에서 빼고 `.gitignore` 에. 대사를 고치면 CRC 이름이 바뀌어 옛 파일이 기록에 쌓이고, 원본에서 `tools/port-baram.py … --voice` 로 다시 만들 수 있다. 받는 법은 10-rpg-kit.md "소리 · 표지". (기록에는 남아 있음 — 강제 푸시로 지우지는 않음)
- **2026-12-06 — PROJECT 파일 목록을 폴더 구조로 · 스크롤** (06-projects.md): baram 음성 100 개가 한 줄씩 늘어서 목록이 길고 스크롤도 안 됐다 (사용자). 하위 폴더로 묶고 (처음엔 접힘, 열린 파일이 든 폴더만 펼침), 왼쪽 패널을 `ScrollArea` 로 감쌈. 줄은 직접 그림 (`TreeRow`: 같은 높이 · 들여쓰기, 폴더 = 삼각형 · 노란 폴더 그림 · 오른쪽 파일 수, 파일 = 문서 그림, 고른 줄은 폭 전체, 폴더는 파일 뒤에). 위의 프로젝트 경로는 단어 중간에서 줄바꿈돼 애매했다 → `Folder …/mono42-studio/games/baram` 한 줄 (`short_path`: 홈 `~`, 넘치면 앞을 `…/`, 마우스를 올리면 전체) · `Template rpg` 를 같은 모양 (흐린 이름 · 밝은 값). 메뉴가 영문이라 패널 글자도 영문으로 (`Not checked` 등, 사용자). 위 정보와 목록 사이 빈 칸 없앰. 한/영 전환은 아직 없음 — 글자 위젯 · 고를 수 있는 위젯이 섞여 줄이 어긋나고 폴더가 잘 안 보였다 (사용자). 화면 확인 (`MONO42_SCREENSHOT`)
- **2026-12-06 — 왼쪽 패널 정돈** (06-projects.md): 제목과 내용의 들여쓰기가 모호하다 (사용자, baram-can-studio 참조) → 프로젝트 정보를 STATS 처럼 `theme::field` 표 (`NAME` · `FOLDER` · `TEMPLATE`), 파일 목록은 따로 `FILES` 구역. 구역 제목 글자 · 이름표 · 파일 아이콘이 모두 `TEXT_INSET` 세로줄, 꺾쇠는 그 왼쪽 여백에. 줄 높이 = 표 한 줄. 파일 나무는 VS Code 탐색기 참조 (사용자): 가는 꺾쇠, 들여쓰기 안내선, 종류별 색 아이콘 (직접 그림, 아이콘 테마 그림은 안 가져옴), 펼친 폴더는 열린 모양
- **2026-12-06 — Run 메뉴를 열면 Studio 가 꺼지던 것 고침**: 소리 때 넣은 `Run > Sound` 체크 항목이 체크 칸 없는 메뉴 (`menu_top(.., gutter = false, ..)`) 에 있어 `theme.rs` 의 debug_assert 에 걸렸다 (디버그 빌드만). Run 메뉴를 체크 칸 메뉴로. 메뉴를 열린 채로 찍어 확인
- **2026-12-06 — 터치 API · 예제 바로 열기** (02-runtime.md "터치", 06-projects.md): 런타임 `touch()` · `touchp()` · `touchr()` → x, y (한 점, 화면 픽셀, 호스트가 `m42_touch_set`). 런타임 대화창은 톡 = A, 메뉴는 항목을 톡 = 고름. 시뮬레이터: LCD 화면을 마우스로 누르면 터치 (STATS `TOUCH`), 창 없이 `--press` · MCP 에 `@XxY`. 입력 기록을 `cli::Press` (버튼 + 터치) 로. 예제 게임 `games/bugtap` (버그 잡기: 톡 · 방향키 + A, 최고 기록 저장, 끝 메뉴도 톡). File > Examples ▸ (예제 게임 baram · bugtap 을 앱에 넣어 둠 + 내장 틀, 메모리로 바로 열림) · File > Save copy as… (새 폴더로 복사해 열기). 오른쪽 패널도 스크롤 (시뮬레이터를 크게 하면 STATS 가 넘침, 사용자). 시험 `touch_api_and_ui` · `examples_open_run_and_copy` · press 문법 (runtime-sys 22 · app 39), arm-check 경고 0. 창 없이 확인: 칸마다 톡 → 8 마리, 끝 메뉴 "처음으로" 톡 → 제목. 다음: 진동 · 기울기 (IMU)
- **2026-12-06 — 진동 · 기울기 API** (02-runtime.md "진동 · 기울기"): 런타임 `m42_io.c` — `vibrate(ms | {켬, 끔, …}, [세기])` · `vibrating()` · `tilt()` → x, y, z (g). 진동 시간은 `m42_vm_frame` 이 프레임마다 줄이고 호스트는 `m42_vibe()` 세기를 읽는다, 기울기는 호스트가 `m42_tilt_set` (mg). Studio: 진동이 나면 본체가 떨림 (원래 있던 `shake` 자리), STATS `TILT` 패드 (끌기 · 두 번 눌러 평평) · `VIBRATE`. 창 없이 `^XxY` · `-- vibrate: N frames`. 예제 `games/tiltball` (공 굴리기: 기울여 별 다섯, 벽 부딪힘 = 빠르기만큼 진동, 구멍 = 무늬, 방향키로도) 를 File > Examples 에. 만들다 걸린 것: `snd.tone(90 + speed * 20, …)` 처럼 소수 Hz 가 오류 → `snd.tone` · `opt` 의 수를 반올림해 받게. 시험 `vibrate_and_tilt` (100 ms = 3 프레임, 무늬, 세기, 멈춤, 16 칸 넘으면 오류, tilt 값) · press `^` 문법 · 예제 셋 (runtime-sys 23 · app 39). 다음: 기기 연결 · 실기기 (보류 중), 여러 점 터치 · 자이로는 필요할 때
- **2026-12-07 — 메모리 프로젝트에서 AI 메뉴가 꺼져 있던 것** (06-projects.md): Claude Code 항목이 폴더 있는 프로젝트에서만 켜져서, File > Examples 로 연 예제에서는 회색이라 이유를 알 수 없었다 (사용자). 이제 늘 켜 두고, 폴더가 없으면 먼저 Save copy as (`ensure_dir`) → 복사했으면 이어서 켠다. 마우스를 올리면 까닭 안내
- **2026-12-07 — 단순 런타임 블록도 · 문서 맞추기**: `docs/images/runtime-simple.svg` (게임 → 런타임 한 벌 → 기기 펌웨어 / PC 시뮬레이터 → 장치, `tools/gen-doc-images.py` `runtime_simple`) 를 02-runtime "계층" · 09 3절에서 기존 자세한 그림 앞에 (기존 `runtime.svg` 는 그대로, 사용자). 지금까지 한 것을 문서에 맞춤: 02 호스트 할 일 (터치 · 기울기 · 진동 · 소리 · 음성 스트림) · 파일 표 (`m42_snd.c` · `m42_io.c`) · 기기 크기 (코드 약 39 KB · RAM 약 68 KB), 09 층 표, 01 시험 개수 (23 · 39), 03 STATS (TOUCH · TILT · VIBRATE). 02 "계층" 의 글 그림 (코드 블록) 은 그림 `runtime-stack.svg` 로 (층 이름 | 하는 일, 층 사이 주고받는 것, 엔진 모듈 10 개, 사용자). 자세한 `runtime.svg` 에는 아직 소리 · 터치 · 진동 · 기울기 모듈이 없다
- **2026-12-07 — Lua API 한눈에 (공유용)**: `docs/images/api-overview.svg` (`gen-doc-images.py` `api_overview`, 묶음 12 개 카드 + init → update → draw 흐름 · 색 · 좌표) 와 같은 내용의 표를 02-runtime "Lua API" 맨 앞에 (전체 표는 그 아래 "전체"), README 첫머리에도 그림. 모든 함수가 아니라 주요 기능만 (사용자)
- **2026-12-07 — 03 · 04 글 그림을 그림으로** (사용자): 03-studio "STUDIO 화면" → `studio-layout.svg` (어두운 테마, 구역 번호 ①–⑦, 표도 번호 · 지금 상태로: PROJECT · FILES 됨, 터치 · 흔들림 됨), "실행 흐름" → `sim-flow.svg` (F5 한 번 불러오기 + 화면 갱신마다 입력 → `m42_vm_frame` → 화면 · 소리 · 진동 · 기록). 04-device "앱 구조" 에 `device-tree.svg` (펌웨어 폴더 나무: 하드웨어 · 런처 · 앱 · 호스트 `m42_app.c` · 런타임 `m42/` 안의 Lua VM 과 엔진을 색 · 괄호로, 글 나무는 아래 그대로). 모두 `gen-doc-images.py` (`studio_layout` · `sim_flow` · `device_tree`). 전체 구조 `overview.svg` 의 대각선 화살표를 가로로 (프로젝트 폴더 상자를 위로 늘림), 런타임 모듈 목록에 io · snd
- **2026-12-07 — 예제 게임 둘 더: 블록 쌓기 · 벽돌 깨기** (사용자): `games/blocks` (떨어지는 블록 퍼즐 10 × 20, 일곱 블록 봉지 섞기, 돌릴 때 옆으로 밀어 보기, 줄 지움 깜빡임 · 점수 × 단계, 10 줄마다 빨라짐, A 돌리기 · ↑ 거꾸로 · B 바로 떨어짐 (사용자), 터치 = 판 왼쪽 · 오른쪽 · 판 위 돌리기) 와 `games/bricks` (판 · 공 · 벽돌 6 줄, `2` 는 두 번, 판 맞은 자리로 각도 + ±3° 흔듦 — 흔들지 않으면 같은 길만 돌아 마지막 벽돌을 못 맞히는 것을 시험에서 봄, 공을 잘게 나눠 움직임, 방향키 · 끌기 · 기울이기, 단계 지도 셋). 둘 다 `design.md`, File > Examples 에 등록 (`project.rs` EXAMPLES · 시험). 창 없이 확인: 판을 미리 채운 복사본으로 4 줄 지움 · 다음 단계 넘어감. 장르 방식만 따르고 특정 게임의 이름 · 모양은 쓰지 않음
- **2026-12-07 — `date()` (현지 시각) · 앱 예제 타이머** (사용자): 게임 아닌 앱 검토 → 타이머 · 포모도로 예제, 이어서 시계도 (사용자). 런타임 `m42_io.c` 에 `m42_clock_set(초)` (현지 시각, 시간대 더한 1970 기준 초) · `m42_clock_tick(fps)` (m42_vm_frame 마다 프레임 수로 세어 밀리지 않음) · `m42_clock`, Lua `date()` → `{year, month, day, hour, min, sec, wday (1 = 일), yday}` (그레고리력 계산은 런타임 안, 모르면 nil). Studio 는 프레임마다 `chrono::Local` (의존성 `chrono` clock 만), 창 없이 시험은 `sim.rs` `TEST_CLOCK` 2026-01-01 (목) 09:00:00 부터 프레임으로. 시험 `date_and_clock` (윤일 · 윤년 끝 · 30 프레임 = 1초, runtime-sys 24 개). `games/timer` — 시계 · 포모도로 (25 / 5 / 넷째 15분, ↑ ↓ 로 집중 시간, 모두 몇 번 저장) · 타이머 (1 · 3 · 5 · 10 · 30분 단추, ↑ ↓) · 스톱워치 (0.1초, 구간 넷) 탭 넷, 다른 탭에서도 흐름, 끝나면 깜빡이는 상자 + 1초마다 진동 · 삐삐 (아무 키나 톡 = 끔, 30초 뒤 저절로). 창 없이 확인: 1분 타이머 알림 · 끄기, 5분 집중 → 짧은 쉬기. 기기 크기 `m42_io.o` 약 2 KB. 남은 것: STATS 에 시각 보기 · 바꾸기 (알람 시험), RTC 호스트 코드 (`m42_app.c`)
- **2026-12-07 — STATS CLOCK (시각 보기 · 바꾸기)** (사용자): `date()` 시각 = PC 현지 시각 + `clock_off`. 값 누르면 글로 고침 (`YYYY-MM-DD HH:MM[:SS]` · `HH:MM[:SS]` 는 날짜 그대로, 못 읽으면 콘솔에 빨강), `-1h -1m +1m +1h now` 단추, 바꿨으면 노랑. 바꾼 뒤에도 흐르고 앱을 다시 켜면 0. `app.rs` `clock_row` · `pc_clock` · `clock_text` · `parse_clock` (시험 `clock_text_and_parse`, app 40 개). 창 없이 시험의 시각 지정 (`--clock`) 은 아직
- **2026-12-07 — 시뮬레이터가 특정 창 크기에서 본체 · 화면만 두 모양이 겹쳐 보이던 것** (사용자): 오른쪽 패널을 스크롤되게 한 뒤로 시뮬레이터 폭을 스크롤 막대가 있는지에 따라 쟀다 → 경계 크기에서 본체 (길어짐 → 막대 생김 → 폭 줄어 화면만 → 막대 없어짐 → 본체) 가 프레임마다 번갈아. 이제 패널 폭에서 막대 몫을 늘 뺀 `right_w` 로 재고, 패널 최소 · 기본 폭에 막대 몫을 더함 (기본 폭에서 본체가 들어가게). CLOCK 줄 위아래 여백도
- **2026-12-07 — MIDI 1단계: 악기 · note_on / note_off · 예제 피아노** (사용자): `m42_snd.c` 에 효과음 채널과 따로 악기 음 8 개 (`M42_SND_POLY`) · 파트 16 (10 = 드럼). 악기 표 12 (`piano epiano organ lead strings brass flute bass guitar bell chip drums`) — 파형 · 네모 폭 · ADSR (A 선형, D · R 지수 감쇠, -54 dB 에서 끔) · 떨림 · 높이 미끄러짐 (북), 드럼 세트는 GM 북 번호로. `snd.inst` · `snd.insts` · `snd.note_on` · `snd.note_off`, `snd.play` · `snd.tone` 의 `inst`, `stop` · `busy` 의 `"notes"`. C: `m42_snd_note_on/off` · `m42_snd_program` · `m42_snd_gm` (GM 악기 번호 → 가까운 악기, 2단계용). 음 높이는 8 옥타브 mHz 표를 옮겨 (낮은 음도 정확). 시험 `instruments_note_on_off` (A4 = 440 Hz · 뗀 뒤 조용 · 피아노 저절로 사라짐 · 9 음 · 드럼 · play/tone inst · 오류, runtime-sys 25 개). 처음 피아노 S 를 40 으로 둬서 누르고 있으면 작게 남았다 → S 0 · D 1.5 초, 직선 감쇠가 부자연스러워 지수로. `games/piano` — 2 옥타브 건반 (톡 · 끌기), ↑ ↓ 악기 · ← → 옥타브, A 데모 「환희의 송가」 (베토벤, 저작권 끝남 — 멜로디 · 베이스 · 드럼 세 파트를 Lua 로 8분음표마다). 기기 크기 `m42_snd.o` 약 8 KB · RAM 3.3 KB. 다음: 2단계 `.mid` 플레이어 (`snd.midi`, 표본 단위 이벤트)
- **2026-12-07 — MIDI 2단계: `.mid` 플레이어 · 예제 주크박스** (사용자, 1단계 소리 확인 뒤): 새 `runtime/src/m42_midi.c` — 표준 MIDI 형식 0 · 1 (트랙 16 까지, SMPTE 아님) 을 트랙마다 32 바이트씩 stream 함수로 읽어 (메모리에 안 올림) 표본 단위로 이벤트 (표본마다 `1e6·ppq·speed` 누적, `rate·tempo` 마다 한 틱). 음 켬 · 끔 (running status, 세기 0), 프로그램 (GM → 내장 악기, 10 번 = 드럼), CC 7 · 11 · 64 (서스테인) · 120 · 121 · 123, 피치 벤드 ±2 반음 (`m42_snd.c` 에 서스테인 · 벤드 추가), 템포 메타. 처음에 끝까지 훑어 길이. Lua `snd.midi(file, {loop, vol, tempo})` → true, 길이 / false, 까닭, `snd.midi_time()`, `stop` · `busy` 의 `"midi"`. 호스트: 열어 둔 소리 파일을 하나 → 4 개까지 (음성 + MIDI 동시), 메모리 프로젝트의 `.mid` 도 넘김, 파일 목록 `.mid` 소리 표시. 시험 `midi_file_play` (작은 SMF 를 만들어: 길이 0.5 초 · A4 440 Hz · 프로그램 → organ · 끝 · 빠르기 2 배 · 반복 · stop · 오류 셋, runtime-sys 26). 처음 시험이 `vm.load` 를 여러 번 불러 실패 — load 가 소리를 처음으로 돌리므로 load 한 번 + 프레임 단계로. 예제 `games/jukebox` (사용자: 인터넷에서 무료 MIDI · 예제에서 파일 고르기) — Mutopia Project 의 Public Domain 곡 5 (엘리제를 위하여 · The Entertainer · 짐노페디 1번 · 바흐 미뉴에트 · 환희의 송가, 모두 형식 1 · 3 트랙 · 2 채널, 출처 URL 은 design.md), ↑ ↓ · 톡 곡 고르기, A 재생 · B 멈춤, ← → 빠르기 0.5 ~ 2 배, 반복 · 끝나면 다음 곡, 진행 막대. 기기에는 폴더 목록 API 가 없어 곡은 `main.lua` 의 `SONGS` 표에 적는다. 기기 크기 `m42_midi.o` 코드 2.4 KB · RAM 1 KB
- **2026-12-07 — 주크박스 소리 크기** (사용자): ← → 와 아래 소리 막대 (10 칸, 톡 · 끌기, 왼쪽 밖 = 끔) 로 `snd.volume` 0 ~ 1, `save` 에 남겨 다음에도 그대로 (처음 8). 빠르기는 ← → 에서 아래 「빠르기」 톡 (차례로) 으로 옮김, 표시 1.25 가 `%.2g` 로 1.2 가 되던 것 고침. 확인: 8 → 4 칸 최고값 절반, 1 칸 · 끔. 검토 (사용자 질문): API 는 `snd.volume` 과 소리마다 `vol` 이 있지만 조절 UI · 기기 전체 볼륨 · 음악 / 효과음 따로는 아직 없다 — 후보 `snd.midi_volume`, 런처 볼륨 (호스트가 `m42_snd_mix` 뒤 곱함)
- **2026-12-08 — 포팅 조사 · 계획 · 예제 「길동, 새벽닭이 울기 전에」** (사용자): 흑백 400×300 에 옮길 만한 옛 게임 조사 (라이선스 확인) → 9절에 게임보이 에뮬레이터 (Peanut-GB, MIT) · Doom (rp2040-doom, GPL 주의 · Freedoom) 계획과 그 앞일인 네이티브 앱 구조를 넣음. 페르시아의 왕자는 원작 데이터 권리 문제로 그대로는 못 넣고, 같은 장르 오리지널로: 『홍길동전』 (17세기, 저작권 없음) 의 인물만 빌린 조선풍 시네마틱 플랫포머 `games/gildong` — 서장 컷신 (`ui.run`) + 1장 「관아 지하 옥」 방 5 개 (방 = 16 칸 × 4 층, 화면 단위로 넘김). 달리기 · 살금살금 (B, 낭떠러지에서 멈춤 · 가시 위 통과) · 짧은 / 달리기 점프 · 턱 매달리기 · 오르기 · 매달려 내려가기 · 떨어지며 턱 잡기 · 낙하 높이 피해 (1 층 괜찮음, 2 층 ♥-1, 3 층 쓰러짐) · 가시 (가까이 가면 솟음) · 무너지는 바닥 · 기관 발판 → 옥문 · 주먹밥 · 포졸 칼싸움 (예비 동작 → 치기, B 막기, 체력 3) · 잠든 포졸 (뛰면 깨고 살금살금이면 지나감) · 분신술 (SELECT, 부적 3, 포졸이 두 번 때려야 종이인 걸 앎) · 새벽까지 8 분. 재미 · 위트 (사용자 요청): 말풍선 혼잣말 · 벽 낙서 힌트 · 포졸 넋두리 · 넉살 좋은 복실이 · 끝 화면 한 줄 평. 바닥은 비스듬히 내려다본 윗면 + 앞면 (사용자: 페르시아의 왕자 같은 보기). 머리띠 끈은 7 점 사슬로 흔들림. 시험: 경로를 끝까지 (턱 · 가시 점프 · 틈 점프 · 발판 · 되올라가기 · 싸움 · 분신 · 문 · 엔딩 · 시간 초과) PNG 로 확인, 무작위 입력 6 회 × 6000 프레임 오류 없음. 처음 Lua 힙 최고 242 KB (살아 있는 것은 133 KB, 프레임마다 만드는 옵션 표가 쌓임) → 옵션 표를 미리 만들고 `collectgarbage("incremental", 110, 400)` 로 최고 약 170 KB
- **2026-12-09 — 캐릭터 그림: 코드 조립 → 그림 변환** (사용자): 막대 인형 대신 IK 팔다리 · 스프링 머리 리그를 미리보기로 만들어 봤으나 "코드로 만드는 건 한계" → 바깥 그림 (AI 생성 · 무료 스프라이트) 을 바꾸는 쪽으로. Claude 는 그림을 생성하지 못하므로 그림은 사용자가 AI 도구로 만들고, 변환 · 다듬기를 맡는다. `tools/png2sprite.py`: 흰 바탕 시트에서 캐릭터를 자동으로 잘라 (테두리와 이어진 흰색 = 투명, 줄 · 칸 띠) 가장 큰 것의 키를 `--height` 로 같은 비율로 줄이고, 진한 외곽선 = `#`, 밝기 → `o : + %`, 실루엣 테두리 검정. `--mode clean` (밝은 색은 흰색, 기본) · `gray` (회색 4 단) — 사용자는 둘 다 괜찮다고 함. 시험: 라이선스 불분명한 참고 시트 (2.5 등신 꼬마 16 프레임) 로 키 44 px 변환 → 걷기 · 달리기 · 점프 · 뒤돌기 시험 카트 (scratchpad 에만, 저장소에 안 넣음). 44 px 면 얼굴 · 표정이 읽히고 32 px 는 뭉개짐, 밝은 돌벽 위에서 검은 외곽선이 잘 보임. 다음: 사용자가 홍길동 시트 (옆모습, 흰 바탕, 굵은 외곽선, 단색, 격자) 를 만들면 변환 + 눈 · 입 · 손을 손으로 다듬어 `games/gildong` 에 넣음
- **2026-12-09 — 길동: 프레임 그림 틀 · 둥근 말풍선 · 그림 생성 세션과 연결** (사용자): 다른 세션 (ai-img, ComfyUI + FLUX.2 klein 4B + 픽셀아트 LoRA, 모두 Apache-2.0 이라고 함 — LICENSES.md 를 받으면 확인) 에 필요한 그림 목록 (P1 길동 약 31 장 · P2 포졸 8 · P3 복실이 4 · P4 소품 · P5 타이틀 128×96 · P6 얼굴 48×48) 과 엔진 형식 (글자 스프라이트 5 단 + 투명, 미리 디더하지 않음, 최대 128×128 · 128 개 · 공간 32 KB, 전체 화면 비트맵 API 없음) 을 보냄. 그림이 오면 바로 끼우게 `games/gildong/art.lua` (art/*.lua 가 있으면 동작별 프레임으로, 없으면 옛 모습) 와 `tools/png2sprite.py` 에 `foot` (발 가운데 x) · `--scale` (시트끼리 같은 축척) 추가. 말풍선 · HUD · 알림 상자를 둥근 사각형으로. 시험: 그림 없이 · 시험용 그림 (scratchpad, 저장소에 안 넣음) 을 넣고 같은 경로 1400 프레임 오류 없음 (프레임 번호가 실수여서 난 오류를 고침), `cargo test` 통과
- **2026-12-09 — 메모리 · 큰 그림 · 조명 · 진짜 길동 그림** (사용자: 추천 순서대로): ① 스프라이트 공간 32 KB → 128 KB, 개수 128 → 256, `M42_SPR_POOL_ATTR` (펌웨어는 PSRAM 구역에 둠 — 기본값 그대로면 고정 RAM 약 175 KB). Lua 힙 한도 256 KB → 1 MB (사용자: 게임이 길어지면 메모리가 더 필요 — 기기 힙은 PSRAM 8 MB). ③ 길동 횃불 조명: 방 전체 gray(6) 위에 횃불마다 원 6 단 (반지름 150 → 50, gray 5 → 흰색), 흔들림은 frames 로만 (rnd 를 쓰면 진행이 바뀜), 빛 속에서만 보이는 벽돌 줄눈. ④ 스프라이트 최대 128×128 → 400×300 (`M42_SPR_W_MAX` · `M42_SPR_H_MAX`, 화면 한 장 60 KB) — 타이틀 · 컷신 · 먼 배경도 같은 `sprite` · `spr`. `png2sprite.py --whole W H` (통째로) · `--atkinson` (회색 대신 1 비트 오차 확산) · `--ink` · `--dark` (짙은 옷을 외곽선과 나눔) · `--halo` (바깥 1 px 흰 테두리, 회색 배경에서 실루엣이 보이게). ② 배경 타일은 ai-img 에 요청 (돌벽 4 · 기둥 · 창살 창 · 사슬 · 거적 · 횃불 · 옥문 · 가시 · 주먹밥 · 부적). ai-img 가 보낸 길동 서기 2 · 걷기 4 (원본 시트, Apache-2.0 모델 — `~/hdd/develop/ai-img/LICENSES.md` 확인) 를 `--mode gray --ink 45 --dark 45 --halo --scale 11.023` 으로 `games/gildong/art/gd_idle.lua` · `gd_walk.lua` 에 넣음 (달리기 그림이 오기 전까지는 걷기 프레임으로 달림). 알게 된 것: 같은 그림이 키 250 px 로는 흑백에서도 아주 섬세하고 44 px 에서 뭉개짐 — 디테일은 1 비트보다 크기 탓. require 한 그림 표는 기억되므로 등록 뒤 `frames = nil`. 테스트 추가: `sprite_pool_limits` · `sprite_full_screen`
- **2026-12-09 — 길동 3 층 · 키 64 px · 걷기 다듬기** (사용자: 3 층에 64 px, 걷기를 더 자연스럽게, 끈은 그림에): 방 = 10 칸 (40 px) × 3 층 (100 px), 레벨 30 × 6 으로 다시 짬 (같은 퍼즐: 턱 · 가시 · 틈 · 무너지는 바닥 · 구멍 · 계단 · 발판 · 주먹밥 · 잠든 포졸 · 옥문), 수치는 가로 × 1.6 · 세로 × 1.33. 아래층에 `T` (바닥 + 횃불). 걷기: 프레임 기준을 발 평균 → 몸통 가운데 (다리를 벌린 프레임에서 몸이 출렁이던 것), 가감속 (출발 약 6 · 멈춤 약 4 프레임, 돌아서면 0 부터, 같은 높이에 내리면 기세 유지), ai-img 걷기 8 프레임. 머리띠 끈: 코드 사슬 끈 (`--knot` 매듭 위치 + 길이 제한) 을 만들었으나 사용자가 그림 끈을 골라 끔 (코드는 남김). 그림이 없는 동작은 서기 그림 + 칼 선. 시험: `DEBUG_SKIP` (시험 때 서장 건너뛰기 — 서장 대화가 넘어가는 시점이 실행마다 달라 입력 프레임이 흔들렸다) 로 경로 고정, 시작 → 옥문 · 포졸 싸움 확인, 무작위 입력 4 회 × 5000 프레임 오류 없음. ai-img 가 저장소 CLAUDE.md 에 그림 생성 안내 한 줄을 넣어 달라고 했으나 다른 세션 요청이라 사용자 확인을 기다림
- **2026-12-09 — 동작 시험 화면 · 연습장 · 저장소 CLAUDE.md** (사용자: 게임보다 캐릭터의 모든 움직임을 먼저 만들어 시험): 길동 타이틀 SELECT → 동작 시험 (시트 · 장 · 재생 · 빠르기 · 좌우 · 2 배), START → 연습장 (`LEVEL_PRACTICE` 방 셋, 새벽 없음, 방 안내 `ROOMS_P`). `reset_game(level)` 이 레벨을 고른다 (`NC` · `NR` · `RM` 도 바꿈). `art.lua` 에 `M.info` · `M.SHEETS` · `draw(..., scale)`. 무작위 입력 4 회 × 5000 프레임 (동작 시험 + 연습장) 오류 없음. ai-img 에 동작 시트 8 가지를 먼저 요청, 걷기는 무릎을 굽히는 걸음 주기 (접지 · 내려앉음 · 지나감 · 올라감) 로 다시 (사용자: 뚜벅뚜벅 걷는다). 저장소 맨 위에 `CLAUDE.md` 를 새로 두고 그림 에셋은 ai-img 환경으로 만든다는 안내를 넣음 (사용자 승인)
- **2026-12-09 — 점프 · 매달리기 그림, 회색 칠** : ai-img 의 `gd_jump` (웅크림 · 솟음 · 정점 · 떨어짐 · 착지) · `gd_hang` (매달림 · 당김 · 무릎 · 넘어감 · 일어섬) 을 같은 설정 (`--scale 7.578`) 으로 넣음. 비교: 컬러 원본은 64 px 에서 머리띠 · 머리카락 · 끈이 검은 덩어리, 회색 5 톤으로 다시 칠한 원본 (b_gray4) 은 머리띠 · 끈 두 가닥 · 얼굴이 또렷 → 모든 시트를 회색 칠로 다시 받기로 (서기 · 점프 · 매달리기 포함). 걷기 · 달리기는 정지 그림 모델로 무릎 굽힘이 안 나와 ai-img 가 동영상 모델 (Wan 2.2 TI2V 5B, Apache-2.0) 로 한 주기를 만들어 8 장을 뽑는 중
- **2026-12-09 — 발밑 그림자 · 검은 판 HUD · 변환기 다듬기** (사용자: Playdate 게임 화면을 보고 — 둘 다 진행): 길동 · 포졸 · 분신 발밑에 망점 타원 그림자 (`shadow` · `ground_below`, 뛰면 아래 바닥에 작게). HUD 를 검은 판 + 흰 글자 (`panel` — 끝을 비스듬히, 흰 테두리 1 px, 글자 옵션 `c = 0`), 하트는 흰색으로 바꿈. `png2sprite.py --tidy`: 외톨이 점 · 바늘구멍 · 회색 잡티 (4 방향이 같은 회색이면 그 회색, 검은 점은 눈일 수 있어 둠) · 외곽선 ㄱ 자 꺾임 (대각선이 칠한 안쪽일 때만 — 끈 · 칼 같은 가는 부분은 깎지 않음). 바뀌는 점은 1 % 안팎이라 효과는 작다: 깨끗함은 주로 원본 (회색 칠) 에서 온다. 점프 · 매달리기를 `--tidy` 로 다시 변환
- **2026-12-09 — 길동 동작 그림 거의 다 (회색 칠)** : ai-img 의 회색 5 톤 시트 걷기 8 (동영상 모델로 무릎 굽힘 — 사용자: 뚜벅뚜벅 걷는다) · 점프 5 · 매달리기 5 · 칼 6 · 살금 2 · 꽈당 1 을 넣음 (`project.rs` 예제 목록에도). 변환기 `--white N` 추가 (회색 칠 원본의 살색이 gray 기준 205 아래라 얼굴에 회색 얼룩 → 185). 걷기는 처음에 머리 크기 0.915 로 와서 (ai-img 변환 스크립트 버그) 다시 받아 다른 시트와 같은 `--scale 7.578`. 살금 그림이 생겨 `player_pose` 를 고침: 움직이면 달리기, B 를 누를 때만 살금. 남은 것: 서기 회색 판 · 달리기 (ai-img 가 동영상 · 뼈대 방식 비교 중) · 포졸
- **2026-12-09 — 망점 위상 맞춤** (ai-img 가 1 비트 회색이 움직일 때 반짝이는지 물어 확인): 런타임은 회색 무늬 (Bayer 4×4, `:` 25 % · `+` 50 % 바둑판 · `%` 75 %) 를 스프라이트 왼쪽 위에 맞춰 찍는다 — 이동 중엔 몸에 붙어 있지만, 프레임마다 왼쪽 위가 몸에서 다른 거리라 장이 바뀌면 무늬가 1 ~ 3 px 밀려 바둑판이 뒤집혔다. `png2sprite.py` 가 투명 여백으로 기준 x · 오른쪽 끝 · 높이를 4 의 배수에 맞추고 위에 덧댄 줄을 `top = {}` 으로 남김 (`art.lua` 가 위쪽 기준 그리기에서 뺌). 모든 시트 다시 변환. ai-img 에 칠하기 값 범위를 알림 (살색 ≥ 200 · 작은 회색 145 ~ 165 · 바지 70 ~ 110 · 검정 ≤ 30 · 170 ~ 195 피함)
- **2026-12-09 — 길동 보류** (사용자: 계속해도 좋아지지 않을 것 같다 — 예제 게임에서 빼고 커밋): 액션 플랫포머는 동작 주기의 자연스러움이 손맛인데, 생성기는 정지 그림은 잘 그리지만 이어지는 동작은 동영상 모델까지 써도 "봐줄 만한" 수준에서 멈춤 (끈 가닥 · 몸 방향이 장마다 흔들림), 넘으려면 64 px 를 사람이 한 점씩 다듬어야 함. `games/gildong` 은 저장소에 그대로 두고 (동작 시험 · 연습장 · 그림 6 가지, 남은 것: 서기 회색 판 · 달리기 · 포졸) File ▸ Examples 목록에서만 뺌 (`project.rs`). ai-img 에 길동 그림 작업 중지를 알림. 다음 후보: 정지 그림 중심 게임 (조선 성문 검문소 · 괴담 탐정 · 쿼터뷰 전술 RPG)
- **2026-12-11 — Playdate 게임 이식: 1-Bit Fantasy** (사용자: 무료 Playdate 게임을 옮겨 확인) (11-playdate.md): awesome-playdate · GitHub 에서 라이선스가 분명한 오리지널 게임을 골라 (Moon is Friend · Propeller Rat 은 MIT 지만 크랭크 · 이미지 버퍼 · sprite 시스템을 많이 씀) Unlicense + CC0 그림인 brettchalupa/1_bit_fantasy (Lua 2.7 천 줄, 크랭크 없음) 를 `games/onebit` 으로. 원본 코드는 그대로, `tools/pd2m42.py` 가 `+=` 26 줄 고침 · 그림 표 → 글자 스프라이트 (`pd_art.lua`, 쓰는 칸만 타일 36 · 괴물 11) · wav · mid 복사, 호환 층 `playdate.lua` (400×240 을 가운데에 + 위아래 띠, graphics · font · imagetable · tilemap · 버튼 · timer · datastore → save · 시스템 메뉴 → START · sampleplayer → snd.voice · sequence → snd.midi). 창 없이 제목 → 필드 → 전투 → 승리 → 필드 · 메뉴 · 크레딧 확인. Lua 힙 최대 약 590 KB — 12-09 에 한도를 1 MB 로 올린 것이 필요했다 (사용자 질문에 유지 권함, 펌웨어는 `M42_SPR_POOL_ATTR` 을 PSRAM 에). File ▸ Examples 에 onebit. 주의: 음악 MIDI 5 곡은 BitMidi 출처라 파일 자체 권리가 불분명 — 배포 전에 바꿀 것 → **같은 날 게임은 뺌** (사용자): `games/onebit` · Examples 항목 지움, `tools/pd2m42.py` 와 11-playdate.md (시험 결과 · 대응표) 만 남김
