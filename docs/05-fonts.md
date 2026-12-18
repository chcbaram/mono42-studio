# 05. 글꼴

1비트 화면이라 글꼴은 **비트맵**이다. 원본 글꼴(BDF)을 Studio 가 `.m42f` 로 바꾸고, 런타임이 그것을 그대로 읽어 그린다.
기기에서는 `.m42f` 를 플래시(또는 PSRAM)에 둔 채 읽는다 — 복사 · 압축 풀기 없음.

```
Galmuri9.bdf ──(mono42-studio font)──► galmuri9.m42f ──(m42_font_add)──► 런타임 ──► text(…, {font="galmuri9"})
```

## 내장 글꼴

| 이름 (Lua) | 원본 | 글자 | 줄 높이 | 크기 | 느낌 |
|---|---|---|---|---|---|
| `default` | nu40dk-kit `hangul` 조합형 (코드에 내장) | 영문 8×16 · 한글 음절 16×16 | 16 | 14 KB | 굵고 큼, 고정폭 |
| `galmuri9` | Galmuri9 v2.40.4 | 12,204 (한국어 세트) | 12 | 335 KB | 작음, 비례폭. 안내 · 상태 줄 |
| `galmuri11` | Galmuri11 v2.40.4 | 12,257 (한국어 세트) | 16 | 408 KB | 보통, 비례폭. 대사 · 제목 |
| `galmuri11b` | Galmuri11-Bold v2.40.4 | 11,975 (한국어 세트) | 16 | 401 KB | 굵음, 비례폭. 메뉴 · 목록 · 강조 |
| `neodgm` | 네오둥근모 v1.530 (TTF 를 16 px 로 찍음) | 11,994 (한국어 세트) | 16 | 450 KB | 둥근모꼴, 고정폭. 게임 제목 · 큰 글자 |

- `default` 는 늘 있고, 게임을 불러올 때마다 `default` 로 돌아간다.
- `default` 한글은 둥근모꼴 모양이다 (Neo둥근모 v1.601 을 16px 로 그려 보니 음절 비트맵이 같았다). 처음에는 그래서 Neo둥근모를 넣지 않았다가, 2026-12-18 사용자가 골라 `neodgm` 으로 넣었다 (처음엔 펌웨어 런처용, 런처는 갈무리11 로 정해져 지금은 게임용) (영문 · 숫자 · 문장 부호 모양이 다르고, 한글 자모 · 전각까지 한 벌).
- `neodgm` 에는 ★ ♥ 같은 기호가 없다 — `?` 로 나온다 (기호 빌리기는 `default` 만 한다). 기호는 `galmuri11` 로 따로 그린다.
- `default` 에 없는 글자 (· × → 「」 ★ …) 는 등록된 `galmuri11` (없으면 다른 글꼴) 에서 빌려 그린다. 그래서 `default` 로도 기호가 `?` 로 깨지지 않는다.
- 대화창 · 메뉴 (`ui.*`) 글꼴은 따로 `ui.font(name)` 으로 정한다 (기본 `galmuri11`). RPG 킷은 `story.font` (기본 `default`) 로 둘을 맞춘다.
- Galmuri: SIL OFL 1.1, 예약된 글꼴 이름(RFN) 없음. `runtime/fonts/OFL-Galmuri.txt` 를 같이 배포한다.
- 네오둥근모: SIL OFL 1.1, 예약된 글꼴 이름 있음 ("Neo둥근모" · "NeoDunggeunmo" 등) — 골라 담은 수정본이라 그 이름을 쓰지 않고 `neodgm` 으로 부른다. `runtime/fonts/OFL-neodgm.txt` 를 같이 배포한다.
- 파일 · 출처 · 체크섬: [`runtime/fonts/README.md`](../runtime/fonts/README.md). 다시 만들기: `tools/gen-fonts.sh`.

## Lua 에서 쓰기

| 함수 | 설명 |
|---|---|
| `text(x, y, s, [c 또는 opt])` → 폭 | 옵션 표 `opt` = `{ c=, font=, scale=, outline=, wrap= }` (아래). 가장 긴 줄의 폭을 돌려줌 |
| `text_width(s, [opt])` → 폭, 높이 | 그리지 않고 크기만. 높이 = 줄 수 × 줄 높이 × scale |
| `font([name])` → 이전 이름 | 이후 글자에 쓸 글꼴을 바꾼다. 인자가 없으면 지금 이름만. 없는 이름이면 오류 |
| `font_height()` → px | 지금 글꼴의 줄 높이 (scale 1) |

