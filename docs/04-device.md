# 04. 기기 쪽 구조 (안)

첫 보드가 나왔고, 펌웨어는 mono42 저장소 `firmware/` 에서 만들고 있다 (pico-sdk 2.3.0 · FreeRTOS SMP · RP2350B 300 MHz · PSRAM 8 MB). 런타임 이식은 펌웨어 50 단계다. 여기는 정한 구조와 런타임이 들어갈 자리다.

## 펌웨어 구조: rp2350-pico2 그대로

경로: `/Users/hancheol/hdd/git/rp2350-pico2/firmware/rp2350-pico2-fw`

| 항목 | 내용 |
|---|---|
| 빌드 | pico-sdk CMake. `GLOB_RECURSE ap/*.c ap/*.cpp common/*.c hw/*.c` — **폴더 안 .c 는 모두 빌드** |
| 계층 | `bsp` → `hw` (driver, `hw_def.h` 의 `_USE_HW_xxx` 로 켜고 끔) → `ap` (응용) · `common` |
| 진입 | `main()` → `hwInit()` → `apInit()` → `apMain()` |
| 이름 | 모듈 접두 camelCase (`cliOpen`, `ledToggle`, `millis`) |
| 옵션 | C11, `-Wall -Wno-format -Wno-unused-function -Wno-maybe-uninitialized` |

같은 구조의 다른 예: nu40dk-kit `firmware/11_game/nu40dk-kit-game` (Zephyr 빌드, 계층 · 이름 규칙 같음, `GLOB_RECURSE src/ap/modules/*.c`).

## 앱 구조: 런처 + 앱 (11_game 방식)

![기기 펌웨어 폴더 구조](images/device-tree.svg)

- **런타임** = mono42-studio 의 `runtime/` — 펌웨어에 복사하지 않고 고정 커밋으로 받아 빌드한다 (아래 「런타임 가져오기」). 그 안에서 `m42_lua.c` + `lua/` 가 Lua VM, 나머지 `m42_*.c` 가 **엔진** (하드웨어를 모른다).
- **호스트** = `ap/modules/ui/app/game/m42/` — `m42_game.c` (게임 스레드 · 카트 실행) · `m42_host.h` · `m42_config.h` · `m42.cmake` · 시험 실행기 `m42_bench.c` (CLI `m42 bench`) · `m42_assets.S.in`. 런타임과 펌웨어(런처 경계 `game.h` · `hw/driver`)를 잇는다. 「화면을 차지하면 `ui/app`」 규칙에 따라 2026-12-18 에 `ap/modules/game/` 에서 옮겼다 (mono42 7105e41). PC 에서는 이 몫을 Studio 의 `sim.rs` 가 한다.
- VM 은 코어 1 의 게임 스레드에서 돈다. `m42_*` 는 모두 그 스레드에서만 부르고 (`m42_snd_mix` 도), `m42_vm_interrupt` 만 타이머 인터럽트에서 부른다 (코어 1 의 알람, 프레임 동안만 켬).
- 게임 카트는 펌웨어에 없고 microSD `/games/<id>/` 에 있다.

짧게 (글자):

```
ap/modules/ui/
 ├─ launcher/      (52) MAIN / EMUL / GAMES / SETTINGS / INFO, 게임 중 PAUSE
 ├─ gfx/           그리기
 └─ app/game/
     ├─ game.h     런처 ↔ 게임 경계 (app_api.h 는 네이티브 앱 56 단계 때로 미룸)
     ├─ m42/       (50 · 53) m42_game.c 게임 스레드 · m42_bench.c · m42_host.h
     │             m42_config.h · m42.cmake · m42_assets.S.in
     └─ gb/        (56) Game Boy 에뮬레이터 (자리는 그때 정함)

firm-sdk/upstream/mono42-studio/   ← 고정 커밋으로 받은 runtime/ · games/ · tools/pico-bench/ (.gitignore)
```

괄호 안 숫자는 펌웨어 단계 번호다.

### 런타임 가져오기 (복사하지 않음)

- mono42 `firmware/firm-sdk/upstream.json` 에 mono42-studio 커밋을 고정한다 (처음은 `e489383`, 27 fps 기준).
- `firm-sdk/tools/fetch_upstream.py` 가 sparse 로 `runtime/` · `games/` · `tools/pico-bench/` 만 `firm-sdk/upstream/mono42-studio/` 에 받는다 (git 에 넣지 않음).
- 같이 개발할 때는 `cmake -DM42_RUNTIME_DIR=~/hdd/git/mono42-studio/runtime` 로 이 저장소의 작업 트리를 바로 쓴다.
- 빌드: `runtime/src/*.c` · `runtime/lua/src/*.c` 전부 (`LUA_32BITS` 는 시뮬레이터와 같게 0). 글꼴 `runtime/fonts/*.m42f` (약 400 KB) 는 펌웨어가 플래시에 넣고 `m42_font_add` 로 등록한다.
- 런타임 코드는 펌웨어 쪽에서 고치지 않는다. 고칠 것이 생기면 이 저장소에서 고치고 고정 커밋을 올린다.

### 11_game 의 경계 (`app_api.h`) — MONO42 는 지금 `game.h`, `app_api.h` 는 네이티브 앱 (56) 때

