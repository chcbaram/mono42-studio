# 02. 게임 런타임 (C + Lua 5.4)

`runtime/` 은 **펌웨어(arm)와 PC 시뮬레이터가 같이 쓰는 C 소스 한 벌**이다. 시뮬레이터에서 되면 기기에서도 되게 하는 것이 목적이다.

## 계층

한눈에 — 게임은 Lua API 만 부르고, 런타임 (C) 은 기기 · PC 가 같은 소스 한 벌이며, 하드웨어는 호스트가 맡는다.

![런타임 계층 (간단히)](images/runtime-simple.svg)

자세히 — 모듈 · 호스트 함수까지:

![런타임 계층](images/runtime.svg)

층마다 하는 일과 층 사이에 주고받는 것:

![런타임 층과 주고받는 것](images/runtime-stack.svg)

규칙: **하드웨어 · OS 코드를 runtime/ 에 두지 않는다.** 호스트가 할 일은 이것뿐이다.

0. 파일을 읽고 쓰는 함수를 준다 — `m42_vm_set_reader(fn, ctx)` (require · 저장 읽기), `m42_vm_set_writer(fn, ctx)` (저장 쓰기), `m42_snd_set_stream(fn, ctx)` (음성 WAV · MIDI 를 조금씩). 없으면 require 는 실패, 저장은 VM 안에만, 음성은 "no file"
1. 프레임마다 입력을 넣는다 — 버튼 `m42_btn_set(mask)`, 터치 `m42_touch_set(down, x, y)`, 기울기 `m42_tilt_set(x, y, z)` (mg, 바뀔 때만이라도), 시각 `m42_clock_set(초)` (처음과 가끔)
2. `m42_vm_frame()` 을 부른다 (`update()` → `draw()`)
3. 프레임버퍼 `m42_fb()` 를 화면에, `m42_vibe()` 세기를 진동 모터에, `m42_snd_mix(buf, 16000 / fps)` 소리를 스피커에 내보낸다
4. 끝내기 전에 `m42_vm_close()` (또는 `m42_vm_save_flush()`) — 미뤄 둔 저장을 쓴다

그림으로 보는 구조 · 실행 순서는 [09-game-lifecycle.md](09-game-lifecycle.md).

인스턴스는 하나(전역 상태)이고 한 스레드에서만 부른다. Rust 쪽은 `runtime-sys::Vm::lock()` 이 Mutex 로 지킨다.

## 파일

| 파일 | 내용 |
|---|---|
| `include/m42.h` | 공개 헤더. 모든 C 함수 · 상수 · 한도 |
| `src/m42_fb.c` | 1비트 프레임버퍼 (400×300, 한 줄 50바이트, MSB 가 왼쪽, **지금은 1 = 검정**), cls · pset · pget · line · rect · circ · poly, 회색 디더 (Bayer 4×4). 가로줄 · 글자 · 스프라이트는 바이트 단위 (`m42_fb_span` · `m42_fb_bits`) |
| `src/m42_font.c` | UTF-8 글자 출력 · 글꼴 등록부. 내장 `default`(영문 8×16, 한글 음절 16×16 조합형) + 등록한 `.m42f` (비례폭). 배율 · 테두리 · 줄바꿈 (05 문서) |
| `src/m42_font_data.h` | 글꼴 비트맵 (nu40dk-kit `hangul` 에서 자동 추출, 직접 고치지 않음) |
| `src/m42_spr.c` | 글자 격자 스프라이트: 정의 · 이름으로 그리기 · 좌우/상하 뒤집기 · 정수 배 · 회색 (줄마다 비트 평면 3 장) |
| `src/m42_btn.c` | 버튼 상태 (btn · btnp), 터치 (touch · touchp · touchr), 난수 (xorshift32) |
| `src/m42_log.c` | 기록 고리 버퍼 (64줄 × 192자, 가득 차면 오래된 줄부터 버림) |
| `src/m42_lua.c` | Lua VM · API 바인딩 |
| `src/m42_map.c` | 타일 맵 `map.new` (아래 "타일 맵") |
| `src/m42_iso.c` | 아이소 블록 세상 `iso.new` (아래 "아이소 세상") |
| `src/m42_cam.c` | 3D 카메라 `cam.new` (아래 "3D 카메라 · 굵은 선") |
| `src/m42_ui.c` | 대화창 · 메뉴 `ui.*` (아래 "대화창 · 메뉴") |
| `src/m42_save.c` | 게임 저장 `save.*` (아래 "게임 저장") |
| `src/m42_snd.c` | 소리 `snd.*`: 합성 4 채널 + WAV 음성 채널 + 악기 음 8 개, `m42_snd_mix` (아래 "소리") |
| `src/m42_midi.c` | MIDI 파일 재생 `snd.midi` · `snd.midi_time` (아래 "MIDI 파일 재생") |
| `src/m42_io.c` | 진동 `vibrate` · 기울기 `tilt` (아래 "진동 · 기울기") |
| `src/m42_net.c` | 기기 둘이 같이 `net.*`: 프레임 맞추기 · 어긋남 검사 ([15-net.md](15-net.md)) |
| `src/m42_internal.h` | 맵 · 대화창 · 저장 · 소리 · 진동을 m42_lua.c 에 잇는 내부 헤더 (`m42_*_open`) |
| `fonts/` | 내장 `.m42f` 글꼴 (Galmuri 9 · 11, OFL). `.c` 없음 — 호스트가 등록 |
| `lua/src/` | Lua 5.4.9 원본. 쓰지 않는 `lua.c luac.c linit.c liolib.c loslib.c loadlib.c ldblib.c` 는 뺐다 |

## Lua API (지금 되는 것)

한눈에 (주요 기능만 — 공유용. 전체는 아래 표):

![MONO42 Lua API 한눈에](images/api-overview.svg)

| 묶음 | 주요 함수 | 무엇 |
|---|---|---|
| 그리기 | `cls` `pset` `line` `rect` `circ` `poly` `stroke` `fog` `clip` `screen_save` `screen_load` `pattern_origin` `gray` | 400×300 1비트 화면, 회색 17단계 (디더) |
| 글자 | `text` `text_width` `font` | 한글 16×16 · 영문 8×16, 글꼴 3종 · 배율 · 테두리 · 줄바꿈 |
| 스프라이트 | `sprite` `spr` | 글자 격자로 그리는 그림, 뒤집기 · 정수 배 · 회색 |
| 버튼 | `btn` `btnp` | 방향키 · A · B · START · SELECT, 누르고 있음 / 막 눌림 |
| 터치 | `touch` `touchp` `touchr` | LCD 터치 한 점 — 닿음 · 톡 · 뗌 |
| 진동 · 기울기 | `vibrate` `tilt` | 진동 모터 (ms · 무늬 · 세기), IMU 기울기 (g) |
| 소리 | `snd.tone` `snd.play` `snd.voice` `snd.note_on` `snd.midi` | 합성 4 채널 · 음표 글 `"C5 E5 G5"`, WAV 음성, 악기 12 가지 · 8 음 동시, MIDI 파일 |
| 타일 맵 | `map.new` `m:draw` `m:hit` | 글자 한 칸 = 타일 한 칸, 그리기 · 충돌 · 찾기 |
| 아이소 세상 | `iso.new` `w:style` `w:set` `w:draw` | 칸마다 블록 모양, 어떤 각도에서든 깊이 순으로 한 번에 그리기 (움직이는 것은 그 사이에 Lua 함수로) |
| 3D 카메라 | `cam.new` `v:set` `v:point` `v:points` `v:path` `v:poly` · 몸 `cam.shape` `v:shapes` | 원근이 있는 3D 점 · 선 · 면을 화면으로 (가까운 면 자르기 포함) |
| 대화창 · 메뉴 | `ui.dialog` `ui.menu` `ui.ask` `ui.run` | 초상화 대화 · 고르기, 차례대로 쓰는 이벤트 |
| 저장 | `save.set` `save.get` | 기기를 꺼도 남는다 (16 KB) |
| 둘이 같이 | `net.start` `net.on` `btn(k, p)` `net.check` | 두 기기가 버튼을 주고받으며 같은 게임을 돈다 ([15-net.md](15-net.md)) |
| 시간 · 난수 | `time` `frame` `fps` `date` `rnd` | 27 fps, 현지 시각 · 날짜 · 요일, 같은 입력 → 같은 결과 |
| 모듈 · 기록 | `require` `log` `print` | 파일 나누기, Studio 콘솔 · 시험 출력 |