| 옵션 | 기본 | 뜻 |
|---|---|---|
| `c` | 1 | 글자 색 (0 · 1 · `gray(n)`) |
| `font` | 지금 글꼴 | 이 호출에서만 쓸 글꼴 (끝나면 되돌림) |
| `scale` | 1 | 정수 배 |
| `outline` | 없음 | 테두리 색. 글자 둘레 1px(× scale). 회색 · 무늬 바탕 위 글자를 읽히게 |
| `wrap` | 0 (안 함) | 이 폭(px)에서 줄을 바꾼다. 띄어쓰기 자리 우선, 없으면 글자 단위 |

```lua
text(8, 3, "MONO42", { font = "galmuri11" })
local opt = { font = "galmuri11", wrap = 120, outline = 0 }   -- 말풍선
local w, h = text_width(msg, opt)
rect(bx - 4, by - 3, w + 8, h + 6, 0, true)
text(bx, by, msg, opt)
```

- `(x, y)` 는 줄의 왼쪽 위. 바탕은 그리지 않는다 (투명). `\n` 은 다음 줄.
- 글꼴에 없는 글자는 `?`, `?` 도 없으면 빈 상자.
- 예시: 내장 틀 [`collect`](../crates/app/assets/templates/collect/main.lua) — 제목 · 점수 `galmuri11`, 아래 안내 `galmuri9`, A 버튼 말풍선(줄바꿈 · 테두리).

## `.m42f` 형식 (버전 1)

리틀 엔디언. 4바이트 정렬이 필요 없게 읽는다 (바이트 단위로 읽음).

```
머리 (16바이트)
  0  "M42F"
  4  u8   버전 (1)
  5  u8   줄 높이 (px)
  6  u8   ascent (줄 위에서 기준선까지)
  7  u8   0 (예약)
  8  u32  글자 수 N
 12  u32  비트맵 시작 위치 (파일 처음부터)

글자 표 (N × 12바이트, 코드포인트 오름차순 → 이진 탐색)
  0  u32  코드포인트
  4  u32  비트맵 위치 (아래 24비트, 비트맵 시작부터) | advance (위 8비트, 다음 글자까지 px)
  8  u8   w, u8 h        비트맵 크기
 10  i8   xoff           왼쪽 여백
 11  i8   yoff           비트맵 아래쪽이 기준선에서 위로 몇 px (BDF 와 같음, 아래로 내려가면 음수)

비트맵
  한 줄 = (w + 7) / 8 바이트, MSB 가 왼쪽, 위 줄부터. 비트 1 = 글자 점
```

- 런타임이 등록할 때 머리 · 표 크기 · 정렬 순서를 확인한다 (`m42_font_add` 가 -1).
- 글자 하나를 찾는 비용: 이진 탐색 약 14번 (12,000자).
- 글자 표가 12바이트 × 글자 수라 한국어 세트는 표만 약 145 KB. 줄이고 싶으면 아래 "부분 집합".

## 만들기 (Studio 명령)

```
mono42-studio font IN.bdf OUT.m42f [--set ko|ascii|all] [--chars FILE...]
```

| 옵션 | 넣는 글자 |
|---|---|
| `--set ascii` | 0x20 ~ 0x7E |
| `--set ko` (기본) | ASCII · 라틴-1 기호 · 문장 부호 · 화살표 · 동그라미 숫자 · 상자 그리기 · 도형 · 기호(★ ♥) · CJK 문장 부호 · 한글 자모 · 한글 음절 11,172자 · 전각 (`crates/assets/src/ranges.rs`) |
| `--set all` | 원본에 있는 모든 글자 |
| `--chars FILE...` | 파일들에 실제로 쓰인 글자 + ASCII (**부분 집합**). 예: 게임의 `.lua` · 대사 파일 |

부분 집합 예: 예시 게임 `main.lua` 만으로 만들면 Galmuri11 이 **3.8 KB** (한국어 세트 408 KB). 기기에 카트를 넣을 때 쓰기 좋다.

코드: `crates/assets` (`bdf.rs` BDF 읽기 · `m42f.rs` 쓰기 · `ranges.rs` 글자 고르기). 시험 4개.

## 기기로 보내기

기기는 글꼴을 플래시 자산 영역 (M42A 묶음) 에서 읽는다. Studio 가 내장 글꼴로 묶음을 만들어 Device ▸ Device update… (Built-in fonts) 로 보낸다 — `mono42-studio asset OUT.bin` 으로 파일도 만든다. [14-device-update.md](14-device-update.md) 「글꼴 자산 만들기」.

## 런타임 · 호스트

