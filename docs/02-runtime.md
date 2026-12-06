# 02. 게임 런타임 (C + Lua 5.4)

`runtime/` 은 **펌웨어(arm)와 PC 시뮬레이터가 같이 쓰는 C 소스 한 벌**이다. 시뮬레이터에서 되면 기기에서도 되게 하는 것이 목적이다.

## 계층

![런타임 계층](images/runtime.svg)

```
게임 스크립트 main.lua       init() · update() · draw()
        │  Lua API (아래 표)
m42_lua.c                    Lua VM · API 바인딩 · 힙 한도 · 명령 수 세기
        │
엔진 (C)                     m42_fb.c  m42_font.c  m42_spr.c  m42_btn.c  m42_log.c  m42_save.c
        │  프레임버퍼 · 버튼 상태 · 기록 · 저장 파일
호스트                       기기: 펌웨어 m42_app.c (04 문서)  /  PC: crates/app/src/sim.rs
```

규칙: **하드웨어 · OS 코드를 runtime/ 에 두지 않는다.** 호스트가 할 일은 셋뿐이다.

0. 파일을 읽고 쓰는 함수를 준다 — `m42_vm_set_reader(fn, ctx)` (require · 저장 읽기), `m42_vm_set_writer(fn, ctx)` (저장 쓰기). 없으면 require 는 실패, 저장은 VM 안에만
1. 프레임마다 버튼 상태를 넣는다 — `m42_btn_set(mask)`
2. `m42_vm_frame()` 을 부른다 (`update()` → `draw()`)
3. 프레임버퍼 `m42_fb()` 를 화면에 내보낸다
4. 끝내기 전에 `m42_vm_close()` (또는 `m42_vm_save_flush()`) — 미뤄 둔 저장을 쓴다

그림으로 보는 구조 · 실행 순서는 [09-game-lifecycle.md](09-game-lifecycle.md).

인스턴스는 하나(전역 상태)이고 한 스레드에서만 부른다. Rust 쪽은 `runtime-sys::Vm::lock()` 이 Mutex 로 지킨다.

## 파일

| 파일 | 내용 |
|---|---|
| `include/m42.h` | 공개 헤더. 모든 C 함수 · 상수 · 한도 |
| `src/m42_fb.c` | 1비트 프레임버퍼 (400×300, 한 줄 50바이트, MSB 가 왼쪽, **지금은 1 = 검정**), cls · pset · pget · line · rect · circ, 회색 디더 (Bayer 4×4) |
| `src/m42_font.c` | UTF-8 글자 출력 · 글꼴 등록부. 내장 `default`(영문 8×16, 한글 음절 16×16 조합형) + 등록한 `.m42f` (비례폭). 배율 · 테두리 · 줄바꿈 (05 문서) |
| `src/m42_font_data.h` | 글꼴 비트맵 (nu40dk-kit `hangul` 에서 자동 추출, 직접 고치지 않음) |
| `src/m42_spr.c` | 글자 격자 스프라이트: 정의 · 이름으로 그리기 · 좌우/상하 뒤집기 · 정수 배 · 회색 (한 점 4비트) |
| `src/m42_btn.c` | 버튼 상태 (btn · btnp), 난수 (xorshift32) |
| `src/m42_log.c` | 기록 고리 버퍼 (64줄 × 192자, 가득 차면 오래된 줄부터 버림) |
| `src/m42_lua.c` | Lua VM · API 바인딩 |
| `src/m42_save.c` · `m42_save.h` | 게임 저장 `save.*` (아래 "게임 저장") |
| `fonts/` | 내장 `.m42f` 글꼴 (Galmuri 9 · 11, OFL). `.c` 없음 — 호스트가 등록 |
| `lua/src/` | Lua 5.4.9 원본. 쓰지 않는 `lua.c luac.c linit.c liolib.c loslib.c loadlib.c ldblib.c` 는 뺐다 |

## Lua API (지금 되는 것)

