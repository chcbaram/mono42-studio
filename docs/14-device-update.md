# 14. 기기 업데이트 · 기기 CLI

Studio 에서 USB 로 기기 펌웨어와 글꼴 자산을 올리고 (Device ▸ Device update…), 기기 명령줄 (CLI) 을 아래 패널 DEVICE CLI 탭에서 쓴다. 프로토콜은 펌웨어 43 단계 (mono42 `firmware/docs/43-usb-download.md` §3, `boot_cmd.h`, `tools/cmdproto.py` · `download.py`) 와 같다.

## 단계

| 단계 | 내용 | 상태 |
|---|---|---|
| 1 | 로컬 빌드 폴더의 파일을 골라 올림: 펌웨어 `mono42-fw-app.bin` (앱 TAG 포함), 글꼴 자산 (펌웨어 도구가 만든 M42A) | **됨** (2026-12-19) |
| 2 | 글꼴 자산을 Studio 가 직접 만듦 (`mkasset.py` 와 같은 M42A, Rust) — 아래 「글꼴 자산 만들기」 | **됨** (2026-12-19) |
| 3 | GitHub 릴리스에서 펌웨어 · 글꼴 · 무선 모듈 받기 — 아래 「GitHub 릴리스」 | **됨** (2026-12-24) |
| 3-1 | 새 보드 세팅 · 부트로더 업데이트 — 아래 「새 보드 세팅」 | **됨** (2026-12-24) |
| 4 | 기기 연결 · 기기 게임 관리 (아래 「기기 연결 · 게임 관리」): Device ▸ Connect (PING), Device games… (게임 넣기 · 업데이트 · 지우기 · 저장) — 펌웨어 60 · 61 | **됨** (2026-12-19) |
| 5 | 도구 줄: 기기 고르기 · Connect / Disconnect · Scan │ Run · Stop · Push · Shot, 기기 게임 로그를 CONSOLE 로 — 펌웨어 62 | **됨** (2026-12-19) |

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

표 하나로 본다: 체크 · **ON DEVICE** (기기 것) · **NEW** (보낼 것) · same / update / older · File…. 보낼 것은 **SOURCE** 에서 고른다: GitHub (최신 릴리스) · Files (직접 고른 파일). 아래 표는 Files 일 때.

| 줄 | 기기 것 | 보낼 것 |
|---|---|---|
| Firmware | 앱 판 | `mono42-fw-app.bin` |
| Fonts | 자산 crc | 「Studio 내장」 (기본) 또는 File… 로 고른 asset.bin (「내장」 단추로 되돌림) |
| Wireless | 모듈 판 (비었거나 다른 펌웨어면 no answer) | 모듈 이미지 (아래 「무선 모듈」) |

- NEW 를 가리키면 경로 · 크기 · crc. 종류가 다른 파일은 빨간 not firmware · not fonts · not nRF52840, 못 읽으면 can't read (가리키면 까닭) 이고 체크할 수 없다
- same / update 는 판과 crc 로 본다 (모듈은 판만). 실제로는 보낼 때 블록마다 견준다
- DETAILS (접어 둠): Write all blocks · 내장 글꼴 저장 · 기록. 견주기만 하는 Check 는 표가 대신해서 창에서 뺐다 (명령줄에는 있음)
- 경로 · 글꼴 출처는 저장된다 (`device_fw_bin` · `device_asset_bin` · `device_asset_file` · `device_rf_bin`). `MONO42_FW_BIN` 등으로 채운 시험용 경로는 저장하지 않는다
- older = 기기 것이 더 새것 (체크하면 옛 판으로 되돌린다)
- 하는 중에는 닫히지 않는다

## GitHub 릴리스

펌웨어 저장소가 릴리스마다 이미지와 `manifest.json` 을 올린다 (정본: mono42 `firmware/docs/47-release.md`). 코드는 `crates/app/src/release.rs`.

- 늘 최신 릴리스를 찾는다: GitHub API (`releases/latest`) 에 판을 묻고 그 릴리스의 `manifest.json` 과 파일을 받는다. API 가 안 되면 (로그인 없이 한 시간에 60 번) `releases/latest/download/` 주소로. 처음에는 이 주소만 썼는데 R18 을 올린 뒤 몇 분 동안 R17 을 주었다. 보내는 것은 파일 요청뿐이다 (User-Agent `mono42-studio`)
- **네트워크는 업데이트 창을 GitHub 로 열거나 Reload 를 누를 때, `--latest` · `device release` 때만** 쓴다. 켤 때 저절로 확인하지 않는다
- 받은 파일은 크기 · sha256 을 본 뒤 앱 데이터 폴더 `releases/<판>/` 에 두고 다시 쓴다. 목록의 파일 이름은 경로가 될 수 없는 글자만 받는다. 그 뒤는 고른 파일과 같은 검사 (TAG · M42A · 벡터) 와 같은 굽기
- 기기와 다른 것만 저절로 체크한다. 기기 것이 더 새것이면 (older) 체크하지 않는다
- 부트로더 (`boot`) 는 이 표에 없다 → 아래 「새 보드 세팅」
- 출처는 저장된다 (`device_update_src`). 처음은 GitHub, 전부터 펌웨어 파일을 골라 쓰던 사람은 Files
- 시험: `MONO42_RELEASE_URL=http://127.0.0.1:8000/` (다른 자리의 묶음) · `MONO42_UPDATE_SRC=github|files` (저장하지 않음)

확인 (2026-12-24, 로컬 서버의 묶음): 옛 판 → 새 판 3.3 s, 모두 같으면 체크 없음, 틀린 해시 · 잘린 파일은 거절, 릴리스 없음 · 서버에 못 붙음은 빨간 글. GitHub 의 주소 전달 (리다이렉트) 은 다른 공개 저장소로 확인.

## 새 보드 세팅 — Device ▸ New board setup…

![](images/board-setup.png)

빈 보드를 GitHub 최신 릴리스로 끝까지 준비한다. **부트로더만 업데이트할 때도 여기서** (Bootloader 만 체크). 코드는 `setup.rs` · `setup_ui.rs`, 명령은 `device setup`.