### 전체

생명주기: `init()` 은 불러올 때 한 번, 그 뒤 27 fps (`cart.json` 의 `fps`, 기본 `M42_FPS_DEFAULT`) 로 `update()` → `draw()`. 셋 다 없어도 된다.
색 `c`: **0 = 흰색, 1 = 검정, `gray(n)` = 회색**. 생략하면 1 (`cls` 만 0). 좌표는 정수로 자른다. 화면 밖은 잘린다.

| 함수 | 설명 |
|---|---|
| `gray(n)` → 색 | 회색 색 값. `n` = 0 (흰색) ~ 16 (검정), 8 = 50%. 모든 그리기 함수의 색 자리에 쓴다 (아래 "회색 디더") |
| `cls([c])` | 화면 전체를 c 로 |
| `pset(x, y, [c])` / `pget(x, y)` | 점 찍기 / 읽기 (0 · 1) |
| `line(x0, y0, x1, y1, [c])` | 선. 끝점이 화면에서 4096 px 넘게 나가면 화면 둘레 (+64 px) 로 먼저 잘라 그린다 (그 안쪽 선은 점 하나까지 예전과 같음) — `poly` 외곽선도 같고, 좌표는 ±10 억으로 묶는다 (2026-12-19, 기기에서 molly 가 카메라 가까운 꼭짓점의 선을 점마다 따라가다 frame too long) |
| `rect(x, y, w, h, [c], [fill])` | 사각형. `fill` 이 참이면 채움 |
| `circ(x, y, r, [c], [fill])` | 원 |
| `poly(pts, [c], [fill])` | 다각형. `pts` = `{x1, y1, x2, y2, …}` 또는 `{ {x, y}, … }` (64 점까지, 소수 가능). `fill` 이면 채움 (볼록 다각형 — 아이소 면 · 별 조각처럼 Lua 로 가로줄을 계산하지 말고 이것으로) |
| `clip([x, y, w, h])` | 이 사각형 안에만 그린다 (없으면 화면 전체). `cls` · `pget` 은 따르지 않는다. 불러올 때 되돌린다 |
| `screen_save()` / `screen_load([dx, dy])` | 화면 한 장 (15 KB) 을 따로 둠 / 되살림 — 정적 배경 캐시. `dx, dy` = 밀어서 (들어온 곳은 흰색, 카메라 이동). `screen_load(dx, dy, x, y, w, h)` = 화면의 그 사각형만 (밀어서) 되살림 — 움직인 물체의 옛 자리 지우기 (2026-12-13) |
| `pattern_origin([x, y])` → 이전 x, y | 화면 그리기 (회색 `cls` · `pset` · `rect` · `poly` · 글자 · `fog`) 의 점 무늬 원점. 기본 (0, 0), 인자 없으면 되돌림, 불러올 때도 되돌림. 세상을 `pattern_origin(-camx, -camy)` 로 그리면 회색이 세상에 붙어 화면을 밀어도 이어진다 (2026-12-13) |
| `fog(blobs, [opt])` | 타원 덩어리 `{cx, cy, rx, ry, a, …}` (256 개까지) 의 밀도 Σ a·(1 − r²)^1.2 를 8×8 Bayer · 64×64 결 잡음으로 찍는다 (`c` 색만). `opt = { c = 1, jitter = 0, max = 1 }`. 줄 버퍼 하나로 C 에서 |
| `text(x, y, s, [c 또는 opt])` → 폭 | 글자 (바탕 투명). `opt` = `{c=, font=, scale=, outline=, wrap=}`. 가장 긴 줄의 폭(px)을 돌려줌 |
| `text_width(s, [opt])` → 폭, 높이 | 그리지 않고 크기만 |
| `font([name])` → 이전 이름 | 글꼴 바꾸기: `"default"` (16px) · `"galmuri9"` (12px) · `"galmuri11"` (16px) · `"galmuri11b"` (16px, 굵음) · `"neodgm"` (16px, 둥근모꼴). `"default"` 에 없는 기호 (· × → …) 는 galmuri11 에서 빌린다. 자세한 것은 [05-fonts.md](05-fonts.md) |
| `font_height()` → px | 지금 글꼴의 줄 높이 |
| `map.new(rows, legend, [opt])` → 맵 | 글자 줄로 그린 타일 맵. `m:draw` · `m:hit` · `m:get` · `m:set` … (아래 "타일 맵") |
| `ui.dialog` · `ui.menu` · `ui.ask` · `ui.run` · `ui.wait` · `ui.busy` · `ui.close` | 대화창 · 메뉴 (아래 "대화창 · 메뉴") |
| `sprite(name, rows)` → w, h | 스프라이트 정의. `rows` = 같은 길이 문자열 목록, 또는 줄바꿈으로 나눈 글 하나 (`[[` … `]]`, 줄 앞뒤 빈칸 · 빈 줄 무시 — 표보다 Lua 메모리가 덜 든다). `#` 검정, `o` 흰색(불투명), `:` 회색 25%, `+` 50%, `%` 75%, 그 밖(`.` 등) 투명. 최대 400×300 (화면 한 장) |
| `sprite_capture(name, x, y, w, h, [{key = 0 \| 1}])` → w, h | 지금 화면의 사각형을 스프라이트로 (검정 · 흰색 코드, `key` 색 · 화면 밖 = 투명, `clip` 은 따르지 않음). 여러 도형으로 그린 모양을 떠 두고 `spr` 한 번으로 (2026-12-13) |
| `spr(name, x, y, [{flip=, flipy=, scale=}])` | 스프라이트 그리기. 없는 이름이면 오류 |
| `btn(k, [p])` / `btnp(k, [p])` | 누르고 있음 / 이번 프레임에 막 눌림. `p` = 몇 번 사람 (1 · 2, 생략하면 1, `net` 에서만). `k` = `"up" "down" "left" "right" "a" "b" "start" "select"` 또는 0~7 |
| `time()` / `frame()` | 불러온 뒤 지난 초 (프레임 수 ÷ fps) / 프레임 수 — 실제 시각이 아니다 |
| `fps()` → 수 | 초당 프레임 (정수). 게임이 초 · 빠르기를 적을 때 30 을 직접 쓰지 않게 (2026-12-16) |
| `date()` → 표 | 현지 시각 `{year, month, day, hour, min, sec, wday, yday}` (`wday` 1 = 일요일 … 7 = 토요일). 호스트가 시각을 안 넣었으면 `nil` (아래 "시각") |
| `rnd([n])` | `n` 이 있으면 0 ~ n-1 정수, 없으면 0 ≤ x < 1 실수 |
| `log(fmt, ...)` / `print(...)` | 콘솔 기록. `log` 는 인자가 둘 이상이면 `string.format` |
| `save.set(k, v)` / `save.get(k, [기본값])` | 게임 저장 (기기를 꺼도 남음). 아래 "게임 저장" |
| `save.keys()` / `save.clear()` | 저장된 열쇠 목록 (정렬) / 모두 지움 |
| `net.start` · `net.on` · `net.me` · `net.data` · `net.peer` · `net.check` · `net.stop` · `net.send` · `net.recv` | 2인용 ([15-net.md](15-net.md)) |
| `require(name)` → 값 | 프로젝트 안 다른 Lua 파일 (`"story"` → `story.lua`, `"data.items"` → `data/items.lua`). 한 번만 실행. 파일은 호스트가 `m42_vm_set_reader` 로 준다 (06 문서) |