| 함수 (`m42.h`) | 설명 |
|---|---|
| `m42_font_add(name, data, len)` | 등록 (최대 `M42_FONT_MAX` = 8개, 이름 15자). 같은 이름이면 바꿈. **데이터를 복사하지 않는다** — 등록한 쪽이 계속 들고 있어야 함 |
| `m42_font_use(name)` / `m42_font_current()` | 고르기 / 지금 이름 |
| `m42_font_line_height()` | 줄 높이 |
| `m42_text_ex(x, y, s, opt)` | 옵션 붙은 글자 (`m42_text_opt_t { c, scale, outline, wrap }`) |
| `m42_text_size(s, opt, &w, &h)` | 크기만 |

- 시뮬레이터: `runtime-sys` 가 `include_bytes!` 로 `runtime/fonts/*.m42f` 를 실행 파일에 넣고, 처음 `Vm::lock()` 때 등록한다 (`BUILTIN_FONTS`).
- 펌웨어 (만들 것): `.m42f` 를 플래시에 넣고(`.incbin` 또는 C 배열) 시작할 때 등록. `runtime/fonts/` 에는 `.c` 가 없어 GLOB 빌드에 영향 없다.
- 그리기: 테두리를 먼저 (글자 점마다 둘레 8방향), 그 위에 글자. 회색 글자도 화면 좌표에 고정된 무늬.
- 크기 (arm-check): `m42_font.c` 코드 약 15 KB (그중 `default` 글꼴 데이터 14 KB). Galmuri 데이터는 플래시에 따로.

## 남은 것

- **TTF → `.m42f`**: 원하는 크기로 래스터화 (`fontdue` 등, 1비트로 문턱값). 픽셀 글꼴이 아닌 것은 작은 크기에서 뭉개지므로 미리보기와 같이
- **Studio 화면**: 글꼴 미리보기 · 부분 집합 만들기 버튼 (ASSETS 구역)
- **카트 글꼴**: 카트 `fonts/` 폴더의 `.m42f` 를 불러올 때 등록 (`cart.json` 에 이름). 지금은 내장 글꼴만
- 기기에서 한국어 세트 두 개(약 740 KB)를 플래시에 둘지, 카트마다 부분 집합으로 할지 — 플래시 16 MB 라 둘 다 가능

## 벡터 글꼴을 1비트로 (비교)

![글꼴 비교](images/font-compare.png)

둥근모 · galmuri11 은 런타임으로, 나눔고딕 · Noto Sans KR (둘 다 OFL) 은 FreeType 으로 안티에일리어싱 없이 그린 것 (기기에 넣으면 이렇게 보인다). 2 배 확대.

- 16px 대사: 둥근모 · galmuri11 이 가장 안정적. 나눔고딕은 힌팅이 좋아 쓸 만하지만 가늘다. Noto Sans KR 은 획 굵기가 들쭉날쭉하고 Bold 는 받침이 뭉개진다.
- 12px 이하: 픽셀 글꼴만 (나눔고딕 12px 은 `뷁똠햏` 이 안 읽힌다).
- 24px 넘는 제목 · 큰 숫자: 벡터 글꼴을 미리 비트맵으로 바꿔 넣는 것이 좋다 (32px 은 픽셀 글꼴 2 배보다 매끈).
- 기기에서 벡터를 직접 그리지 않는다 — 결과는 미리 바꾼 것과 같고 CPU · 메모리만 쓴다.

## 무료 고딕 비트맵 후보 (비교)

![고딕 비트맵 비교](images/font-gothic.png)

BDF 를 그대로 그린 것 (2 배 확대). □ = 그 글꼴에 없는 글자.

| 글꼴 | 라이선스 | 한글 | 메모 |
|---|---|---|---|
| GalmuriMono11 | OFL | 11,172 자 | 갈무리 고정폭. 원본이 이미 `target/fonts-src/galmuri-*` 에 있어 넣기 쉽다 |
| GNU Unifont 18.0.02 | GPL + 글꼴 예외 / OFL | 11,172 자 | 16×16 고정폭, 가늘고 단정 |
| Ark Pixel 12px 2026.11.10 | OFL | **없음** | ko 판에도 한글 음절이 없다 (한자 · 가나 위주) |
| 백묵 돋움 · 굴림 · 바탕 (baekmuk-bdf 2.2) | 백묵 (저작권 표시 · 감사 문구 조건으로 자유) | **완성형 2,350 자** | KS X 1001 코드. `뷁 · 똠 · 햏` 같은 글자가 없고 영문도 따로. 10 ~ 24px · 굵게 |

- 한글 11,172 자가 다 있어야 대사를 마음대로 쓸 수 있다 → 백묵은 그대로는 맞지 않는다 (없는 글자를 다른 글꼴에서 빌리면 모양이 섞인다).