| 단계 | 하는 일 |
|---|---|
| Bootloader | RP2350 롬의 드라이브 (BOOTSEL) 에 UF2 를 쓴다. 우리 펌웨어 · 부트로더가 돌면 1200 bps 터치로 저절로, 빈 보드는 **BOOT 를 누른 채 RESET**. 다시 뜨면 CRC 를 읽어 견준다 |
| Firmware · Fonts | 업데이트 창과 같은 길 (`device::update_now`) |
| Factory | 모델 · 기판 판 · 일련번호를 공장 설정에 (`DEV_HW_SET`, 펌웨어 66 7절). 일련번호는 비워도 된다 |
| Wireless | 업데이트 창과 같은 길. 빈 모듈 · 다른 펌웨어여도 |
| Parts check | `DEV_HW` 의 fail 을 알린다. SD 는 카드가 없어도 fail 이라 `no SD card` 로만 |

- 보드를 꽂고 빼면 저절로 알아챈다 (0.7 초마다). 필요한 단계만 체크하고, 끝난 단계는 체크를 푼다. 중간에 멈추면 **Start 를 다시 누르면 남은 것부터**
- **RP2350 보드가 둘 넘게 보이면 하지 않는다** (드라이브만으로는 어느 보드인지 알 수 없다). 다른 RP2350 보드 (Pico 2 등) 를 BOOTSEL 로 꽂아도 같은 드라이브로 보이니 주의
- UF2 는 쓰기 전에 본다: RP2350 용 · 빈틈없는 블록 · **부트로더 자리 (0 ~ 256 KB) 안** · `B…R…` 판. 앱 · 저장 · 공장 설정을 덮는 파일은 거절
- 있는 공장 기록은 저절로 바꾸지 않는다. 기록이 보이는데 Factory 를 직접 체크하면 바꾼다 (명령은 `--replace`)
- 부트로더의 same / update 는 앱 V261224R18 부터 (그 전 앱은 부트로더 자리의 CRC 를 거절한다 → `-`, 굽고 나서 「확인 못 함」)
- macOS 는 보드가 다시 켜질 때 「디스크를 제대로 추출하지 않음」 을 띄울 수 있다. 정상이다

확인 (2026-12-24, 첫 보드 · V261224R18): 앱 · 글꼴 · 공장 설정의 첫 4 KB 를 비워 앱 없음으로 만들고 드라이브에서 Start 한 번 → 10.8 s, 게임 · 저장 그대로. 앱이 도는 채로 전 과정 10.2 s. 다른 보드에서도 끝까지 됐다 (사용자 확인). 확인 못 함: 플래시가 통째로 빈 새 보드 · 부품이 고장 난 보드 · 윈도우 · 리눅스의 드라이브 찾기.

## 무선 모듈 (nRF52840) — 펌웨어 35-5 · V261224R12 부터

Device update 창의 Wireless 줄 또는 `--module FILE`. 파일은 mono42 저장소 `firmware/mono42-rf-nrf52` 의 빌드 결과 `zephyr.bin` (플래시 0 부터). 정본은 mono42 `firmware/docs/35-ble.md` 8절, 참조 `tools/rf.py`.

- 펌웨어 · 글꼴과 같이 고르면 **그것을 먼저** 하고 앱으로 돌아온 뒤 모듈을 굽는다 (모듈은 부트로더가 아니라 앱이 SWD 로 굽는다)
- 이미지를 기기 PSRAM 에 모두 보내고 (RF_BEGIN · DATA · END, crc 확인) 기기가 4 KB 마다 견줘 다른 곳만 쓴다. **RF_END 뒤에는 선이 빠져도 끝까지 굽는다.** 진행은 RF_STAT 100 ms 마다
- 보내기 전에 파일을 본다: 벡터 (스택이 nRF52840 SRAM 안 · 리셋 주소가 이미지 안) · 992 KB 까지 → RP2350 펌웨어를 잘못 고르면 여기서 멈춘다. 판은 이미지 안의 `N261224R12` 글자에서 찾는다
- Check 는 판 글자만 견준다 (내용을 읽는 명령이 없다). 내용은 구울 때 견준다
- 보호가 걸린 모듈 (RF_LOCKED 0x0071) 이면 「Erase the whole module first」 가 나타난다 (명령은 `--unlock`). 모듈의 등록까지 모두 지운다
- flags b15 `RF_UPDATE` 가 없으면 (옛 펌웨어) 펌웨어부터 올리라고 한다. BLE 로는 안 된다 (USB_ONLY)

실측 (2026-12-24, V261224R17 · N261224R12, 283 KB): 같은 이미지 4.0 s (0 / 71 페이지), 31 페이지 다름 8.8 s. 출고 펌웨어를 구우면 RF_BOOT 로 알리고, 답 없는 모듈에 다시 구우면 살아난다. 확인 못 함: 보호가 걸린 모듈 · 완전히 빈 모듈.

## 명령줄