- 런처가 앱에 `app_api_t` 구조체(함수 포인터 표)를 넘기고, 앱은 펌웨어 함수를 직접 부르지 않는다. 경계가 이것뿐이라 나중에 앱을 별도 바이너리로 떼기 쉽다.
- 들어 있는 것 (11_game 판): 화면 크기 · `fb`(1bpp, 비트 1 = 흰색 — MONO42 판은 1 = 검정, 아래 「맞출 것」) · `scratch` RAM, 키 읽기, 화면 갱신(e-paper 모드), 사각형 · 글자 출력, beep · 음성 WAV, millis · delay · log.
- 앱 정의: `app_def_t { name, main(api) }` — `main` 이 끝나면 런처로 돌아온다. 런처는 `app_list[]` 에서 골라 `runApp()`.

### Lua 카트 실행기 `m42_game.c` (게임 스레드)

```
main(api):
  SD /games/<id>/cart.json 읽기 → entry(main.lua) 읽기
  m42_vm_set_reader(카트 폴더에서 읽는 함수)   (require "story" → /games/<id>/story.lua, 저장 → /games/<id>/save.m42)
  m42_vm_set_writer(카트 폴더에 쓰는 함수)     (save.m42: 임시 파일에 쓰고 이름 바꾸기 — 쓰다 전원이 꺼져도 앞 저장이 남게)
  m42_vm_load(src)                         (힙은 m42_config.h 의 PSRAM 할당기)
  loop (cart.json 의 fps):
    api 버튼 8개 → m42_btn_set(mask)
    m42_vm_frame()                          (update · draw)
    m42_fb() → api->fb → api->refresh()
    m42_log_pop → api->log
    PAUSE 조합키면 런처 메뉴 (RESUME / QUIT …)
  m42_vm_close() → return (런처로)        (미뤄 둔 저장을 쓴다. 배터리 부족 · 전원 끄기 때도 먼저 부른다)
```

- GAMES 목록 = 펌웨어에 들어간 네이티브 앱 + SD 의 Lua 카트(`/games/*/cart.json`).
- 시뮬레이터는 `m42_game.c` 몫(프레임 돌리기)만 Rust(`sim.rs`)로 하고, 런타임은 같은 소스.
- 펌웨어 쪽 `m42_config.h` (`ap/modules/ui/app/game/m42/`) 를 include 경로에 두면 할당기 · 버퍼 크기가 바뀐다 (02 문서). 펌웨어는 `M42_COUNT_INSTR 0` · `M42_REALLOC`/`M42_FREE` 를 두 단계 할당기 (SRAM 몫 먼저, 모자라면 PSRAM, TLSF) 로 · `M42_SPR_POOL_ATTR` 를 둔다.

## 맞출 것

| 항목 | 지금 | 할 일 |
|---|---|---|
| **fb 비트 뜻** | **정함 (2026-12-18)**: 런타임 형식 그대로 (1 = 검정, 바이트 MSB 가 왼쪽) | 기기 LCD 드라이버 (펌웨어 31 단계) 가 이 형식을 바로 받고, 런처 · 게임 경계도 1 = 검정. 런타임은 바꾸지 않음 |
| **런처 ↔ 게임 경계** (`game.h`, `app_api_t` 는 56 때) | 키 OK / BACK 두 개, e-paper 갱신 모드. 버튼은 펌웨어 51 단계에서 맞춤: `buttonGetData()` 비트 = `m42_btn_set` 마스크 | 버튼 8개 (up down left right a b start select), RLCD 일반 갱신 · TE 동기, 진동 · IMU · 소리 믹서 |
| **PAUSE** | 11_game: Xbox 버튼 / BTN4 길게 | MONO42 는 메뉴 버튼이 없음 → Select+Start 길게 등 조합키, 런처가 맡음 |
| **Lua 숫자** | 64비트 정수 · double | `LUA_32BITS` 검토 (M33 FPU 는 single 만). 바꾸면 시뮬레이터도 같이 |
| **메모리** | 런타임 고정 RAM 약 64 KB + 스프라이트 공간 128 KB, Lua 힙 1 MB | 화면 버퍼는 SRAM, Lua 힙 · 스프라이트 공간 (`M42_SPR_POOL_ATTR`) · 큰 에셋은 PSRAM (00-handoff 8절) |

## 화면 갱신과 게임 빠르기 (2026-12-16)

- LCD (ST7305) 갱신은 설정 26.5 Hz, 첫 보드 실측 **26.7 Hz** (한 장 약 37.5 ms). 칩이 고를 수 있는 값은 16 / 26.5 / 32 / 53 Hz 뿐이고 53 Hz 는 검정이 흐려져 쓰지 않는다. TE 동기로 갱신마다 한 장씩 보내면 찢어지지 않는다 (mono42 저장소 `firmware/docs/31-lcd.md`).
- 그래서 **게임 기준은 27 fps** — 갱신마다 한 프레임이라 움직임이 고르다. (30 fps 를 그대로 두면 초당 3 장쯤 화면에 안 나와 가끔 튄다.)
- `fps` 는 정수라 실제 (26.7) 와 약 1 % 다르다. 기기에서는 소리를 I2S 가 필요로 하는 만큼 만들고, `date()` 시계는 RTC 로 가끔 맞춘다. 게임 안에서 정확한 시간이 필요하면 `date()` 의 초와 맞춘다 (`games/timer` 의 `elapsed`).
- 게임은 `fps()` 로 읽어 초 · 빠르기를 정한다.

## 기기 하드웨어 (00-handoff 3절 요약)

RP2350B (M33 ×2, 150 MHz, SRAM 520 KB) · 플래시 16 MB · PSRAM 8 MB · RLCD ST7305 400×300 1비트 (SPI1, TE GPIO35) · 버튼 8개 · MAX98357A I2S · 진동 · IMU · RTC · 연료 게이지 · microSD (PIO 4비트) · nRF52840 · USB-C CDC.