표준 라이브러리: `string` · `table` · `math` · `utf8` · `coroutine` · base (단 `dofile` · `loadfile` 없음).
없음: `io` · `os` · `package` · `debug` (게임은 파일 · OS 에 직접 닿지 않는다).

예시: 내장 틀 [`crates/app/assets/templates/collect/`](../crates/app/assets/templates/collect/) — 로봇을 움직여 별을 모으는 게임. 규칙 `main.lua` + 캐릭터 · 대사 `story.lua` (스프라이트 · 한글 · 버튼 · 난수 · 기록 · 회색 · 글꼴 · 대화창 · 말풍선 · require).

### 타일 맵 (2026-12-06)

방(지도)을 **글자 줄**로 적는다. 글자 하나 = 칸 하나, 범례(legend)가 글자마다 그림 · 막힘을 정한다. 기존 RPG(`story.py` 의 12×8 문자 방)와 같은 생각이다.

```lua
sprite("tree", { ... })
local room = map.new({
  "TTTTTTTTTTTT",
  "T....,..s..T",
  "...~~~......",      -- 양 끝이 열린 줄 = 출구
  "TTTTTTTTTTTT",
}, {
  T = { spr = "tree", solid = true },
  ["~"] = { fill = gray(8), solid = true },
  [","] = { fill = gray(2) },
  s = { solid = true },            -- NPC 자리 (그림은 게임이 그린다)
}, { tile = 20, solid_edges = false })

local sx, sy = room:find("s")          -- 맵 글자로 적어 둔 자리 찾기
-- 움직이기: 새 자리의 상자가 막힌 칸에 닿지 않을 때만
if not room:hit(px + dx, py, 16, 16) then px = px + dx end
room:draw(0, 30)                       -- 칸 (0,0) 을 화면 (0, 30) 에
```

| 함수 | 설명 |
|---|---|
| `map.new(rows, legend, [opt])` | `rows` = 같은 길이 글 목록 (ASCII, 255 × 255 까지). `legend[글자]` = `{ spr =, fill =, solid =, flip =, flipy =, scale = }`. `.` · 빈칸은 범례가 없으면 빈 칸. `opt.tile` 칸 크기 (기본 16), `opt.solid_edges` 맵 밖을 막힌 칸으로 (기본 true) |
| `m:draw([x, y])` | 칸 (0,0) 을 화면 (x, y) 에. 화면에 보이는 칸만 그린다. 채우기(`fill`) 다음 스프라이트 |
| `m:get(cx, cy)` / `m:set(cx, cy, ch)` | 칸 글자 (밖이면 `nil`) / 바꾸기 (범례에 있는 글자만) |
| `m:solid(cx, cy)` | 막힌 칸인가 (밖은 `solid_edges`) |
| `m:hit(px, py, [w, h])` | 맵 안 픽셀 상자가 막힌 칸에 닿나 |
| `m:cell(px, py)` → cx, cy | 픽셀 → 칸 (음수도 바르게 내림) |
| `m:find(ch)` → cx, cy / `m:all(ch)` | 그 글자의 첫 칸 (없으면 `nil`) / 모든 칸 `{ {x=, y=}, … }` |
| `m.w` · `m.h` · `m.tile` | 칸 수 · 칸 크기 |

- 칸 좌표는 **0부터** (픽셀과 같게, `cx = px // tile`).
- 맵은 Lua userdata (칸 수 바이트 + 범례 약 1 KB, Lua 힙에 든다). 스프라이트는 `map.new` 때 번호로 바꿔 두므로 그릴 때 이름을 찾지 않는다 (`m42_spr_find` · `m42_spr_draw`). 화면 밖 스프라이트는 바로 건너뛴다.
- 기기 코드 크기: `m42_map.o` 약 3.3 KB.

### 아이소 세상 (2026-12-13)

블록을 쌓은 아이소 세상을 C 가 한 번에 그린다 (CUBE 방 돌리기에서 나옴 — Lua 로 블록마다 그리면 블록 하나에 약 400 명령).

```lua
local w = iso.new(-1, -1, -1, 14, 14, 5)                  -- 칸 x, y -1 .. 12, z -1 .. 3
w:style(1, { top = 0, right = gray(8), left = gray(4) })   -- 모양 1 ~ 63
w:style(2, { top = 0, right = gray(8), left = gray(4), inset = { 0.2, 1 } })
w:set(3, 4, 0, 1)
local objs = { depth_of_hero, false, drawHero, nil }     -- 움직이는 것: 깊이 · 같은 깊이 z · 함수 · 인자
w:draw({ cs = cos(t), sn = sin(t), cx = 6, cy = 6, ox = 200, oy = 40, s = 24 }, objs, 1)
```

| 함수 | 설명 |
|---|---|
| `iso.new(x0, y0, z0, nx, ny, nz)` | 세상 (칸 (x0, y0, z0) 부터, 축마다 64 칸까지). userdata (칸 수 × 9 바이트 + 모양 표 약 5 KB, Lua 힙). `w:draw` 는 칸마다 보이는 면이 있는지 (비트) · 격자점 투영 (view) 을 기억해 한 프레임에 여러 번 불러도 다시 계산하지 않는다 (칸 · 모양이 바뀌면 버림, 2026-12-18) |
| `w:style(id, opt)` | `top` · `right` · `left` (색, `false` 없음), `solid` (기본 true — 옆 칸 면 · 윗 칸 윗면을 가린다), `edges` (`"auto"` 옆 칸 윗면과 이어지는 윗 테두리를 뺌 · `"all"` · `"none"`), `h` 높이, `bias` 깊이에 더함, 장식 `inset` · `rings` · `mark` · `window` |
| `w:set(x, y, z, id)` / `w:get` / `w:clear()` / `w:rotate(d)` | 칸 모양 (0 = 빈 칸) / 격자를 xy 가운데 둘레로 90° (nx = ny, 격자 번호 0 .. M−1 로 d > 0: (x, y) → (M−1−y, x), d < 0: → (y, M−1−x), 모양 번호가 칸을 따라간다) |
| `w:draw(view, [objs, n])` → 그린 칸 수, 마지막 물체 뒤 칸 수 | `view = { cs, sn, cx, cy, ox, oy, s, skip, kmin }`. 칸을 모아 (보이는 면이 있고 `clip` 에 닿고 깊이 ≥ `kmin`) 깊이 순 정렬 (`qsort`, 같으면 z 순) → 칸마다 보이는 옆면 채우기 → 윗면 → 장식 → 옆면 테두리 → 윗 테두리. `objs` = 4 개씩 (깊이, z, 함수, 인자): 깊이 순 (같으면 z, 넣은 순) 으로 칸 사이에 — 같은 깊이 칸보다 z 가 작으면 먼저 (`false` = 칸 다음). 두 번째 값은 가림 검사용 (주인공을 마지막으로 그린 뒤 칸을 그렸나) |