생명주기: `init()` 은 불러올 때 한 번, 그 뒤 30 fps 로 `update()` → `draw()`. 셋 다 없어도 된다.
색 `c`: **0 = 흰색, 1 = 검정, `gray(n)` = 회색**. 생략하면 1 (`cls` 만 0). 좌표는 정수로 자른다. 화면 밖은 잘린다.

| 함수 | 설명 |
|---|---|
| `gray(n)` → 색 | 회색 색 값. `n` = 0 (흰색) ~ 16 (검정), 8 = 50%. 모든 그리기 함수의 색 자리에 쓴다 (아래 "회색 디더") |
| `cls([c])` | 화면 전체를 c 로 |
| `pset(x, y, [c])` / `pget(x, y)` | 점 찍기 / 읽기 (0 · 1) |
| `line(x0, y0, x1, y1, [c])` | 선 |
| `rect(x, y, w, h, [c], [fill])` | 사각형. `fill` 이 참이면 채움 |
| `circ(x, y, r, [c], [fill])` | 원 |
| `text(x, y, s, [c 또는 opt])` → 폭 | 글자 (바탕 투명). `opt` = `{c=, font=, scale=, outline=, wrap=}`. 가장 긴 줄의 폭(px)을 돌려줌 |
| `text_width(s, [opt])` → 폭, 높이 | 그리지 않고 크기만 |
| `font([name])` → 이전 이름 | 글꼴 바꾸기: `"default"` (16px) · `"galmuri9"` (12px) · `"galmuri11"` (16px). 자세한 것은 [05-fonts.md](05-fonts.md) |
| `font_height()` → px | 지금 글꼴의 줄 높이 |
| `sprite(name, rows)` | 스프라이트 정의. `rows` = 같은 길이 문자열 목록. `#` 검정, `o` 흰색(불투명), `:` 회색 25%, `+` 50%, `%` 75%, 그 밖(`.` 등) 투명. 최대 128×128 |
| `spr(name, x, y, [{flip=, flipy=, scale=}])` | 스프라이트 그리기. 없는 이름이면 오류 |
| `btn(k)` / `btnp(k)` | 누르고 있음 / 이번 프레임에 막 눌림. `k` = `"up" "down" "left" "right" "a" "b" "start" "select"` 또는 0~7 |
| `time()` / `frame()` | 불러온 뒤 지난 초 (프레임 수 ÷ fps) / 프레임 수 |
| `rnd([n])` | `n` 이 있으면 0 ~ n-1 정수, 없으면 0 ≤ x < 1 실수 |
| `log(fmt, ...)` / `print(...)` | 콘솔 기록. `log` 는 인자가 둘 이상이면 `string.format` |
| `save.set(k, v)` / `save.get(k, [기본값])` | 게임 저장 (기기를 꺼도 남음). 아래 "게임 저장" |
| `save.keys()` / `save.clear()` | 저장된 열쇠 목록 (정렬) / 모두 지움 |
| `require(name)` → 값 | 프로젝트 안 다른 Lua 파일 (`"story"` → `story.lua`, `"data.items"` → `data/items.lua`). 한 번만 실행. 파일은 호스트가 `m42_vm_set_reader` 로 준다 (06 문서) |

표준 라이브러리: `string` · `table` · `math` · `utf8` · `coroutine` · base (단 `dofile` · `loadfile` 없음).
없음: `io` · `os` · `package` · `debug` (게임은 파일 · OS 에 직접 닿지 않는다).

예시: 내장 틀 [`crates/app/assets/templates/collect/`](../crates/app/assets/templates/collect/) — 로봇을 움직여 별을 모으는 게임. 규칙 `main.lua` + 캐릭터 · 대사 `story.lua` (스프라이트 · 한글 · 버튼 · 난수 · 기록 · 회색 · 글꼴 · 대화창 · 말풍선 · require).

### 게임 저장 (2026-12-06)

```lua
function init()
  best = save.get("best", 0)            -- 없으면 기본값
end
-- 기록을 깼을 때만 (프레임마다 부르지 않는다)
if score > best then best = score; save.set("best", best) end
save.set("party", { "로보", "기어", hp = 12, pos = { x = 3, y = 4 } })
```