```sh
mono42-studio device info
mono42-studio device check  --fw build/mono42-fw-app.bin --fonts builtin   # builtin = Studio 내장 글꼴로 만든 묶음
mono42-studio device update --fw build/mono42-fw-app.bin --fonts asset.bin [--full]
mono42-studio device update --module zephyr.bin [--unlock]                  # 무선 모듈
mono42-studio device setup [--only boot,firmware,…] [--serial S]            # 새 보드 세팅 (부트로더만: --only boot)
mono42-studio device release                                                # 최신 릴리스에 든 것
mono42-studio device update --latest                                        # 최신 릴리스로 (check 도 됨)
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

## 기기 연결 · 게임 관리

2026-12-19 만듦 (펌웨어 V261219R5 에서 확인). 코드: `conn.rs` (연결), `devfiles.rs` (파일 · 게임 명령), `games_ui.rs` (창), `crates/proto` (형식).

### 연결 — Device ▸ Connect / Disconnect

- 켜면 Studio 가 기기 앱의 CDC 1 을 열어 두고 **1 초마다 PING** → 런처 상단 Studio 아이콘. 붙을 때 PC 시각으로 기기 시계를 맞춘다 (TIME_SET)
- 기기 알림 (게임 시작 · 끝 (오류 글자) · SD 넣음 · 뺌 · 목록 바뀜) 을 받아 정보 · 목록을 다시 읽는다. PING 의 event_seq 가 건너뛰어도 다시 읽는다. 기록은 Device games 창의 DEVICE LOG
- 상태 줄: `● DEVICE MONO42 V261219R5 · ▶ <도는 게임>` · `SD 29.7 GB free` (꺼져 있으면 `DEVICE off`, 기기가 없으면 `looking…`)
- 켬 / 끔은 저장된다 (`device_connect`, 기본 끔). Device games 창을 열면 켠다. 끊기면 (리셋 · USB 뽑기) 1 초마다 다시 찾는다
- 포트는 한 프로그램만: **Device update 창이 열려 있는 동안은 놓는다**. 펌웨어 PC 도구 (download.py · files.py) 를 쓸 때는 Disconnect
- Studio 는 포트를 독점으로 연다 (serialport 기본 TIOCEXCL + flock) — 뒤에 여는 쪽은 Resource busy. 다른 도구가 **독점 없이 먼저** 열어 두면 macOS 는 둘이 받은 바이트를 나눠 가져 응답이 사라진다 (2026-12-19 겪음 → 펌웨어 도구도 pyserial exclusive=True 로)
- 끊긴 PUT 이 기기에 열려 있으면 10 초 동안 목록을 다시 읽지 않아서, install 은 시작할 때 PUT_ABORT 를 먼저 보낸다
- 펌웨어가 60 전이면 (DEV_INFO 를 모름) 「Device update 로 올린다」 오류

### BLE 연결 (펌웨어 35 · V261224R15 부터)

USB 케이블 없이 같은 일을 한다: 게임 넣기 · 실행 · 멈춤 · 화면 · 미러 · 원격 터치 / 기울기 · 컨트롤러 · 저장. **펌웨어 · 글꼴 업데이트와 DEVICE CLI 탭은 USB 만.**

1. 기기에서 무선을 켠다 — 런처 맨 위에서 아래로 쓸어내리기 (또는 START ▸ 설정) ▸ 무선. 부팅하면 늘 꺼져 있다
2. Studio 도구 줄 **Scan** → DEVICE 목록의 `[BLE] MONO42  C6:0B:…:AE:84  -67 dBm` 을 고른다. MAC 은 기기의 설정 창에도 나온다

![](images/device-ble.png)

- 코드: `ble.rs` (찾기 · 붙기 · 바이트, btleplug), `device.rs` 의 `Wire` (USB · BLE) 위에 같은 `Link`. 패킷은 CDC 1 과 똑같다. 정본은 mono42 `firmware/docs/35-ble.md` 14절
- 연결 열쇠는 `ble:<id>` (macOS 의 id 는 그 PC 에서만 통하는 UUID). `ble:` 만 주면 처음 찾은 기기
- MAC: macOS 가 주소를 알려 주지 않아 모듈이 광고에 싣는다 (N261224R14 부터). 옛 모듈은 한 번 붙은 뒤에 (RF_INFO) 보인다. 붙으면 DEVICE 칸에는 끝 네 자리만
- 왕복이 30 ms 라 PUT_DATA · GET_DATA · SHOT 은 답을 기다리지 않고 8 개 (8 KB) 까지 먼저 보낸다 (`Link::pipe`, 기기가 받아 두는 창 12 KB 아래). USB 는 예전처럼 하나씩
- **블루투스는 Scan 을 누르거나 BLE 기기를 고르기 전에는 건드리지 않는다** — macOS 가 권한을 물으므로 (Studio 를 켠 터미널 · 편집기 이름으로). 고른 것은 저장하지 않는다: Studio 를 새로 열면 USB 부터
- 끊기면 (멀어짐 · 무선 끔 · 리셋) 고른 기기가 다시 들릴 때까지 찾아 붙는다 (`[BLE] looking…`)
- 기기는 PC 하나만 받는다. 다른 PC (USB 가 늘 먼저) 가 쓰고 있으면 `busy — 다른 PC 가 쓰는 중` (CH_BUSY 0x0078) 을 보이고, 놓으면 저절로 붙는다. USB 로만 되는 명령은 USB_ONLY 0x0079
- 등록 · 암호화는 없다 (무선을 켠 동안 근처의 누구나 붙을 수 있음). 나중에 필요하면
- `.app` 으로 묶게 되면 Info.plist 에 `NSBluetoothAlwaysUsageDescription` 이 있어야 한다. 리눅스 빌드에는 `libdbus-1-dev` 가 더 든다

실측 (2026-12-24, 맥, 같은 책상, V261224R17): 붙어서 정보까지 1.3 s, CUBE 83 KB 설치 RAM 2.5 · SD 3.3 · FLASH 3.4 s (모두 같으면 0.3 s), 화면은 USB 로 받은 것과 같은 바이트, 되읽은 `main.lua` 원본과 같음, 미러 12 fps. 확인 못 함: 실제 윈도우 · 리눅스, 먼 거리, 오래 붙여 두기.

시험: `MONO42_DIALOG=devbar MONO42_BLE=1` (처음 찾은 BLE 기기로).

### 도구 줄 (메뉴 아래)

![](images/device-bar.png)

| 칸 | 하는 일 |
|---|---|
| DEVICE ▼ | 이름표 오른쪽 원 = 연결 상태 (붙으면 녹색 원, 아니면 흐린 빈 원). 막혀 있으면 (다른 Studio 창 · PC 도구가 포트를 쥠) 그 까닭 「port busy — …」. 꽂힌 보드 목록 (USB 일련번호로 두 포트를 묶음, 2 초마다 다시 찾음) — 고르면 그 보드에 붙는다. 부트로더로 떠 있는 보드는 고를 수 없음. 붙으면 `[USB] MONO42 V261219R5  cu.usbmodem…` · `[BLE] MONO42 V261224R32  AE84`. 근처의 BLE 기기도 같은 목록에 (아래 「BLE 연결」) |
| Connect / Disconnect / Stop | 연결 켜고 끄기 (Device 메뉴와 같음) — 펌웨어 PC 도구를 쓸 때 Disconnect. 글자는 실제 상태를 따름: 꺼 둠 = Connect, 붙어 있음 = Disconnect, 켜 두었지만 기기가 없어 찾는 중 (USB 뺌 · 오류) = Stop (눌러 찾기 멈춤, 꽂으면 저절로 붙음) |
| Scan | 꽂힌 보드 · 근처의 BLE 기기 다시 찾기 (BLE 는 5 초) |
| TARGET ▼ | 게임을 넣을 곳 (저장): **RAM** (PSRAM 에 올려 실행만 — 목록에 안 나옴, 다른 게임을 올리거나 재부팅하면 사라짐, 저장도 RAM 에만, Push 없음) · **SD** (`/games/<id>`) · **FLASH** (내부 플래시 게임 영역, 펌웨어를 올려도 남음). 못 쓰는 칸은 흐리게 — SD 는 카드가 없을 때 (「기기에 SD 카드가 없다」), RAM · FLASH 는 펌웨어 64 전 (DEV_INFO b11 · b10) 이거나 **크기 · 한도를 넘을 때** (RAM: 파일 합 > ram_max 3 MB, FLASH: 필요 자리 > 가장 큰 이어진 빈 자리, 둘 다 파일 128 개 · 경로 56 자 아래 · 폴더 48 자 아래 — `devfiles::fit`, 메시지 끝에 「SD 에서 실행 가능」). 골라 둔 것을 못 쓰게 되면 「FLASH ✕」 처럼 표시 · Run / Push 막고, 누르면 알림 창. 추가 파일 (소리 · 노래) 도 RAM · FLASH 에서 된다. 내장 게임과 같은 id 도 RAM · FLASH 로는 보내서 그 판을 실행 (자리를 밝혀서) |
| ▶ Run / ■ Stop | **한 단추**. 기기에서 게임이 안 돌면 「▶ Run」: 편집 중인 파일을 저장하고, 바뀐 파일만 기기로 보낸 뒤 (`/games/<id>`) 기기가 목록을 다시 읽으면 RUN (다른 게임이 돌고 있으면 STOP 뒤). 내장 게임 (같은 id) 은 보내지 않고 펌웨어에 든 판을 실행. 게임이 도는 동안 (DEV_INFO 도는 게임 · GAME_START / END 알림) 켜진 모양 「■ Stop」 — 누르면 멈춤 (가리키면 도는 게임 id). 아이콘 색 ▶ 초록 · ■ 빨강, 폭은 그대로 (`theme::fixed_toggle_icon`) |
| ⇪ Push (F6) | 보내기만 (실행 안 함). 내장 게임은 막음 |
| Shot | 기기 화면 (LCD 그대로 — 런처 · 일시정지 · 오류 화면도) 을 PNG 로 저장 (저장 창, 이름 `<id>-device-<시각>.png`) |
| Mirror (켜기) | 시뮬레이터 패널이 **기기 화면**을 보여 줌 (제목 「SIMULATOR — DEVICE 20 FPS」, 바뀐 줄만 받음 · 최대 30 fps). 시뮬레이터는 뒤에서 그대로 돈다. 🎮 Controller 와 같이 켜면 Studio 에서 기기 게임을 보며 조작. 펌웨어가 미러 전 (DEV_INFO b9 없음) 이면 막힘 |
| Touch (켜기) | 시뮬레이터 화면을 누르는 동안 기기에도 같은 자리를 누름 (GAME_TOUCH, 떼면 풂) |
| Tilt (켜기) | STATS 의 TILT 패드 값을 기기 기울기로 (GAME_TILT, x · y g → mg, z = √(1 − x² − y²)) — IMU 대신 |
| 🎮 Controller (켜기) | **컨트롤러 모드** — 기기 버튼 · 터치 · 기울기로 시뮬레이터를 움직인다 (키보드 · 게임패드 · 마우스와 함께, 기울기는 STATS TILT 패드도 따라감). 그동안 기기 버튼은 기기 게임 · 런처에 들어가지 않는다 (GRAB, 런처 제목 「Studio 컨트롤러」). Touch · Tilt (반대 방향) 는 끄고 막음. 펌웨어가 입력 읽기 전 (DEV_INFO b8 없음) 이면 막힘. 가리키면 받는 값 (buttons · touch · tilt mg). 저장하지 않음 (Studio 를 열 때마다 꺼짐) |
| 오른쪽 | 하는 일 진행 막대 · 마지막 결과 (오류는 빨강, 가리키면 전체) |

- 버튼은 글자가 바뀌어도 폭이 그대로 (`theme::fixed_button`)
- 기기 게임의 print · log · 런타임 오류 (traceback) 는 GAME_LOG 알림으로 와서 **CONSOLE 에 `[device]`** 로, 게임 시작 · 끝 (`[device] ▶ molly` · `■ molly error`) 도
- 형식: RUN 0x0300 · STOP 0x0301 · SHOT 0x0302 (1000 B 조각, 15000 B = 400×300 1비트, 한 줄 50 B, MSB 왼쪽, 1 = 검정) · KEY 0x0303 · STAT 0x0304 · STAT_EVENT 0x0305 (아직 Studio 가 쓰지 않음). 정본 mono42 `firmware/docs/62-game-commands.md`

- 원격 터치 · 기울기: GAME_TOUCH 0x0306 [mode u8 (0 풀기 · 1 누름)][x i16][y i16][ms u16], GAME_TILT 0x0307 [mode][x][y][z i16 mg][ms] (펌웨어 V261219R6). Studio 는 ms 0 (풀 때까지) 으로 넣고, 연결 스레드가 **바뀐 것만 · 마지막 값만** 보낸다 (끌기 중 밀리지 않게). 기기는 게임이 새로 시작하면 푸므로 GAME_START 뒤 다시 보낸다. 끄기 · Disconnect · Studio 닫기 때 mode 0 으로 푼다 (닫을 때는 연결 스레드가 풀 때까지 0.8 초까지 기다림). 확인 (V261219R7, tiltball): 넣는 동안 `m42 stat` `tilt OK -500 300 812 mg`, Studio 를 닫은 뒤 실제 IMU `-12 -13 -973`
- **플래시 설치 · RAM 실행 (펌웨어 64, V261219R27 · mono42 127c3c7, 정본 `firmware/docs/64-flash-ram-games.md`)**: 61 파일 명령을 그대로, 뿌리만 `/flash/games/<폴더>` · `/ram/games/<폴더>`. 보낸 파일은 PSRAM 에 모았다가 게임 뿌리 `cart.json` 의 PUT_END 가 **확정** (앞 판 + 모은 것 - RM 한 것 = 새 판, 플래시는 새 자리에 다 쓴 뒤 앞 판을 지움 — 리셋에도 앞 판이 남음). Studio 는 바뀐 파일만 보내고, 무엇이든 바뀌었으면 cart.json 을 (같아도) 마지막에 보내 확정 — 확정 PUT_END 는 180 초까지 기다림. PUT_BEGIN 이 NO_MEM 이면 1.5 초 뒤 3 번까지 다시. STORE_INFO 0x0213 (83 B: flash_total · free · max (가장 큰 이어진 빈 자리) · block · flash_games · stage_max 4 MB · ram_max 3 MB · ram_used · ram_loaded · ram_dir · last_ms) 를 목록과 같이 읽어 (`Shared.store`) TARGET 검사에 — 플래시 필요 자리 = align(align(96 + 68 × 파일 수, 4096) + 합 align(크기 + 1, 4), 65536) (`proto::flash_need`). GAME_LIST where 0 내장 · 1 SD · 2 FLASH (`GameEntry.place`, RAM 은 목록에 없음), RUN · GAME_RM 끝에 where 바이트 (3 = RAM, RAM 은 id 를 비워도 지금 묶음) — Studio 는 펌웨어 64 면 늘 자리를 밝힌다. SD 는 목록을 다시 읽은 뒤 RUN, 플래시 · RAM 은 기기가 확정 직후 RUN 을 5 초까지 기다려 줌. Device games 창에 「FLASH」, 지우기도 자리를 밝혀서 (같은 id 가 여러 자리에). 목록은 확정 1 ~ 2 초 뒤에 바뀐다. 명령줄 `device store` · `device install DIR --to flash|ram` · `device run [ID] --to …` · `device game-rm ID --to …`. 확인 (R27): jukebox (노래 .mid 포함) 플래시 설치 0.5 s · 실행 · 다시 설치 같음 7, molly RAM 설치 · 실행 · 다시 같음 3 (`ram 32 KB (molly)`), 3 MB 시험 게임 플래시 (보내기 약 16 s + 쓰기 약 10 s), baram (11 MB) FLASH → 알림 창
- **기기 실측 → STATS** (펌웨어 62 STAT): 연결하면 STAT_EVENT 500 ms 를 켜 두고 (끊기 · 닫기 때 0), DEV_EVENT 6 game_stat (68 B: state · fps_x10 · id · frames · run_ms · avg_us · max_us · late · heap_kb (Lua 할당자가 센 양) · sram_kb (풀의 SRAM 쓴 양, 블록 머리 포함) · psram_kb (SRAM 이 모자라 넘친 양) · log_drop · snd_under) 를 받는다. 기기에서 게임이 돌면 STATS 의 어림 (DEVICE · DEV MAX) 바로 아래에 초록 줄 셋 — **DEV REAL** (최근 0.5 초 평균 ms · fps: avg_us 가 시작부터라 앞 통계와 곱해 뺌), **REAL MAX** (가장 긴 프레임 · 40 ms 넘은 수), **DEV HEAP** (Lua 힙 · SRAM 쓴 양 / 한도 DEV_INFO lua_sram_kb · PSRAM 넘침 — 넘치면 노랑). avg · fps · max · late 는 게임 시작부터 누적 (일시정지 동안 run_ms 만 흐름), 프레임 시간은 update + draw 만 (LCD 보내기 빼고). 예산 (1000 / fps) 을 넘으면 노랑, 다른 게임이 돌면 그 id 를 붙임, 가리키면 시작부터 값 · 소리 모자람 · 로그 버림. 3 초 넘게 안 오면 감춤. 확인 (R29, molly): 어림 30.8 ms (max 31.5) · 실측 19.9 ms 26.0 fps (max 34.2 ms, late 2) · 힙 시뮬레이터 146 KB · 기기 121 KB (SRAM 129 / 144) — ![](images/device-stats.png)
- **진행 창 (Run · Push)**: 0.3 초 넘게 걸리면 작은 창 「Push to FLASH」 · 「Run to SD」 — 게임 id · 진행 막대 (%) · 지금 파일 · 걸린 초, 플래시 · RAM 확정 동안은 움직이는 막대와 「플래시에 쓰는 중 … n s」 (`theme::busy`). 끝나면 닫히고, 실패면 알림 창 「Device」 (NO_SPACE 는 「넣을 수 없다 — 기기 자리가 모자란다」). 시험 `MONO42_TARGET=sd|flash|ram` (저장 안 함) — ![](images/device-push-flash.png)
- 컨트롤러 모드 (도구 줄 🎮 Controller): 연결 스레드가 INPUT_EVENT [16 ms][GRAB · 바뀔 때만] 을 보내고 (버튼 지연 16 ms 안), INPUT 알림을 `Shared.input` 에 둔다 → 화면이 매 프레임 버튼 (KEY 비트 = `btn` 순서라 그대로) · 터치 (누를 때만 마우스 대신) · 기울기 (mg → g) 를 시뮬레이터에. 끄기 · Disconnect · Studio 닫기 때 INPUT_EVENT 0 으로 풂 (PING 3 초 끊김 · CDC 1 닫힘에도 기기가 풂). 다시 연결되면 다시 보냄. 확인 (V261219R12, tiltball): 켜면 STATS TILT = 기기 IMU (-0.01, -0.01), 기기 SHOT 런처 제목 「Studio 컨트롤러」, Studio 를 닫은 뒤 「MONO42」. 기기 버튼 · 터치는 손으로 눌러 확인할 것. 시험 `MONO42_CONTROLLER=1` (컨트롤러로 시작, `MONO42_DEVICE_DO` 는 첫 입력을 받은 뒤). 형식 (펌웨어 `firmware/docs/62-game-commands.md` 3-1, 참조 `tools/game.py input · input-watch`):
  - DEV_INFO flags b8 INPUT = 지원
  - INPUT 0x0308: 요청 없음 → `input_wire` 14 B
  - INPUT_EVENT 0x0309: [period_ms u16 (0 끔, 16 아래는 16)][flags u8: b0 GRAB · b1 바뀔 때만 (버튼 · 터치 · 기울기 30 mg 넘게, 그래도 1 초마다)]. 2 B 보다 짧으면 ERR 0x0068. 켜면 바로 한 번 보냄. 이벤트는 DEV_EVENT code 7 INPUT + `input_wire`
  - `input_wire` (LE, 뒤에 더하기만): seq u16 · buttons u8 (KEY 비트 up down left right a b start select) · flags u8 (b0 터치 누름 · b1 기울기 OK · b2 grab) · touch_x, touch_y i16 (뗐으면 마지막 자리) · tilt_x, y, z i16 mg (런타임 축, 실제 IMU — TILT 로 넣은 값 아님)
  - GRAB: 실제 버튼을 런처 · 게임에서 뺀다 (KEY 로 넣은 버튼은 들어감), 게임 터치는 뗌 · 기울기 0, 0, -1000, 런처 제목 「Studio 컨트롤러」. 풀림: period 0 · PING 3 초 끊김 · CDC 1 닫힘 (켠 뒤 3 초는 첫 PING 을 기다림 → PING 을 먼저)
  - 실측: 33 ms → 31 Hz, 16 ms → 63 Hz, 한 번 읽기 약 0.5 ms
- 화면 미러 (도구 줄 Mirror, 펌웨어 V261219R17 · mono42 63223c6, 정본 `firmware/docs/62-game-commands.md` 3-2): DEV_INFO b9 MIRROR. MIRROR 0x030A [mode u8][max_fps u8 (0 = 30)] — 켜면 지금 화면 전체 (FULL) 부터. MIRROR_STAT 0x030B (28 B, Studio 는 아직 안 씀). 알림 DEV_EVENT 8 = [frame u16][y u16][n u8][flags u8: b0 FULL · b1 END] + 줄 y 부터 n 줄을 PackBits 로 줄인 것 (c < 0x80 → 뒤 c + 1 B 그대로, c ≥ 0x80 → 뒤 1 B 를 c − 0x7E 번, 풀면 SHOT 형식). 연결 스레드가 15000 B 화면에 조각을 덮고 END 마다 `Shared.mirror_fb` 로 (END 없이 끊긴 프레임은 다음 프레임이 마저 채움 — 다시 달라고 하지 않음). 끄기 · Disconnect · Studio 닫기 때 mode 0 (PING 3 초 끊김 · CDC 1 닫힘에도 기기가 끔). 기기 쪽 비용: 켜 두면 게임 프레임 2.4 ~ 4 ms 느려짐 (fps 는 그대로) — 볼 때만. 확인 (V261219R17, molly): 「SIMULATOR — DEVICE 20 FPS」 — ![](images/device-mirror.png) (펌웨어 실측 21 fps · 107 KB/s). 시험 `MONO42_MIRROR=1`

실측 (V261219R5 · R6): Run (molly, 같음 3 → RUN) 0.1 s, Stop → 「멈춤」 뒤 목록에 도는 게임 없음, Shot ~0.1 s — 받은 화면:

![](images/device-shot-molly.png)

캡처 · 시험: `MONO42_DIALOG=devbar` (연결 켬), `MONO42_REMOTE_TILT=x,y` (원격 기울기 켜고 그 값), `MONO42_DEVICE_DO=run|push|shot|stop` (연결 · 목록 받은 뒤 한 번), `MONO42_SHOT_OUT=파일` (Shot 저장 창 없이).

### Device ▸ Device games… 창

![](images/device-games.png)

**펌웨어 60 (장치 프로토콜) 됨** — mono42 886dc49, V261219R49. 정본 mono42 `firmware/docs/60-device-protocol.md` 2 · 3절 (참조 구현 `tools/cmdproto.py` · `tools/dev.py`). Studio 가 붙일 때 알아 둘 것:
- 대역 0x00xx 부트 · 0x01xx 장치 · 0x02xx 파일 (61) · 0x03xx 게임 (62). 부트로더는 DEV_INFO 없음 (INFO.mode 로 구분)
- DEV_INFO 0x0100 → 172 B (뒤에 더하기만, 길면 앞부분만 읽기): 버전 · 플래그 · 화면 · fps · 배터리 · 게임 수 · SD / lfs 용량 · 도는 게임 · Lua 힙 한도 · SRAM 몫 · 자산 ver · crc
- **proto 2 (V261219R26 부터)**: flags u16 → u32 라 DEV_INFO 174 B (flags 뒤 칸이 모두 +2 B — uid 6 · model 14 · version 46 · … · asset_crc 170), PING 12 B (flags u32 · uptime · seq). Studio 는 proto 1 · 2 를 둘 다 읽고 (`DevInfo::parse` 가 proto 로, `Ping::parse` 가 길이로), 2 보다 크면 「Studio 를 업데이트」. flags 비트: 0 BOOTLOADER · 1 FW_UPDATE · 2 FILES · 3 GAME · 4 SD_READY · 5 GAME_RUNNING · 6 CHARGING · 7 HOST · 8 INPUT · 9 MIRROR · 10 FLASH_GAMES · 11 RAM_RUN (10 · 11 은 펌웨어 64 형식이 오면 TARGET 에 씀). 확인: R26 보드에서 `device games` · 도구 줄 Mirror / Controller 살아 있음
- **PING 0x0101 을 1 초마다** — 받은 뒤 3 초 동안 런처 상단 Studio 아이콘 (DTR 은 더 이상 보지 않는다). 응답의 event_seq 가 건너뛰면 DEV_INFO 다시
- DEV_EVENT 0x0130 (TYPE EVENT): GAME_START · GAME_END (이유 · 오류 글자) · SD_IN · SD_OUT · LIST_CHANGED · GAME_LOG (62)
- Studio 가 CDC 1 을 늘 열면 펌웨어 PC 도구는 포트를 못 연다 → Studio 에 Release port 를 둔다

**펌웨어 61 (파일 주고받기) 됨** — mono42 31ffacb, V261219R2 (버전은 날짜마다 R1 부터). 정본 mono42 `firmware/docs/61-file-transfer.md` 2절 표, 참조 구현 `tools/files.py` (install 흐름 3절). DEV_INFO flags b2 FILES = 1 이면 있음.

| 번호 | 명령 | 요점 |
|---|---|---|
| 0x0200 | LS | [start][path] → 항목 (dir · size · 날짜 · 이름), 이어 받기 |
| 0x0201 | CRC | [path] → size · crc32 — 바뀐 파일만 보내기 |
| 0x0202 ~ 0x0205 | PUT_BEGIN · DATA · END · ABORT | 한 파일 4 MB 까지. PSRAM 에 모았다가 END 에서 crc 맞으면 원자적 저장, 폴더 자동. 끊기면 버림 |
| 0x0206 · 0x0207 | GET_BEGIN · GET_DATA | |
| 0x0208 · 0x0209 | RM (폴더째 선택) · MKDIR | `/` · `/games` 는 막음 |
| 0x0210 | GAME_LIST | gen · 게임마다 내장 / SD · 저장 있음 · 도는 중 · 크기 · 저장 크기 · id · title · version · 폴더. gen 이 바뀌면 처음부터 |
| 0x0211 · 0x0212 | GAME_RM (저장 남김 선택) · GAME_SCAN | |
| 0x0218 ~ 0x021A | SAVE_GET · SAVE_PUT · SAVE_DEL | id 로 — 내장 (lfs) · SD 를 기기가 가린다 |
| 0x0102 | TIME_SET | epoch u32 UTC · 시간대 분 i16 (15 분 단위) |

오류 0x0060 ~ 0x006B: NO_SD · NOT_FOUND · EXISTS · NO_SPACE · BUILTIN · GAME_RUNNING · CRC · IO · BAD_ARG · NO_MEM · NOT_EMPTY · NO_SESSION. 실측: games/baram 105 파일 11.8 MB 설치 39 초 (약 300 KB/s), 다시 보내면 CRC 견주기만 3.9 초.

| 칸 | 내용 |
|---|---|
| DEVICE · STORAGE | 기기 · 버전 · 포트, Disconnect · Refresh. SD 빈 곳 · 저장 자리 (lfs) 빈 곳 · 배터리 |
| INSTALL | 지금 프로젝트: `id 버전 — device has 버전 / not on device / built in`, **Install / Update**. **Install example ▾** 로 예제 (기기에 있으면 그 버전) |
| 목록 | 내장 (built-in) / SD, ▶ 도는 게임, id · 제목 · 버전 (프로젝트와 다르면 노랑) · 크기 · 저장 크기 |
| Get save | 저장을 PC 파일로 (프로젝트 게임이면 그 폴더 · `save.m42` 를 먼저 보여 줌 — 거기 두면 시뮬레이터가 이어 한다) |
| Put save | PC 의 `save.m42` 를 기기 저장으로 (16 KB 까지) |
| Delete save | 저장만 지우기 (내장 게임도) |
| Delete | SD 게임 지우기 — 작은 확인 창 「Delete game」 (제목 · 경로, 저장이 있으면 「Keep save (크기)」). Delete (빨강) · Cancel (기본), Esc · 창 밖 누르기 = Cancel, Enter 는 묶지 않음 (`theme::confirm`). 내장 게임은 없음 |

- 내장 게임 저장은 기기가 플래시 lfs `save/<id>.m42` (머리 12 B "M4SV") 에 두고, SAVE_* 명령이 머리를 떼고 붙여 Studio 는 SD 게임과 같게 다룬다
- GB 롬 (펌웨어 56, V261219R7): 목록에 SD 게임 뒤로 `/roms` 의 .gb · .gbc 가 나온다 (version 「GB」 · 「GBC」, dir = 롬 경로, 크기 = 롬, 저장 = .sav). 창에서는 「GB ROM」 — Delete 는 롬과 .sav 를 지우고 (Keep save 면 .sav 남김), 저장 받기 · 넣기 · 지우기는 .sav (32 KB 까지 — SAVE_MAX 16 → 32 KB). Run · Stop · Shot 도 같다
- 기기에서 도는 게임은 넣기 · 지우기 · 저장 넣기를 막는다 (GAME_RUNNING — 런처로 나간 뒤 다시)

**Install / Update 흐름** (펌웨어 `files.py install` 과 같음, `devfiles::install`)
1. 보낼 파일: 점 파일 · `*.md` · `*.py` · CLAUDE.md · `.mcp.json` · `save.m42` · `__pycache__` 빼기 (`device_file`). 폴더는 `/games/<id>` (기기에 같은 id 가 다른 폴더로 있으면 그 폴더)
2. 기기 폴더 (LS 로 모두) 에만 있는 옛 파일은 지운다 — 점 파일 (기기가 찍은 `.cover.pbm`) · `save.m42` 는 그대로
3. 파일마다 CRC 로 견줘 같으면 건너뜀, 다르면 PUT (1000 B 조각, 실패면 PUT_ABORT)
4. **cart.json 은 맨 끝** — 기기는 cart.json 이 생길 때 게임으로 본다 (1 초 뒤 LIST_CHANGED)

실측 (V261219R5): molly 다시 설치 (같음 3) 0.0 s, 시험 게임 4 파일 31 KB 0.2 s, 한 파일 고치고 옛 파일 지운 다시 설치 0.1 s, 받은 파일 `cmp` 같음, GAME_RM 뒤 목록에서 빠짐.

### Device ▸ Device info… 창 — 모델 · 판 · 기능 · 부품 (펌웨어 66)

기기가 자기를 세 겹으로 알린다 (정본 `firmware/docs/66-device-identity.md`, 펌웨어 b7c890c · V261219R30). 부품이 바뀐 파생 모델 (예: 무선 모듈 nRF52840 → ESP32 로 BLE + WiFi) 에 Studio 가 맞추기 위한 것이다.

| 겹 | 어디서 | Studio |
|---|---|---|
| 모델 · 판 | DEV_INFO 뒤 4 B (174 → 178 B, proto 2 그대로): `model_id` u16 (MONO42 = 1) · `hw_rev` u8 (0 모름) · `hw_rev_src` u8 (0 기본값 — 공장 기록 없음 · 1 ID 핀 · 2 OTP · 3 factory). 174 B 옛 응답이면 0. 202 B 부터 + `serial` char[24] (펌웨어 69dd42e · V261219R31, 66 7절 공장 설정 — 플래시 맨 끝 4 KB 에 생산 · 처음 굽기 때 모델 · 판 · 일련번호, 없으면 보드 헤더 기본값) | 표시만 |
| 기능 | flags b12 `HW_INFO` · b13 `BLE` · b14 `WIFI` (자리) | **메뉴 · 단추를 켜고 끄는 판단은 flags 로만** — 모델 이름 · 번호로 나누지 않는다 |
| 부품 | `DEV_HW` 0x0103 (요청 DATA 없음, `HW_INFO` 일 때만): 머리 40 B + 항목 `[kind][len][chip u16 · state · rev · attr u32 · 이름 NUL]` | 표 — 모르는 kind 는 `kind N` 으로, 늘어난 본문 · 잘린 항목은 len 으로 건너뜀 (`proto::DevHw`) |

창: DEVICE · MODEL (id) · BOARD REV (어디서 읽었나) · SERIAL (공장 일련번호, 없으면 none) · CHIP UID · RUNTIME (rev · API · 화면 · fps · Lua 힙) · FEATURES (켜진 flags 이름, 마우스를 대면 값) · PARTS (부품 · 칩 이름 · 상태 ok 녹색 / fail 빨강 / unknown 노랑 / none 흐림 · attr — MHz, 폭 × 높이, 터치 점, Hz, PSRAM · 플래시 크기). 연결 · Refresh 때 DEV_INFO · 게임 목록 · STORE_INFO 와 같이 다시 읽는다 (`conn::Shared::hw`). 한 칩이 여러 기능이면 (ESP32 = ble · wifi) 같은 chip 이 두 줄로 온다.

실측 (V261219R30, 보드 4FA650B94175F3E0): model 1 · board rev 1 (기본값) · flags 0x00001F3E, 부품 12 — 11 ok, ble (nRF52840) unknown. V261219R31: 시험 공장 기록이 있어 board rev 1 (factory) · serial TEST-0001.

공장 설정 쓰기 `DEV_HW_SET` 0x0104 (36 B: magic "M42F" · model_id · hw_rev · rsv · serial 24 · epoch, model_id 0 = 지우기) 는 생산 도구용이라 **Studio 는 상수만 두고 쓰지 않는다** — 넣는다면 확인 단계를 두고 사용자와 정한다.

![](images/device-info.png)

### 명령줄

```sh
mono42-studio device hw                             # 모델 · 판 · flags 이름 · 부품 표 (펌웨어 66)
mono42-studio device games                          # 기기 게임 목록
mono42-studio device install PROJECT_DIR            # 바뀐 파일만, cart.json 맨 끝
mono42-studio device game-rm ID [--keep-save]
mono42-studio device save-get ID OUT · get PATH OUT
mono42-studio device shot OUT.png                   # 기기 화면
mono42-studio device ble                            # BLE 로 보이는 기기
mono42-studio device --ble games                    # 위의 것들을 BLE 로 (check · update 는 USB 만)
```

### 펌웨어에 부탁해 넣은 것 (기록)

- `rm` — 게임 폴더 지우기 (안의 파일까지), 저장을 남길지 선택
- 게임 목록 응답 — 폴더마다 cart.json 의 id · 제목 · 버전, 전체 크기, 저장 있음, 내장 여부
- 내장 게임 폴더 지우기는 막기 (저장만 지울 수 있음 — 플래시 lfs `save/<id>.m42`)
- 보내다 끊김 정리 · 설치 중 감추기 · 기기 시계 (2026-12-19 부탁, 펌웨어 61 에 넣기로 — 번호는 가안, 최종 형식은 61 끝에):
  - PUT 은 기기 PSRAM 에 모았다가 PUT_END 에서 crc 가 맞을 때만 원자적으로 씀 (`.tmp` → 이름 바꾸기) — SD 에 반쪽 파일이 남지 않음. PUT_ABORT (가안 0x0205), 10 초 조용하거나 CDC 1 이 닫히면 기기가 버림
  - `cart.json` 이 없는 폴더는 게임이 아님 → **Studio 는 `cart.json` 을 맨 마지막에 보낸다**. `/games` 가 바뀌면 1 초 뒤 기기가 다시 읽고 LIST_CHANGED. 도는 게임 폴더 쓰기 · 지우기는 GAME_RUNNING 오류
  - TIME_SET 0x0102: epoch 초 u32 (UTC) + 시간대 분 i16 — Studio 가 연결할 때 PC 시각으로

펌웨어 세션이 61 로드맵에 rm · 게임 목록 응답 · 내장 보호 · 저장 받기를 적었다 (5e1df64, 형식은 61 때 같이). 플래시 배치 (5e1df64): 자산 0x620000 2 MB · 게임 영역 0x820000 ~ 0xF80000 (7.3 MB) · lfs 0xF80000 ~ 512 KB. Studio 는 배치를 박아 두지 않고 INFO 에서 받는다

## DEVICE CLI 탭

아래 패널 탭 CONSOLE | TERMINAL | DEVICE CLI (터미널이 오른쪽이면 CONSOLE | DEVICE CLI). Connect 를 누르면 CLI 포트 (CDC 0) 를 115200 으로 열어 Studio 터미널 화면 (`term.rs` `Term::open_serial`, 08 문서) 에 붙인다.

- 기기 CLI 는 줄바꿈을 LF 로만 보내서 터미널이 CR 을 붙인다 (터미널 앱의 「LF 에 CR 붙이기」)
- 업데이트 (CDC 1) 와 다른 포트라 같이 써도 된다. 업데이트로 기기가 리셋되면 「끊김 — 기다리는 중」 으로 바뀌고 포트가 다시 나오면 1 초 안에 스스로 붙는다
- baram-term 등이 CLI 포트를 쥐고 있으면 열리지 않는다 (오류 줄에 안내) — 먼저 놓는다

![](images/device-cli.png)

캡처: `MONO42_DIALOG=update` (창 열기) · `MONO42_DIALOG=cli` (탭 열고 붙기, `MONO42_CLI_SEND=info` 로 명령 보내기).
