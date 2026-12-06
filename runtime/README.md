# runtime/ — MONO42 게임 런타임 (C + Lua 5.4)

펌웨어(RP2350B, arm)와 PC 시뮬레이터(`crates/runtime-sys` 가 `cc` 로 빌드해 Rust 에 정적 링크)가 **같이 쓰는 소스 한 벌**.
자세한 설명: [`docs/02-runtime.md`](../docs/02-runtime.md), 그림: [`docs/09-game-lifecycle.md`](../docs/09-game-lifecycle.md).

| 폴더 | 내용 |
|---|---|
| `include/` | 공개 헤더 `m42.h` |
| `src/` | 엔진: 프레임버퍼 · 글자 · 스프라이트 · 버튼 · 기록 · 저장(`save.m42`) · Lua 바인딩 (require · 저장은 호스트가 준 읽기 · 쓰기 함수로) |
| `fonts/` | 내장 글꼴 `.m42f` (Galmuri, OFL). `.c` 없음 |
| `lua/` | Lua 5.4.9 원본 (쓰지 않는 파일만 뺐다, `lua/VERSION.md`) |

규칙
- 하드웨어 레지스터 · OS 호출을 여기 두지 않는다. 화면 · 소리 · 버튼은 호스트(펌웨어 / 시뮬레이터)가 맡는다.
- 폴더 안 `.c` 는 모두 빌드되는 전제다 (펌웨어 GLOB · `build.rs` 같은 목록). 빌드하면 안 되는 파일을 두지 않는다.
- 호스트별 차이는 `m42_config.h` (호스트 쪽 include 경로에 둔다).
- 바꾼 뒤 `cargo test` 와 `tools/arm-check.sh` 둘 다 통과시킨다.