- 투영은 CUBE 의 Lua `proj` 와 같은 식 · 같은 반올림 (격자점 X 반올림, Y 는 높이를 뺀 뒤 반올림) 이라 같은 그림이 점 하나까지 같다.
- 보이는 옆면: 돌린 법선 (a, b) 이 a + b > 0.02. a ≥ b 면 화면 오른쪽 (`right` 무늬), 아니면 왼쪽 (`left`).
- 채우기는 정수 `m42_poly_fx` (아래), 선은 `m42_line` 이라 무늬 원점 (`pattern_origin`) · `clip` 을 그대로 따른다. 프레임 안 계산은 float · 정수 (기기 M33 은 double 이 소프트웨어). 면 방향만 double (45° 에서 cos = sin 이 float 으로 같아져 오른쪽 · 왼쪽이 갈림). 기기 시간 어림은 `iso_cells` (칸 하나 11 µs, 12 문서) + poly · 선.
- `poly` 채우기는 정수 (2026-12-13): 좌표를 1/256 점 (Q8) 으로, 변마다 교점을 몫 · 나머지로 한 줄씩 정확히 따라가 double 길과 규칙 · 결과가 같다 (정수 · 1/256 꼭짓점, 테스트 3000 모양). Lua `poly` 는 좌표가 정수면 double 을 거치지 않는다. |x| 8000 px 넘는 좌표 · 64 점 넘으면 옛 double 길 (`m42_poly_dbl`). Pico 2 에서 한 줄 7 → 2 µs.
- 정렬 칸 · 격자점 작업 공간은 세상 userdata 안 (프레임마다 할당 없음), 움직이는 것은 256 개까지 (정적 C 배열).

### 3D 카메라 · 굵은 선 (2027-01-01)

농구 (`games/bball`) 에서 Lua 명령의 절반 넘게 먹던 두 가지를 내렸다: 점마다 하던 3D → 화면 계산, 둥근 굵은 선 (팔 · 다리).

```lua
local v = cam.new({ pitch = 0.38, zoom = 54, near = 2.5 })
v:set({ yaw = a, tx = px, ty = py })                 -- 프레임마다 따라가기
v:path(COURT)                                        -- { x, y, z, … } 이어진 선
v:points(JOINTS, X, Y, D, K, px, py, 0, th, 0.01)    -- 관절 (cm, 자기 좌표) 을 한 번에
stroke({ X[1], Y[1], 5, X[2], Y[2], 4, X[3], Y[3], 3 }, 0, 1)   -- 흰 팔 + 검은 테두리
```

| 함수 | 설명 |
|---|---|
| `cam.new([opt])` · `v:set(opt)` | `yaw` 0 · `pitch` 0.5 · `zoom` 40 · `dist` 16 (0 = 평행) · `tx` `ty` `tz` 0 · `ox` 200 · `oy` 150 · `near` 1. userdata 하나 (수 17 개). 각도의 cos · sin 은 `new` · `set` 에서만 계산 |
| `v:point(x, y, z)` → X, Y, 깊이, k | 점 하나. 깊이 = 바라보는 점에서 0, 클수록 멀다. k = 1 단위의 px (near 보다 가까우면 0, X · Y 는 near 에서의 값) |
| `v:points(pts, X, Y, [D], [K], [x, y, z, rot, scale])` | 여러 점을 표에. 모양 (scale → z 둘레 rot → 옮기기) 과 카메라를 행렬 하나로 곱해 둔다 |
| `v:line` · `v:path` · `v:poly` | near 면에서 자른 뒤 2D `line` (좌표 내림) · `poly`. `v:poly` 는 63 점까지 (자르면 하나 는다) |
| `stroke(pts, [c], [edge], [cap])` | `{ x, y, 반 굵기, … }` 64 점까지. 마디 하나 = 두 원과 바깥 접선을 둘러싼 모양을 **줄마다 가로줄 하나**로 (원 둘 + 네모를 따로 칠하면 같은 점을 두세 번 칠한다). `edge` = 모두 테두리 색으로 그린 뒤 1 px 가늘게 `c` 로 다시 — 이음매에 줄이 없다 |

- 식: a = cos·dx + sin·dy, b = sin·dx − cos·dy, 깊이 = b·cp − dz·sp, k = zoom·dist / (dist + 깊이), X = ox + a·k, Y = oy − (dz·cp + b·sp)·k (cp · sp = pitch 의 cos · sin).
- 계산은 float (M33 은 double 이 소프트웨어). 기기와 PC 의 마지막 비트가 다를 수 있으므로 **그리기에만** 쓴다 — 2인용에서 `v:point` 값으로 게임을 계산하면 어긋난다.
- `stroke` 의 점 규칙은 `poly` 와 같다 (점 가운데가 안에 들면 칠함). 평평한 끝 선은 같은 네모 `poly` 와 점 하나까지 같다.
- 선 · 면을 가리는 순서는 게임이 정한다 (먼 것부터). 깊이 버퍼는 몸 (`v:shapes`, 아래) 안에서만 쓴다.
- 기기 코드 크기: `m42_cam.o` 7 KB (플래시) + 몸 칠하기 약 4 KB (`m42_fb.o`, 펌웨어가 SRAM 에서 돌린다) + 고정 RAM 3.6 KB (깊이 세 줄). 시간 어림 계수: `caps…` 는 실측과 맞고 `strokes` · `stroke_rows` · `cam_pts` 는 아직 따로 재지 않음 (12 문서).

### 3D 몸 `v:shapes` (2027-01-01)

사람 몸 = 관절을 잇는 둥근 막대 스물 남짓. 팔 · 다리를 먼 것부터 그리면 팔짱 · 겹친 두 사람에서 순서가 틀리고, 막대마다 윤곽선을 그리면 이음매가 지저분하다. 그래서 막대를 모두 모아 점마다 가장 앞의 것을 고르고, **고른 결과에서** 선을 긋는다.

```lua
local MAN = cam.shape({ joints = 19, mix = { 2, 3, 0.5 }, parts = { 2, 3, 8, 6.5, 1,  2, 20, 10, 9.2, 2 }, soft = { 4 } })
local a = { MAN, L1, 0, 0, 0, 0, 0.01, 0, gray(9) }   -- 모양, 관절, x, y, z, rot, scale, 재질 1 (살) · 2 (유니폼) 색
a[3], a[4], a[6] = p.x, p.y, p.th
v:shapes({ a, b, ball })                              -- 목록 순서는 상관없다
```

