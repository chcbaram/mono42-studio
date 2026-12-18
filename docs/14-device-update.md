# 14. 기기 업데이트 · 기기 CLI

Studio 에서 USB 로 기기 펌웨어와 글꼴 자산을 올리고 (Device ▸ Device update…), 기기 명령줄 (CLI) 을 아래 패널 DEVICE CLI 탭에서 쓴다. 프로토콜은 펌웨어 43 단계 (mono42 `firmware/docs/43-usb-download.md` §3, `boot_cmd.h`, `tools/cmdproto.py` · `download.py`) 와 같다.

## 단계

| 단계 | 내용 | 상태 |
|---|---|---|
| 1 | 로컬 빌드 폴더의 파일을 골라 올림: 펌웨어 `mono42-fw-app.bin` (앱 TAG 포함), 글꼴 자산 (펌웨어 도구가 만든 M42A) | **됨** (2026-12-19) |
| 2 | 글꼴 자산을 Studio 가 직접 만듦 (`mkasset.py` 와 같은 M42A, Rust) — 아래 「글꼴 자산 만들기」 | **됨** (2026-12-19) |
| 3 | GitHub 릴리스에서 펌웨어 받기 | 할 일 |
| 4 | 게임 올리기 · 기기 게임 관리 (아래 「기기 게임 관리 (계획)」): 펌웨어 53 (카트 실행기) 부터 SD `/games/<폴더>/cart.json` 게임이 내장 뒤에 붙어 돈다 (읽는 키 id · title · version · author · entry · cover, 저장 `save.m42` 도 SD). 정식 파일 주고받기는 펌웨어 61 (CDC 1 패킷) — 그때 붙인다. 기기가 남기는 `.cover.pbm` (점 파일) 은 주고받기에서 건너뛴다 | 할 일 |

## USB 포트

기기는 USB CDC 두 개를 연다. macOS 에서는 두 `cu` 포트 중 **낮은 번호 = CDC 0 (CLI)**, **높은 번호 = CDC 1 (DATA, 패킷)**.

| VID:PID | 무엇 |
|---|---|
| CAFE:4D42 | 앱 (게임기 펌웨어) — 패킷 데이터 최대 1024 B |
| CAFE:4D43 | 부트로더 — 패킷 데이터 최대 4100 B |

DATA 포트를 열 때 DTR 을 켠다 — 기기 런처 상단 바의 Studio 연결 아이콘이 이것을 본다 (펌웨어 53). `crates/app/src/device.rs` 의 `board_ports` 가 VID/PID 로 거르고 (`/dev/tty.*` 는 빼고) 정렬한다. `find_data_port` = 두 번째, `find_cli_port` = 첫 번째.

## 패킷 (`crates/proto`)

`02 FD type cmd(u16) err(u16) len(u16) data checksum` (little endian, checksum = 앞 바이트 합의 2 의 보수). 기기가 섞어 보내는 LOG 패킷 (type 3) 은 건너뛴다. `Parser` 는 쓰레기 바이트 · 틀린 checksum 을 넘긴다. `no_std` (alloc 만).

| 명령 | 값 | 내용 |
|---|---|---|
| INFO | 0x00 | `boot_info_t` 104 B (+ cmd_ver 부터 20 B 확장) — 부트로더 / 앱, 자산 영역 |
| VERSION | 0x01 | 76 B — 펌웨어 · 부트로더 버전 |
| FW_BEGIN · ERASE · WRITE · READ · END | 0x02 ~ 0x06 | 쓰기 (4 KB 조각), END → [size][crc] |
| FW_UPDATE | 0x08 | 앱 → 부트로더로 |
| FW_JUMP | 0x09 | 부트로더 → 앱 |
| FW_CRC | 0x0A | [off][len][target] → crc |
| RESET | 0x21 | |

대상: FW 0 (0x040000, 앞 4 KB 가 TAG, 이미지 0x041000), ASSET 3 (0x620000, 2 MB).