| 항목 | 내용 |
|---|---|
| 값 | `nil`(지움) · 불 · 정수 · 실수 · 글 · 표 (열쇠는 글 · 정수, 안에 같은 값들, 16단). 함수 · 무한 · NaN · 자기를 담은 표는 `save.set` 줄에서 오류 |
| 열쇠 | 글 1 ~ 64 바이트 |
| 스냅숏 | `save.set` 이 그 자리에서 값을 글로 바꿔 둔다 → 나중에 표를 고쳐도 저장은 그대로 (바뀌면 다시 `set`). `save.get` 은 부를 때마다 새 표 |
| 파일 | `save.m42` (`M42_SAVE_FILE`) — 사람이 읽을 수 있는 Lua 값 글자. 열쇠를 정렬해 같은 저장이면 같은 파일. 최대 16 KB (`M42_SAVE_MAX`) |
| 쓰는 때 | 바뀐 것이 있으면 **프레임 끝**에, 단 30 프레임(1초, `M42_SAVE_EVERY`)에 한 번까지만 (SD 를 아낀다). 남은 것은 `m42_vm_close` · `m42_vm_load` · `m42_vm_save_flush` 때 |
| 읽는 때 | `m42_vm_load` 가 스크립트보다 먼저 reader 로 읽는다. 빈 환경 · 텍스트 청크 · 명령 수 한도 안에서 돌린다 (파일 안의 `os.exit()` 나 끝없는 반복도 안전) |
| 깨진 파일 | 기록에 `save.m42: … starting empty` 를 남기고 빈 저장으로. 게임이 `save.set` 하기 전에는 덮어쓰지 않는다 |

파일 모양:

```lua
-- MONO42 save (save.set / save.get)
return {
  best = 120,
  party = {[1] = "로보", [2] = "기어", hp = 12, pos = {x = 3, y = 4}},
}
```

- 시험 (`runtime-sys` `save_roundtrip`): 스냅숏 · 기본값 · 지우기 · 한글 · 이스케이프 · 정수/실수 구별 · `math.mininteger` · 쓰기 간격(90 프레임에 3번) · 닫을 때 쓰기 · 안 되는 값 · 깨진/위험한 파일.
- 기기 코드 크기: `m42_save.o` 약 4 KB (arm-check).

### 회색 디더 (2026-12-06)

1비트 화면에서 점 배치로 회색을 낸다 (**공간 디더링**, Bayer 4×4 순서 디더, 17단계).

- `gray(n)` 은 4×4 칸 중 n 칸을 검정으로 한다. `gray(0)` = 흰색, `gray(8)` = 바둑판에 가까운 50%, `gray(16)` = 검정.
- 표는 nu40dk-kit `canvas.c` 의 `bayer4` 와 같다. 11_game 은 밝기(0 검정 ~ 255 흰색) 기준이고, 여기는 Lua 색과 맞춰 **어두운 정도** 기준이다.
- **도형 · 글자 · `cls`**: 무늬가 화면 좌표에 고정된다 → 붙은 도형끼리 무늬가 이어진다.
- **스프라이트**: 무늬가 스프라이트 원점에 고정된다 → 움직여도 무늬가 따라가고 기어가지 않는다. 같은 스프라이트는 어디에 그려도 같은 모양.
- 스프라이트는 한 점을 4비트로 담는다 (코드 0 투명 · 1 흰색 · 2~4 회색 · 5 검정). 128×128 = 8 KB.
- 비용: 픽셀마다 4×4 표 비교 한 번. 회색 `cls` 는 줄마다 한 바이트 무늬로 채운다.
- 4.2″ 400×300 (약 120 dpi) 이라 가까이서는 점이 보인다. 시뮬레이터 화면도 같은 1비트라 기기 느낌 그대로.

TODO — **시간 디더링** (프레임마다 점을 번갈아 켜 진짜 중간 밝기): RLCD 의 갱신 속도 · 반응에 따라 깜빡임이 보일 수 있어 기기에서 실험 뒤 결정. ST7305 에 하드웨어 회색 단계가 있는지도 데이터시트로 확인.