- 한 점의 막대 깊이 = 축의 깊이 − (r − d²/r): 원 (√(r² − d²)) 대신 포물선. 한 줄에서 x 의 이차식이라 점마다 덧셈 두 번이면 된다 (제곱근 없음). 굵기가 변하는 막대는 줄마다 가운데 굵기 하나로 계산한다.
- 버퍼는 **세 줄** (깊이 16 비트 + 막대 번호 1 바이트, 3.6 KB 고정 RAM). 화면 전체면 240 KB 라 SRAM 에 안 들어간다. 깊이는 부를 때마다 가장 가까운 막대 ~ 먼 막대를 0 ~ 65000 으로 펴서 정수로 견준다. 줄 하나를 채우면 윗줄의 위 · 아래 · 왼쪽 · 오른쪽을 모두 알게 되므로 그때 내보낸다.
- 선: 이웃이 비었으면 검정 (바깥 윤곽이 먼저), 이웃이 `edge` 넘게 뒤거나 다른 몸이 뒤에 있으면 검정 (검정끼리는 흰 선), 재질이 바뀌면 검정 (`soft` 재질 — 손 — 은 빼고). 먼 몸도 선이 남게 반 굵기는 1.2 px 아래로 줄지 않는다.
- 막대 표 (한 번에 250 개까지) 는 몸을 쓰는 게임만 Lua 힙에 둔다. `cam.shape` 를 부를 때 네 몸 몫 (96 개까지) 을 미리 잡으므로 **힙이 비었을 때 (큰 자료를 `require` 하기 전에) 부른다** — 표가 PSRAM 으로 밀리면 느려진다 (12 문서).
- `clip` · `pattern_origin` 을 지킨다. 그리기 사각형의 가장자리에는 선이 생기지 않는다.
- 다른 그림 (골대 · 코트) 과의 앞뒤는 게임이 정한다: 농구는 골대의 네 조각 사이사이에 몸을 나눠서 부른다.
- 시험: 무작위 막대 18 개 × 24 장면을 점마다 정의대로 계산한 그림과 비교 — 굵기가 일정하면 점 하나까지 같고, 변하면 바깥 윤곽은 같고 안쪽 선이 1.5 % 안에서 다르다 (`shapes_match_brute_force`).

### 대화창 · 메뉴 (2026-12-06)

```lua
ui.dialog("기어", {"안녕!", "두 번째 쪽"})                  -- 띄우기만
ui.menu({"예", "아니오"}, function(i, item) ... end)       -- 닫힐 때 부를 함수
ui.run(function()                                         -- 차례대로 (코루틴)
  ui.dialog("현자", "어서 오게.")                           -- 닫힐 때까지 기다린다
  if ui.ask("현자", "차 한 잔?", {"좋아요", "괜찮아요"}) == 1 then
    ui.dialog(nil, "(기운이 난다!)")
  end
  ui.wait(30)                                             -- 1초 쉬기
end)
```

| 함수 | 설명 |
|---|---|
| `ui.dialog(who, pages, [done 또는 opt])` | 화면 아래 대화창: 글 3줄 (galmuri11), `who` 이름 꼬리표 (`nil` = 안내), `pages` = 글 또는 글 목록, A 로 다음 쪽 · 닫기, ▼ 깜빡임. `opt = { portrait = "스프라이트", done = 함수 }` |
| `ui.menu(items, [done 또는 opt])` → 번호, 글 | 가운데 메뉴, ▶ 커서. 위 · 아래 (끝에서 돌아감) · A 정하기 · B 그만 → `nil`. 넘치면 스크롤. `opt = { index =, cancel = false, x =, y =, done = }` |
| `ui.ask(who, text, items, [done 또는 opt])` → 번호, 글 | 대화창에 물음, 그 위 오른쪽에 메뉴 |
| `ui.run(fn)` | `fn` 을 코루틴으로. 안에서 받을 함수 없이 부른 `ui.dialog` · `ui.menu` · `ui.ask` 는 닫힐 때까지 기다리고 결과를 돌려준다 |
| `ui.wait(n)` | `ui.run` 안에서 n 프레임 쉬기 (컷신) |
| `ui.font([name])` → 이전 이름 | 대화창 · 메뉴 글꼴 (기본 `"galmuri11"`, 불러올 때마다 처음으로). 없는 이름이면 오류 |
| `ui.busy()` / `ui.close()` | 무엇이 열려 있나 / 모두 닫기 (받을 함수 부르지 않음, `ui.run` 도 끝) |

- **열려 있는 동안 런타임이 입력을 맡고 `update()` 를 부르지 않는다.** `draw()` 는 부르고 그 뒤에 대화창 · 메뉴를 그린다. 닫힌 프레임에도 `update()` 를 건너뛰므로, 대화를 닫은 A 가 게임에서 다시 "말 걸기" 가 되지 않는다.
- 이미 열려 있는데 또 열면 오류 — 이어서 열려면 `ui.run` 안에서 차례로, 또는 `done` 함수 안에서.
- 한 쪽이 3줄을 넘으면 기록에 `ui.dialog: page N is … lines` 경고 (잘라서 쪽을 나누라는 뜻).
- `ui.run` 안 오류는 그 줄 번호 · 스택으로 게임 오류가 된다. `coroutine.yield()` 를 직접 부르면 오류 (기다릴 것이 없어서).
- 글꼴은 galmuri11 (없으면 지금 글꼴), 게임의 `font()` 설정은 건드리지 않는다.
- 기기 코드 크기: `m42_ui.o` 약 4.2 KB.
- 시험 (`runtime-sys`): `map_draw_and_collide` (그리기 · 막힘 · 상자 · 찾기 · 바꾸기 · 열린 가장자리 · 오류), `ui_dialog_menu_run` (쪽 넘기기 · done · update 쉼 · 그리기 · ask · menu · wait · B 그만 · 겹쳐 열기 · 스크립트 오류 줄 번호).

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
- **도형 · 글자 · `cls` · `fog`**: 무늬가 화면 좌표 (`pattern_origin`, 기본 0,0) 에 고정된다 → 붙은 도형끼리 무늬가 이어진다. 원점을 카메라와 같이 옮기면 세상 좌표에 고정된다.
- **스프라이트**: 무늬가 스프라이트 원점에 고정된다 → 움직여도 무늬가 따라가고 기어가지 않는다. 같은 스프라이트는 어디에 그려도 같은 모양.
- 스프라이트는 한 점을 3비트로 담는다 (코드 0 투명 · 1 흰색 · 2~4 회색 · 5 검정, 줄마다 비트 평면 3 장 — 그릴 때 바이트 단위로 코드별 마스크를 만든다, 2026-12-11 에 4비트에서). 128×128 = 6 KB. 최대 400×300 (화면 한 장, 45 KB) — 타이틀 · 컷신 · 먼 배경 그림도 같은 `sprite` · `spr` 로 (2026-12-09 에 128×128 에서 늘림). 그림 PNG 는 `tools/png2sprite.py --whole` 로.
- 비용: 픽셀마다 4×4 표 비교 한 번. 회색 `cls` 는 줄마다 한 바이트 무늬로 채운다.
- 4.2″ 400×300 (약 120 dpi) 이라 가까이서는 점이 보인다. 시뮬레이터 화면도 같은 1비트라 기기 느낌 그대로.

시간 디더링 (프레임마다 점을 번갈아 켜기) 은 **쓰지 않는다** (2026-12-16, 기기 시험): 27 Hz 에서 25 % 회색의 명암이 흔들리고 경계가 1 화소씩 움직인다. ST7305 에 하드웨어 회색은 없다 (데이터시트 V1.2, 1비트 두 단계). 멈춘 무늬 `gray(4)` · `gray(8)` · `gray(12)` 는 기기에서 떨리지 않는 것을 확인했고, 다른 단계는 아직 안 봤다.

### 소리 (2026-12-06)