파일 검사: 앱 TAG (`mkapp.py`: magic "M42P" · fmt · addr · size · crc · ver[32] · tag_crc = 앞 52 B 의 CRC32) 는 이미지 CRC 까지 맞춰 보고, 자산 M42A 머리 (48 B: magic · fmt · count · size · crc · ver · tag[24], crc 는 머리 뒤 전체) 도 CRC 를 본다. 틀리면 창에서 보내기를 막는다.

## 흐름 (`download.py` 와 같음)

1. 64 KB 블록마다 FW_CRC 로 기기와 견줌 — 모두 같으면 리셋 없이 끝 (0.1 ~ 0.3 초)
2. FW_UPDATE → 부트로더 포트 (4D43) 가 나올 때까지 기다림
3. BEGIN → 바뀐 블록만 ERASE · WRITE (모두 0xFF 인 조각은 건너뜀). 펌웨어 TAG 조각은 맨 나중에 (중간에 끊겨도 부트로더가 깨진 앱으로 뛰지 않게)
4. END 의 CRC 를 PC 가 계산한 값과 견줌
5. JUMP → 앱 포트 (4D42) 를 기다려 버전 확인

`Write all blocks (don't compare)` (명령은 `--full`) 은 1 을 건너뛰고 모두 쓴다. 실측 (2026-12-19, 앱 V261219R46 · 부트로더 B261219R7): 펌웨어 12/12 블록 + 글꼴 0/25 블록 9.8 초, 다시 하면 0 블록.

## Studio 창 — Device ▸ Device update…

![](images/device-update.png)

- DEVICE: 붙은 기기 (앱 / 부트로더) · 펌웨어 버전 · 포트, Refresh
- SEND FW: 켜기 · 경로 · Browse… · 파일 설명 (버전 · 크기 · CRC, 틀리면 빨강)
- SEND FONTS: **Built-in fonts (Studio)** (기본 — Studio 에 든 글꼴로 만든 묶음, 항목 이름 · 크기 · CRC, Save as… 로 asset.bin 저장) 또는 **File** (펌웨어 도구가 만든 asset.bin 등)
- 경로 · 글꼴 출처는 저장된다 (`device_fw_bin` · `device_asset_bin` · `device_asset_file`)
- Check (견주기만) · Update · Close, 진행 막대 · 결과 · 기록. 하는 중에는 닫히지 않는다

## 명령줄

```sh
mono42-studio device info
mono42-studio device check  --fw build/mono42-fw-app.bin --fonts builtin   # builtin = Studio 내장 글꼴로 만든 묶음
mono42-studio device update --fw build/mono42-fw-app.bin --fonts asset.bin [--full]
```

창과 같은 코드 (`device::run`) 를 쓴다.

## 글꼴 자산 만들기

Studio 는 시뮬레이터가 쓰는 글꼴 (`runtime/fonts/*.m42f`, `mono42_runtime_sys::BUILTIN_FONTS`) 을 몸에 담고 있다. 이것으로 M42A 를 만든다 (`mono42_proto::build_asset`, 앱 `device::builtin_asset`).

- 바이트가 펌웨어 `tools/mkasset.py` 와 같다: 이름순, 표 32 B (name[24] · ofs · len), 항목 4 B 정렬, ver 1 · tag "fonts". 확인 (2026-12-19): 내장 글꼴 4 개 묶음이 `mkasset.py` 결과 · 펌웨어 빌드의 `build/asset/asset.bin` 과 `cmp` 로 같음 (1,594,168 B, crc 60FC74FA), 기기와 견주면 0/25 블록
- 펌웨어는 자산에서 이름으로 찾는다 (`galmuri9` · `galmuri11` · `galmuri11b` · `neodgm`) — 그래서 내장 묶음은 네 개 모두 넣는다. 새 글꼴을 펌웨어가 쓰게 하려면 펌웨어의 이름 목록도 같이 바꿔야 한다
- 글꼴을 바꾸는 순서: BDF → `.m42f` (`mono42-studio font`, 05 문서) → `runtime/fonts` → Studio 빌드 → Device update (Built-in fonts). 펌웨어를 다시 빌드하지 않아도 된다