### 아직 없는 것 (00-handoff 5.4절 초안의 나머지)

`spr` 의 에셋 파일 불러오기, `map.load / room:draw / room:walkable`, `sfx / tone / voice`, `save.set / save.get`, `vibrate / tilt`, `ui.dialog / ui.menu`.

## 한도 · 안전장치

| 항목 | 값 | 넘으면 |
|---|---|---|
| Lua 힙 | 256 KB (`M42_HEAP_LIMIT_DEFAULT`) | Lua 메모리 오류 → 게임 멈춤 |
| 프레임당 Lua 명령 | 2천만 (`M42_FRAME_INSTR_MAX`, 1000 단위로 셈) | `frame too long ... (endless loop?)` 오류 → 멈춤 |
| 스프라이트 | 128개, 비트맵 공간 32 KB (한 점 4비트) | `sprite '...': no room` 오류 |
| 저장 | 16 KB (`M42_SAVE_MAX`) | `save is full` 오류 |
| 스크립트 | 텍스트 청크만 (`luaL_loadbufferx` mode `"t"`) | 바이트코드는 거부 |

- 오류는 줄 번호와 스택 추적을 담아 기록에 `ERROR ...` 로 남고, VM 은 다시 불러올 때까지 멈춘다.
- **난수는 불러올 때마다 같은 씨앗**으로 시작한다. 같은 입력이면 같은 결과 → 입력 기록 재생 · 자동 시험(MCP `sim.run`)이 재현된다.
- 명령 수는 STATS 의 `LUA OPS` 로 보인다 (최근 1초 평균 · 최대). 기기 프레임 시간 추정(`sim.budget`)의 바탕이 될 값.

## 호스트 설정 `m42_config.h`

`m42.h` 는 include 경로에 `m42_config.h` 가 있으면 먼저 읽는다 (시뮬레이터에는 없음 → 기본값).
펌웨어는 이 파일로 다음을 바꾼다.

| 매크로 | 기본 | 용도 |
|---|---|---|
| `M42_REALLOC(p, n)` / `M42_FREE(p)` | `realloc` / `free` | Lua 힙 할당기. 기기에서는 PSRAM 할당기 |
| `M42_HEAP_LIMIT_DEFAULT` | 256 KB | Lua 힙 한도 |
| `M42_SPR_MAX` / `M42_SPR_POOL_BYTES` | 128 / 32 KB | 스프라이트 개수 · 비트맵 공간 |
| `M42_LOG_LINES` / `M42_LOG_LINE_MAX` | 64 / 192 | 기록 버퍼 |
| `M42_FONT_MAX` | 8 | 등록할 수 있는 글꼴 수 |

## 기기용 크기 (tools/arm-check.sh, arm-none-eabi-gcc 15.3, `-Os`)

| 부분 | 코드 (flash) | 고정 RAM |
|---|---|---|
| 런타임 | 약 21 KB (그중 `default` 글꼴 14 KB). Galmuri `.m42f` 는 따로 (05 문서) | 약 65 KB (화면 15 KB · 스프라이트 37 KB · 기록 12 KB) |
| Lua 5.4.9 | 약 90 KB | — (힙은 실행 중 할당) |

경고 0 으로 컴파일된다. pico-sdk 없이 컴파일만 하므로 링크 · 실제 동작은 기기가 나온 뒤 확인한다.

## 정할 것 (00-handoff 6절)

- **fb 비트 뜻**: 지금 1 = 검정. 런처 `app_api_t` 는 1 = 흰색 → 하나로 맞춘다 (04 문서)
- **`LUA_32BITS`**: 지금 Lua 기본(64비트 정수 · double). RP2350 FPU 는 single 만이라 기기에서 double 은 느리다. 바꾸면 시뮬레이터와 기기를 **같이** 바꾼다
- **함수 이름**: 지금 `m42_text` (snake_case). 펌웨어 규칙(`m42Text`)으로 바꿀지