`m42_snd.c` — 합성 채널 4 개 (네모 · 세모 · 톱니 · 사인 · 잡음) + 음성 채널 하나 (WAV). 16 kHz 모노 16비트 (`M42_SND_RATE`).

| 함수 | 하는 일 |
|---|---|
| `snd.tone(hz, ms, [opt])` → 채널 | 소리 하나. `opt = { wave =, vol = 0~1 (0.5), to = 끝 Hz (미끄러짐), ch = 1~4 }` |
| `snd.play(notes, [opt])` → 채널 | 음표 글 `"C5 E5 G5:200 - A4"` (옥타브 생략 = 앞 음표, `:ms`, `-` 쉼표, `440:100`). `opt = { len = 120, wave, vol, ch, loop }`. 64 음표까지 |
| `snd.voice(file, [opt])` → 참/거짓, 까닭 | WAV (PCM 8 · 16비트, 모노 · 스테레오, 아무 표본율 → 가장 가까운 표본으로 16 kHz) |
| `snd.stop([ch])` · `snd.busy([ch])` · `snd.volume([v])` | 멈춤 · 나는 중인가 (`ch` 1~4 · `"voice"` · 없으면 모두) · 전체 크기 |

- **호스트가 만든다**: 게임 프레임마다 `m42_snd_mix(out, n)` 으로 약 `16000 / fps` 샘플 (27 fps 면 592 · 593 번갈아). 기기는 실제 26.7 장이라 이대로면 약 1 % 모자란다 → 펌웨어는 I2S 가 필요로 하는 만큼 만든다. 런타임 안에 스레드 · 잠금이 없고, 같은 입력이면 같은 소리 (잡음도 정해진 씨앗).
  - 기기: I2S (MAX98357A) DMA 버퍼에 넣는다 (모노 → 펌웨어가 스테레오로 복사, 원본 `voice.c` 처럼).
  - 시뮬레이터: `crates/app/src/audio.rs` 가 cpal 로 장치 표본율에 맞춰 (선형 보간) 내보낸다. 지연 상한 약 0.15 초, Run > Sound 로 끔.
  - `run --wav FILE` · MCP `sim_run`: 난 소리를 파일로 · `-- sound: 0.92 s of 2.00 s, peak 8000 (24%)` 한 줄.
- **음성 파일은 조금씩**: `m42_snd_set_stream(fn)` — 호스트가 `path` 의 `offset` 부터 읽어 준다 (기기: SD, 시뮬레이터: 프로젝트 폴더. 512 바이트씩). 메모리에 통째로 올리지 않는다.
- 크기: 채널 하나 최대 8000 (넷 + 음성이 겹쳐도 잘 넘치지 않게), 시작 · 끝 3 ms 부드럽게 (딸깍 소리 막기), 끝에서 ±32767 로 자름.
- 대화창 `opt.page = function(i, 글)` — 쪽이 보일 때마다 부른다 (대사 음성을 쪽에 맞춰 틀기).
- 기기 크기: `m42_snd.o` 코드 약 4.2 KB, RAM 2.4 KB. (악기를 넣은 뒤 약 8 KB · 3.3 KB — 아래)

### 악기 · note_on / note_off (2026-12-07, MIDI 1단계)

효과음 채널 4 개와 따로 **악기 음 8 개** (`M42_SND_POLY`, `m42_config.h` 로 바꿈) 를 동시에. MIDI 처럼 **파트 16 개** 마다 악기 하나, 10 번 파트는 드럼 세트.

| 함수 | 하는 일 |
|---|---|
| `snd.inst(part, [악기])` → 이전 이름 | 파트 (1 ~ 16) 의 악기. 이름 또는 General MIDI 악기 번호 (0 ~ 127 → 가까운 악기). 기본 `piano`, 10 번은 `drums` |
| `snd.insts()` → 이름 목록 | `piano epiano organ lead strings brass flute bass guitar bell chip drums` |
| `snd.note_on(part, note, [세기])` | 누름. `note` = MIDI 번호 (60 = C4, 69 = A4 = 440 Hz) 또는 이름 `"C4"` `"D#5"` `"Bb3"`. 세기 0 ~ 1 (기본 0.8) |
| `snd.note_off(part, [note])` | 뗌 — 엔벨로프 R 이 이어진다. `note` 를 빼면 그 파트 모두 |
| `snd.play(…, { inst = })` · `snd.tone(…, { inst = })` | 음표 글 · 소리 하나도 악기 소리로 (드럼 세트면 음 이름으로 북 · 스네어 · 심벌) |
| `snd.stop("notes")` · `snd.busy("notes")` | 악기 음만. `snd.stop()` 은 모두 |

- **악기 = 파형 + 엔벨로프 + 높이 바꿈**: 파형 (네모는 켜진 폭 25 · 50 %), A (올라감, 선형) · D (S 까지 지수 감쇠) · S (누르는 동안 높이) · R (뗀 뒤 지수 감쇠), 떨림 (cent, 5.5 Hz, 처음 1/8 초는 곧게), 높이 미끄러짐 (북 · 탐). S 가 0 인 악기 (`piano` `guitar` `bell`) 는 누르고 있어도 D 뒤에 사라진다.
- **드럼 세트** (General MIDI 북 번호): 35 · 36 북, 38 · 40 스네어, 42 · 44 닫힌 하이햇, 46 열린 하이햇, 49 · 51 · 57 심벌, 41 ~ 50 탐, 39 박수, 그 밖은 하이햇.
- **음 고르기**: 같은 파트 · 같은 음이면 그 음을 다시, 아니면 빈 것, 아니면 R 중 가장 작은 것, 아니면 가장 오래된 것을 끊는다.
- **음 높이**: 8 옥타브 표 (mHz) 를 옮겨 계산 → 낮은 음도 정확. 크기: 음 하나 최대 6000 (여덟이 겹치면 끝에서 자름).
- C 에서 (펌웨어 · 2단계 MIDI 플레이어): `m42_snd_note_on(part, key, vel 1~127)` · `m42_snd_note_off(part, key 또는 -1)` · `m42_snd_program(part, 악기)` · `m42_snd_gm(GM 번호)` · `m42_snd_inst_find("piano")`.
- 예제 `games/piano` (건반 톡 · 끌기, ↑ ↓ 악기, A 데모 곡 「환희의 송가」 — 멜로디 · 베이스 · 드럼 세 파트를 Lua 로 차례대로).
- 기기 크기: `m42_snd.o` 코드 약 8 KB (악기 표 포함), RAM 약 3.3 KB.

### MIDI 파일 재생 (2026-12-07, MIDI 2단계)

`m42_midi.c` — 표준 MIDI 파일 (`.mid`, 형식 0 · 1, 트랙 16 개까지) 을 위 악기 음으로 연주한다.

| 함수 | 하는 일 |
|---|---|
| `snd.midi(file, [opt])` → `true, 길이(초)` 또는 `false, 까닭` | 재생 (앞 곡은 멈춤). `opt = { loop = 반복, vol = 0~1 (기본 1), tempo = 빠르기 0.125~4 배 }`. 길이는 1 배 기준. 까닭: `no file` · `not a MIDI file` · `only MIDI format 0 or 1` · `SMPTE time not supported` · `too many tracks (max 16)` |
| `snd.midi_time()` → 초 또는 `nil` | 재생을 시작한 뒤 지난 시간 (반복하면 처음부터), 멈춰 있으면 nil |
| `snd.stop("midi")` · `snd.busy("midi")` | MIDI 만 멈춤 · 재생 중인가 (끝나면 false). `snd.stop()` · `snd.busy()` 도 MIDI 를 포함 |