```sh
mono42-studio asset OUT.bin                                   # 내장 글꼴 → asset.bin (mkasset 과 같은 바이트)
mono42-studio asset OUT.bin a.m42f b.m42f [--ver N] [--tag T]  # 고른 파일로 (이름 = 파일 이름에서 확장자 뺀 것)
```

## 기기 게임 관리 (계획)

2026-12-19 사용자 요청으로 로드맵에 넣음 — **아직 만들지 않는다** (사용자: 대기). 펌웨어 60 (장치 프로토콜) · 61 (파일 주고받기) · 62 (RUN / STOP / SHOT / LOG) 뒤, 펌웨어 63 (studio 쪽 연결) 과 같이.

**Studio — Device ▸ Device games… 창**

| 칸 | 내용 |
|---|---|
| 목록 | 기기 게임: 내장 / SD, id · 제목 · 버전 · 크기 · 저장 (`save.m42`) 있음 |
| 견주기 | 열린 프로젝트 · 예제와 버전을 견줘 「기기가 옛 버전」 표시 |
| Install | 지금 프로젝트 (또는 예제) 를 SD `/games/<id>/` 로 — 기기에 필요한 파일만 (`tools/builtin-games.py` 와 같은 거르기: `*.md` · CLAUDE.md · `.mcp.json` · 점 파일 · `save.m42` 빼기) |
| Update | 바뀐 파일만 다시 보냄 (CRC 견주기) |
| Delete | SD 게임 폴더 지우기 (저장도 같이 지울지 묻는다). 내장 게임은 지울 수 없음 |
| Delete save · Get save | 저장만 지우기 · PC 로 가져오기 (내장 게임도 — 내장 게임 저장은 SD 가 아니라 플래시 lfs `save/<id>.m42`, 머리 12 B "M4SV" · 길이 · crc 를 떼고 프로젝트 `save.m42` 로) |

기기가 남기는 `.cover.pbm` 은 목록 · 주고받기에서 건너뛴다. 한 번에 하나의 기기 (기기 고르기 · 계속 연결은 같은 단계).

**펌웨어 61 에 더해 달라고 한 것** (펌웨어 세션에 부탁, 2026-12-19)
- `rm` — 게임 폴더 지우기 (안의 파일까지), 저장을 남길지 선택
- 게임 목록 응답 — 폴더마다 cart.json 의 id · 제목 · 버전, 전체 크기, 저장 있음, 내장 여부
- 내장 게임 폴더 지우기는 막기 (저장만 지울 수 있음 — 플래시 lfs `save/<id>.m42`)

펌웨어 세션이 61 로드맵에 rm · 게임 목록 응답 · 내장 보호 · 저장 받기를 적었다 (5e1df64, 형식은 61 때 같이). 플래시 배치 (5e1df64): 자산 0x620000 2 MB · 게임 영역 0x820000 ~ 0xF80000 (7.3 MB) · lfs 0xF80000 ~ 512 KB. Studio 는 배치를 박아 두지 않고 INFO 에서 받는다

## DEVICE CLI 탭

아래 패널 탭 CONSOLE | TERMINAL | DEVICE CLI (터미널이 오른쪽이면 CONSOLE | DEVICE CLI). Connect 를 누르면 CLI 포트 (CDC 0) 를 115200 으로 열어 Studio 터미널 화면 (`term.rs` `Term::open_serial`, 08 문서) 에 붙인다.

- 기기 CLI 는 줄바꿈을 LF 로만 보내서 터미널이 CR 을 붙인다 (터미널 앱의 「LF 에 CR 붙이기」)
- 업데이트 (CDC 1) 와 다른 포트라 같이 써도 된다. 업데이트로 기기가 리셋되면 「끊김 — 기다리는 중」 으로 바뀌고 포트가 다시 나오면 1 초 안에 스스로 붙는다
- baram-term 등이 CLI 포트를 쥐고 있으면 열리지 않는다 (오류 줄에 안내) — 먼저 놓는다

![](images/device-cli.png)

캡처: `MONO42_DIALOG=update` (창 열기) · `MONO42_DIALOG=cli` (탭 열고 붙기, `MONO42_CLI_SEND=info` 로 명령 보내기).
