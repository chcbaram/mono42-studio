# 01. 저장소 구조 · 빌드

## 폴더

전체 블록도는 [09-game-lifecycle.md](09-game-lifecycle.md) 1절.

```
mono42-studio/
├─ Cargo.toml              Rust 워크스페이스 (크레이트 5개)
├─ rust-toolchain.toml     stable + clippy · rustfmt
├─ rustfmt.toml            max_width 120 (baram-can-studio 와 같게)
├─ crates/
│  ├─ app/                 mono42-studio 실행 파일 (egui · eframe 0.37)
│  │  ├─ src/
│  │  │  ├─ main.rs        진입점. 하위 명령 `new` · `run` · `icon` · `font`, 창 아이콘
│  │  │  ├─ app.rs         STUDIO 화면: 메뉴 · 상태 줄 · 3단 배치 · 편집기 · 콘솔 · STATS
│  │  │  ├─ project.rs     프로젝트 폴더 · 틀 · 파일 감시 상태 · CLAUDE.md (06 문서)
│  │  │  ├─ mcp_tools.rs   MCP 도구 (sim_run · sim_explore · api_reference · template_list · project_new), `mcp` 하위 명령
│  │  │  ├─ link.rs        Studio 창 ↔ MCP 프로세스 연결 (127.0.0.1 + token, studio_* 도구)
│  │  │  ├─ highlight.rs   편집기 Lua 문법 색 (작은 토크나이저 → LayoutJob, 03 문서)
│  │  │  ├─ find.rs        편집기 찾기 · 바꾸기 (03 문서)
│  │  │  ├─ term.rs        Studio 안 터미널 (portable-pty + vt100 + egui 그리기, 키 · IME · 복사, 08 문서)
│  │  │  ├─ terminal.rs    바깥 터미널 창에서 Claude Code 켜기 (macOS .command · Windows wt · Linux)
│  │  │  ├─ cli.rs         창 없이: new (틀에서 만들기) · run (돌려서 기록 · 오류 · PNG)
│  │  │  ├─ sim.rs         시뮬레이터: 런타임을 27 fps (cart.json 의 fps) 로 돌리고 기록 · 오류 · 통계를 모음
│  │  │  ├─ net.rs         시뮬레이터 두 개 잇기 (2인용, 15 문서)
│  │  │  ├─ shell.rs       시뮬레이터 본체 모양 (노란 MONO42) · 화면 버튼 입력 · 키보드 배치
│  │  │  ├─ icon.rs        앱 아이콘을 코드로 그림 (PNG · .icns · .ico)
│  │  │  ├─ theme.rs       레트로 테마 (baram-can-studio 에서 복사)
│  │  │  └─ dev.rs         개발용 화면 캡처 (MONO42_SCREENSHOT)
│  │  └─ assets/
│  │     ├─ fonts/         BaramCanMono (D2Coding 기반, OFL)
│  │     ├─ templates/     내장 틀 collect (모으기) · rpg (RPG 킷: rpg.lua 엔진 + story.lua · art.lua) · blank
│  │     └─ project/CLAUDE.md  프로젝트마다 만드는 Claude Code 안내 원본
│  ├─ runtime-sys/         /runtime 의 C 소스 + Lua 를 cc 로 빌드해 링크, 안전한 감싸기 `Vm`, 내장 글꼴 등록
│  ├─ assets/              에셋 변환 (의존성 없음): BDF 읽기 · .m42f 쓰기 · 글자 범위 (05 문서)
│  ├─ mcp/                 MCP 프로토콜 (JSON-RPC 2.0 stdio, 의존성 serde_json 만). 도구는 app 이 준다 (07 문서)
│  └─ proto/               USB CDC 패킷 프로토콜 (no_std — 패킷 · 파서 · INFO · 앱 TAG · M42A 머리 · 묶음 만들기, 14 문서)
├─ runtime/                게임 런타임 C 소스 한 벌 — 펌웨어와 시뮬레이터가 같이 쓴다 (02 문서)
│  ├─ include/m42.h        공개 헤더
│  ├─ src/                 엔진 (그리기 · 글자 · 스프라이트 · 버튼 · 기록 · 맵 · 대화창 · 저장 · Lua 바인딩)
│  ├─ fonts/               내장 글꼴 .m42f (Galmuri 9 · 11, OFL) — tools/gen-fonts.sh 로 만듦
│  └─ lua/                 Lua 5.4.9 원본 (쓰지 않는 파일만 뺌, VERSION.md)
├─ tools/
│  ├─ gen-doc-images.py    docs/images/*.svg 블록도를 만듦 (그림은 이 파일을 고쳐 다시 만든다)
│  ├─ arm-check.sh         runtime/ 을 Cortex-M33 으로 컴파일만 해 보고 크기를 보임
│  ├─ gen-fonts.sh         Galmuri 원본을 받아(체크섬 확인) runtime/fonts/*.m42f 를 다시 만듦
│  ├─ png2sprite.py        흰 바탕 캐릭터 시트 PNG → 스프라이트 글자 그림 Lua (자동으로 잘라 같은 비율로 줄임, clean · gray, Pillow 필요)
│  └─ port-baram.py        「바람의 펌웨어 수련기」(nu40dk-kit) story.py · 그림 → games/baram/*.lua (한 번 옮길 때 쓴 것)
├─ games/
│  ├─ baram/               「바람의 펌웨어 수련기」 RPG 킷 판 (게임 폴더 — Studio 에서 열면 플레이, 10 문서)
│  ├─ bugtap/              버그 잡기 — 터치 API 예제 (02 문서 "터치")
│  ├─ nettest/             둘이 별 줍기 — 2인용 net 시험 (15 문서, 예제 목록에 없음)
│  ├─ tiltball/            공 굴리기 — 기울기 · 진동 API 예제 (02 문서 "진동 · 기울기")
│  ├─ blocks/              블록 쌓기 — 떨어지는 블록 퍼즐 (줄 지우기 · 단계)
│  ├─ bricks/              벽돌 깨기 — 판으로 공을 튕겨 벽돌을 깸 (방향키 · 끌기 · 기울이기)
│  ├─ timer/               타이머 — 앱 예제: 시계 (date) · 포모도로 · 타이머 · 스톱워치
│  ├─ piano/               피아노 — 악기 API 예제: 건반 · 악기 12 가지 · 데모 곡 (멜로디 · 베이스 · 드럼)
│  ├─ jukebox/             주크박스 — MIDI 예제: songs/*.mid (Public Domain 곡 5) 골라 재생
│  └─ gildong/             길동, 새벽닭이 울기 전에 — 조선풍 시네마틱 플랫포머 (보류, 예제 목록에 없음 — File ▸ Open project 로 열기)
│                          모두 앱에 넣어 File > Examples 로 바로 연다 (project.rs EXAMPLES)
└─ docs/                  문서 (목차 README.md), images/ 는 블록도 SVG
```