- **조금씩 읽는다**: 파일을 메모리에 올리지 않고 트랙마다 32 바이트 버퍼 (음성과 같은 `m42_snd_set_stream` 함수, 기기: SD). 처음에 한 번 끝까지 훑어 길이를 잰다.
- **표본 단위 시간**: 표본마다 `1e6 × ppq × 빠르기` 를 더해 `16000 × 템포(µs)` 마다 한 틱 — 프레임 (37 ms) 이 아니라 1/16000 초로 이벤트를 낸다. 템포 바꿈 (메타 0x51) 을 따른다.
- **처리하는 이벤트**: 음 켬 · 끔 (세기 0 켬 = 끔, running status), 프로그램 바꿈 (GM 악기 번호 → 가까운 내장 악기, 10 번 채널은 늘 드럼), CC 7 (크기) · 11 (표현) · 64 (서스테인 페달) · 120 · 123 (모두 끔) · 121 (초기화), 피치 벤드 (±2 반음). 애프터터치 · SysEx · 다른 메타는 건너뜀.
- **동시 음은 8 개**: 더 많은 화음은 오래된 음부터 끊긴다 (1단계의 음 고르기 그대로). 효과음 4 채널은 따로라 게임 배경 음악 + 효과음이 함께 된다.
- C 에서: `m42_midi_play(path, loop, vol 0~256, speed 256=1배, &why)` · `m42_midi_stop()` · `m42_midi_busy()` · `m42_midi_length_ms()`. 서스테인 · 벤드: `m42_snd_sustain(part, on)` · `m42_snd_bend(part, -8192~8191)`.
- 시뮬레이터: 메모리 프로젝트 (예제) 는 `.mid` 도 런타임에 넘기고, 폴더 프로젝트는 폴더에서 바로 읽는다. 음성과 MIDI 가 같이 읽으니 연 파일을 4 개까지 들고 있는다. Studio 파일 목록에서 `.mid` 는 `.wav` 와 같은 소리 표시.
- 예제 `games/jukebox` (주크박스): 곡 목록에서 골라 재생 · 빠르기 · 반복 · 다음 곡, 진행 막대, 소리 크기 (`snd.volume`, save 로 기억). 곡 5 개는 Mutopia Project 의 Public Domain MIDI (출처 `games/jukebox/design.md`).
- 기기 크기: `m42_midi.o` 코드 약 2.4 KB · RAM 약 1 KB.

### 터치 (2026-12-06)

LCD 터치 한 점 (기기: I2C1 터치 칩). 버튼처럼 호스트가 프레임마다 `m42_touch_set(down, x, y)` 로 넣는다 (`m42_btn.c`, 화면 픽셀 · 화면 안으로 자름).

| 함수 | 하는 일 |
|---|---|
| `touch()` → x, y | 닿아 있는 동안 (아니면 `nil`) |
| `touchp()` → x, y | 이번 프레임에 막 닿음 — 톡 누르기 |
| `touchr()` → x, y | 이번 프레임에 막 뗌, 자리 = 마지막으로 닿은 곳 (누른 채 끌다 떼기) |

- 런타임 UI 도 터치를 받는다: 대화창은 화면 어디든 톡 = A, 메뉴는 보이는 항목을 톡 = 그것을 고름 (그릴 때 칸 자리를 기억해 두고 다음 프레임에 맞춰 봄 — 열린 첫 프레임은 아직 안 그려서 무시).
- 시뮬레이터: LCD 화면을 마우스로 누르는 동안 터치 (누르기 시작한 곳이 화면 안일 때만, 끌어 나가면 가장자리로 자름, 화면 위에서 십자 커서). STATS 에 `TOUCH x, y`.
- 창 없이: `--press` · MCP `press` 에 `@XxY` (예: `60-62:@120x80`, 버튼과 `a+@120x80`).
- 예제 `games/bugtap` (버그 잡기 — File > Examples).
- 기기 크기: `m42_btn.o` 0.4 KB.

### 진동 · 기울기 (2026-12-06)

`m42_io.c` — 기기: 진동 모터, IMU (I2C0 0x6A).

| 함수 | 하는 일 |
|---|---|
| `vibrate(ms, [세기])` | ms 동안 (최대 5000, `0` = 멈춤). 세기 0~1 (기본 1) |
| `vibrate({켬, 끔, 켬, …}, [세기])` | 무늬 (ms, 16 칸까지) |
| `vibrating()` → 참/거짓 | 지금 떨고 있나 |
| `tilt()` → x, y, z | 기울기 (g). 놓은 판 = 0, 0, 1. x + = 오른쪽이 내려감, y + = 아래 (사람 쪽) 가 내려감 |

- 진동 시간은 런타임이 `m42_vm_frame` **처음에** 앞 프레임 몫 `1000 / fps` ms 씩 줄인다 (불러온 뒤 첫 프레임은 빼고) → 켠 칸은 `ceil(ms / 프레임)` 프레임 (27 fps 면 30 ms · 37 ms 모두 한 프레임, 100 ms 는 세 프레임). 호스트는 프레임마다 `m42_vm_frame` 뒤에 `m42_vibe()` (세기 0~255) 를 읽어 모터를 켠다. 게임을 다시 불러오면 멈춘다.
- 2026-12-18 고침: 전에는 프레임 **끝에서** 줄여서, 한 프레임 이하 진동 (blocks `vibrate(30)` · bricks 15 · 20 ms) 이 호스트가 읽기 전에 0 이 되어 켜지지 않았다 (펌웨어 54 단계에서 찾음).
- 기울기는 호스트가 IMU 를 읽어 `m42_tilt_set(x, y, z)` (mg, ±4 g 로 자름) — 축 방향을 위 약속에 맞추는 것은 펌웨어 몫.
- 시뮬레이터: 진동이 나면 본체 (본체를 끄면 화면) 가 세기만큼 떨리고 STATS `VIBRATE on 100%`. 기울기는 STATS 의 `TILT` 패드를 끈다 (원 안 = -1 ~ 1 g, 두 번 누르면 평평).
- 창 없이: `--press` · MCP 에 `^XxY` (예: `40-90:^0.5x0`, 그 밖의 프레임은 평평), 진동이 났으면 `-- vibrate: N frames`.
- 예제 `games/tiltball` (공 굴리기 — File > Examples).
- `snd.tone` 의 Hz · ms 는 소수도 받는다 (반올림) — 계산한 값을 그대로 넘기다 오류 나던 것.
- 기기 크기: `m42_io.o` 코드 약 2 KB (시각 포함).

### 시각 `date()` (2026-12-07)

`m42_io.c` — 기기: RTC RV-8803 (I2C 0x32).

