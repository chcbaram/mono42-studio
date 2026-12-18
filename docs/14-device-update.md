# 14. 기기 업데이트 · 기기 CLI

Studio 에서 USB 로 기기 펌웨어와 글꼴 자산을 올리고 (Device ▸ Device update…), 기기 명령줄 (CLI) 을 아래 패널 DEVICE CLI 탭에서 쓴다. 프로토콜은 펌웨어 43 단계 (mono42 `firmware/docs/43-usb-download.md` §3, `boot_cmd.h`, `tools/cmdproto.py` · `download.py`) 와 같다.

## 단계

| 단계 | 내용 | 상태 |
|---|---|---|
| 1 | 로컬 빌드 폴더의 파일을 골라 올림: 펌웨어 `mono42-fw-app.bin` (앱 TAG 포함), 글꼴 자산 (펌웨어 도구가 만든 M42A) | **됨** (2026-12-19) |
| 2 | 글꼴 자산을 Studio 가 직접 만듦 (`mkasset.py` 와 같은 M42A, Rust) — 글꼴을 고르고 바로 받기 | 할 일 |
| 3 | GitHub 릴리스에서 펌웨어 받기 | 할 일 |
| 4 | 게임 올리기 (펌웨어에 게임 영역이 생기면, `builtin` 이 아닌 게임 — 06 문서) | 할 일 |

## USB 포트

기기는 USB CDC 두 개를 연다. macOS 에서는 두 `cu` 포트 중 **낮은 번호 = CDC 0 (CLI)**, **높은 번호 = CDC 1 (DATA, 패킷)**.

| VID:PID | 무엇 |
|---|---|
| CAFE:4D42 | 앱 (게임기 펌웨어) — 패킷 데이터 최대 1024 B |
| CAFE:4D43 | 부트로더 — 패킷 데이터 최대 4100 B |

`crates/app/src/device.rs` 의 `board_ports` 가 VID/PID 로 거르고 (`/dev/tty.*` 는 빼고) 정렬한다. `find_data_port` = 두 번째, `find_cli_port` = 첫 번째.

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
- 보낼 파일 두 줄 (펌웨어 · 글꼴): 켜기 · 경로 · Browse… · 파일 설명 (버전 · 크기 · CRC, 틀리면 빨강). 경로는 저장된다 (`device_fw_bin` · `device_asset_bin`)
- Check (견주기만) · Update · Close, 진행 막대 · 결과 · 기록. 하는 중에는 닫히지 않는다

## 명령줄

```sh
mono42-studio device info
mono42-studio device check  --fw build/mono42-fw-app.bin --fonts asset.bin
mono42-studio device update --fw build/mono42-fw-app.bin --fonts asset.bin [--full]
```

창과 같은 코드 (`device::run`) 를 쓴다.

## DEVICE CLI 탭

아래 패널 탭 CONSOLE | TERMINAL | DEVICE CLI (터미널이 오른쪽이면 CONSOLE | DEVICE CLI). Connect 를 누르면 CLI 포트 (CDC 0) 를 115200 으로 열어 Studio 터미널 화면 (`term.rs` `Term::open_serial`, 08 문서) 에 붙인다.

- 기기 CLI 는 줄바꿈을 LF 로만 보내서 터미널이 CR 을 붙인다 (터미널 앱의 「LF 에 CR 붙이기」)
- 업데이트 (CDC 1) 와 다른 포트라 같이 써도 된다. 업데이트로 기기가 리셋되면 「끊김 — 기다리는 중」 으로 바뀌고 포트가 다시 나오면 1 초 안에 스스로 붙는다
- baram-term 등이 CLI 포트를 쥐고 있으면 열리지 않는다 (오류 줄에 안내) — 먼저 놓는다

![](images/device-cli.png)

캡처: `MONO42_DIALOG=update` (창 열기) · `MONO42_DIALOG=cli` (탭 열고 붙기, `MONO42_CLI_SEND=info` 로 명령 보내기).