## 크레이트 관계

```
mono42-studio (app) ──► mono42-assets  (font 하위 명령)
                    ──► mono42-runtime-sys ──► runtime/ (C) + runtime/lua/src (Lua)
                         (cc 로 정적 라이브러리 두 개: m42lua · mono42runtime)
                    ──► mono42-mcp     (mcp 하위 명령)
mono42-proto  app 의 기기 업데이트 (device.rs) 가 씀
```

- `runtime-sys/build.rs` 는 `runtime/lua/src/*.c` 와 `runtime/src/*.c` 를 **폴더째 모두** 빌드한다.
  펌웨어도 같은 폴더를 GLOB 으로 모두 빌드하므로, 두 쪽 빌드 목록이 저절로 같다 (04 문서).
- Lua 는 경고를 끄고(남의 코드, 수정하지 않음), 런타임은 경고를 켜고(`-Wall -Wextra`) 빌드한다.

## 실행 · 시험

| 할 일 | 명령 |
|---|---|
| 앱 실행 | `cargo run` (빠르게: `cargo run --release`) |
| 전체 시험 | `cargo test` — runtime-sys 26개 (그리기 · 한글 · 스프라이트 · 버튼 · 오류 · 무한 반복 · 힙 한도 · 난수 · 회색 · 글꼴 · require · 저장 · 맵 · 대화창 · 소리 · 악기 · MIDI · 터치 · 진동 · 기울기 · 시각), assets 4개 (BDF · .m42f · 글자 범위), app 40개 (… · MCP 도구 · 찾기 · 문법 색 · 터미널 · RPG 킷 · games/baram · 예제 아홉 · 입력 기록 문법), mcp 3개 (프로토콜 · base64), proto 8개 |
| 정적 검사 | `cargo clippy --all-targets` (경고 0 유지) |
| 서식 | `cargo fmt` |
| 기기용 컴파일 확인 | `tools/arm-check.sh` — arm-none-eabi-gcc, Cortex-M33, 펌웨어와 같은 `-Wall`. 링크는 안 함 |
| 배포용 아이콘 | `cargo run -- icon dist/icons` → `mono42-studio.png`(1024) · `.icns` · `.ico` |
| 프로젝트 만들기 | `cargo run -- new DIR [--template collect\|rpg\|blank] [--title T]` (06 문서) |
| MCP 서버 | `mono42-studio mcp` (Claude Code 가 `.mcp.json` 으로 켬, 07 문서) |
| 창 없이 돌리기 | `cargo run -- run DIR [--frames N] [--press SPEC] [--png FILE]` |
| 글꼴 변환 | `cargo run -- font IN.bdf OUT.m42f [--set ko\|ascii\|all] [--chars FILE...]` (05 문서) |
| 내장 글꼴 다시 만들기 | `tools/gen-fonts.sh` |
| 개발용 캡처 | `MONO42_SCREENSHOT=out.png cargo run` (03 문서) |

## 재사용한 것

| 가져온 곳 | 무엇 | 어디로 |
|---|---|---|
| baram-can-studio `crates/app/src/theme.rs` | 레트로 테마 · 메뉴 · 구역 제목 · 대화상자 | `crates/app/src/theme.rs` (복사, 공통 크레이트 분리는 미결정) |
| baram-can-studio `crates/app/assets/fonts/` | BaramCanMono 글꼴 | `crates/app/assets/fonts/` |
| baram-can-studio `icon.rs` · `dev.rs` | 아이콘을 코드로 그리는 방식 · 캡처 방식 | `icon.rs` · `dev.rs` (그림은 새로) |
| nu40dk-kit `11_game` `hw/driver/hangul` | 16×16 조합형 한글 · 8×16 영문 글꼴 | `runtime/src/m42_font_data.h` (UTF-8 경로 표만) |
| lua.org | Lua 5.4.9 | `runtime/lua/src` |
| github.com/quiple/galmuri | Galmuri9 · 11 v2.40.4 (OFL 1.1) | `runtime/fonts/` (.m42f 로 변환) |