- 호스트가 `m42_clock_set(초)` 로 **현지 시각** (1970-01-01 00:00 부터 초, 시간대를 더한 값) 을 넣는다. RTC 는 현지 시각을 그대로 두므로 년월일시분초를 초로 바꾸기만 하면 된다.
- 런타임은 `m42_vm_frame` 마다 1/fps 초씩 이어 센다 (나머지 없이 프레임 수로 세므로 밀리지 않음). 그래서 RTC 는 시작할 때와 가끔 (예: 1분마다) 읽어도 된다. 게임을 다시 불러와도 시각은 그대로 (호스트의 것).
- `date()` → `{year, month, day, hour, min, sec, wday, yday}`. 날짜 계산은 런타임 안 (그레고리력, 윤년 포함 — libc 에 기대지 않음). 넣기 전에는 `nil`.
- Studio: 프레임마다 PC 의 현지 시각 (`chrono::Local`) + STATS 의 **CLOCK** 에서 바꾼 만큼 (알람 시험 — 03 문서). 창 없이 (`run` · MCP): **2026-01-01 (목) 09:00:00** 에서 시작해 프레임으로 센다 — 같은 입력이면 같은 결과 (`sim.rs` `TEST_CLOCK`).
- 예제 `games/timer` (시계 · 포모도로 · 타이머 · 스톱워치 — File > Examples).

### 아직 없는 것 (00-handoff 5.4절 초안의 나머지)

`spr` 의 에셋 파일 불러오기, 여러 점 터치 · 끌기 몸짓, 자이로 (돌림 빠르기). (`map` · `ui` · `save` 는 위에 — 초안의 `map.load(id) / room:walkable` 은 `map.new(rows, …)` · `m:solid` · `m:hit` 로 바뀌었다: 맵도 Lua 파일 안 글자로 두고 `require` 로 읽는다.)

## 한도 · 안전장치

| 항목 | 값 | 넘으면 |
|---|---|---|
| Lua 힙 | 1 MB (`M42_HEAP_LIMIT_DEFAULT`) | Lua 메모리 오류 → 게임 멈춤 |
| 프레임당 Lua 명령 (시뮬레이터, `M42_COUNT_INSTR 1`) | 2천만 (`M42_FRAME_INSTR_MAX`, 1000 단위로 셈) | `frame too long ... (endless loop?)` 오류 → 멈춤 |
| 프레임 시간 (기기, `M42_COUNT_INSTR 0`) | 호스트 타이머가 정한다 (예: 1초) → `m42_vm_interrupt()` | `frame too long: over the time limit` 오류 → 멈춤 |
| 스프라이트 | 256개, 비트맵 공간 128 KB (한 점 3비트) | `sprite '...': no room` 오류 |
| 저장 | 16 KB (`M42_SAVE_MAX`) | `save is full` 오류 |
| 스크립트 | 텍스트 청크만 (`luaL_loadbufferx` mode `"t"`) | 바이트코드는 거부 |

- 오류는 줄 번호와 스택 추적을 담아 기록에 `ERROR ...` 로 남고, VM 은 다시 불러올 때까지 멈춘다.
- **난수는 불러올 때마다 같은 씨앗**으로 시작한다. 같은 입력이면 같은 결과 → 입력 기록 재생 · 자동 시험(MCP `sim.run`)이 재현된다.
- 명령 수는 STATS 의 `LUA OPS` 로 보인다 (최근 1초 평균 · 최대). 기기 프레임 시간 추정(`sim.budget`)의 바탕이 될 값.
- 기기는 명령 수를 세지 않는다: Lua 5.4 는 hook 이 걸려 있으면 명령마다 검사해서 Lua 가 2 배 느려진다 (12 문서). 대신 타이머 인터럽트가 시간을 넘긴 VM 에 그때만 hook 을 건다 (`lua_sethook` 은 인터럽트에서 불러도 된다).

## 호스트 설정 `m42_config.h`

`m42.h` 는 include 경로에 `m42_config.h` 가 있으면 먼저 읽는다 (시뮬레이터에는 없음 → 기본값).
펌웨어는 이 파일로 다음을 바꾼다.

| 매크로 | 기본 | 용도 |
|---|---|---|
| `M42_REALLOC(p, n)` / `M42_FREE(p)` | `realloc` / `free` | Lua 힙 할당기. 기기에서는 PSRAM 할당기 |
| `M42_HEAP_LIMIT_DEFAULT` | 1 MB | Lua 힙 한도 (2026-12-09 에 256 KB 에서 늘림 — 긴 게임 · 그림 변환 캐릭터, 기기는 PSRAM) |
| `M42_SPR_MAX` / `M42_SPR_POOL_BYTES` | 256 / 128 KB | 스프라이트 개수 · 비트맵 공간 (2026-12-09 에 128 / 32 KB 에서 늘림 — 그림 변환 캐릭터 · 배경 타일) |
| `M42_SPR_POOL_ATTR` | (빈칸) | 비트맵 공간을 둘 구역 — 펌웨어는 PSRAM 구역으로 (SRAM 520 KB 를 아끼게) |
| `M42_SPR_TABLE_ATTR` | (빈칸) | 스프라이트 표 (256 × 44 B = 11 KB, 이름 · 크기 · 자리) 를 둘 구역 (2026-12-18) |
| `M42_LOG_ATTR` | (빈칸) | 기록 고리 버퍼 (64 × 192 = 12 KB) — `log()` 때만 쓰여 차갑다 (2026-12-18) |
| `M42_SCREEN_SAVE_ATTR` | (빈칸) | `screen_save` · `screen_load` 화면 한 장 (15 KB) — 둔 배경을 쓰는 게임은 프레임마다 memcpy 한두 번 (2026-12-18) |
| `M42_FOG_ATTR` | (빈칸) | fog 결 잡음 4 KB + 표 1 KB — fog 점마다 읽어 뜨겁다 (2026-12-18). 잡음을 만드는 임시 버퍼 (예전 정적 16 KB) 는 줄 버퍼 2.3 KB 로 바꿨다 (결과 같음) |
| `M42_LOG_LINES` / `M42_LOG_LINE_MAX` | 64 / 192 | 기록 버퍼 |
| `M42_STRIP_LOCALS` | 0 | 1 = 불러온 Lua 코드에서 지역 변수 · 업밸류 이름을 버린다 (`m42_vm_set_strip_locals` 로도). 줄 번호는 남아 오류에 파일:줄이 나오고 `(local 'x')` 만 빠진다. 펌웨어는 1 (힙 SRAM 몫 절약 — CUBE 살아 있는 힙 약 −26 KB), 시뮬레이터는 0 (2026-12-18) |
| `M42_FONT_MAX` | 8 | 등록할 수 있는 글꼴 수 |

## 기기용 크기 (tools/arm-check.sh, arm-none-eabi-gcc 15.3, `-Os`)

| 부분 | 코드 (flash) | 고정 RAM |
|---|---|---|
| 런타임 | 약 41 KB (그중 `default` 글꼴 15 KB). Galmuri `.m42f` 는 따로 (05 문서) | 약 68 KB (화면 15 KB · 스프라이트 38 KB · 기록 12 KB · 소리 2.4 KB) |
| Lua 5.4.9 | 약 90 KB | — (힙은 실행 중 할당) |

경고 0 으로 컴파일된다. pico-sdk 없이 컴파일만 하므로 링크 · 실제 동작은 기기가 나온 뒤 확인한다.

## 정할 것 (00-handoff 6절)

- **fb 비트 뜻**: 1 = 검정, 바이트 MSB 가 왼쪽. 기기 LCD 드라이버 · 런처 ↔ 게임 경계가 이 형식을 그대로 쓴다 (2026-12-18, 04 문서)
- **`LUA_32BITS`**: 지금 Lua 기본(64비트 정수 · double). RP2350 FPU 는 single 만이라 기기에서 double 은 느리다. 바꾸면 시뮬레이터와 기기를 **같이** 바꾼다
- **함수 이름**: 지금 `m42_text` (snake_case). 펌웨어 규칙(`m42Text`)으로 바꿀지
