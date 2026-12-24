//! MONO42 USB cmd 패킷 프로토콜 (CDC 1 = DATA 채널). 부트로더 · 앱이 같은 패킷을 쓴다.
//!
//! 정본은 펌웨어 쪽: mono42 저장소 `firmware/docs/43-usb-download.md` 3절,
//! `firmware/mono42-fw/src/common/hw/include/boot_cmd.h`, 참조 구현 `firmware/mono42-fw/tools/cmdproto.py` · `download.py`.
//! 여기는 패킷 만들기 · 풀기 · 응답 해석만 둔다. 시리얼 입출력과 업데이트 흐름은 app (`device.rs`) 이 맡는다.
//!
//! 패킷 (little endian): `02 FD type cmd(u16) err(u16) len(u16) data checksum`, checksum = (~sum(앞 전부)) + 1.
//! 같은 채널에 LOG 패킷 (type 3) 이 섞여 온다.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

/// 화면 크기 (MONO42 RLCD, 1비트).
pub const SCREEN_W: usize = 400;
pub const SCREEN_H: usize = 300;
/// 화면 한 장: 400×300 / 8 = 15 000 바이트.
pub const SHOT_BYTES: usize = SCREEN_W * SCREEN_H / 8;

pub const STX0: u8 = 0x02;
pub const STX1: u8 = 0xFD;
/// 머리 (STX 둘 · type · cmd · err · len) 길이.
pub const HEAD: usize = 9;
/// 받는 쪽이 받아들이는 데이터 최대 (부트로더 4100 B, 앱 1024 B). 풀 때 이보다 크면 틀린 패킷으로 본다.
pub const MAX_DATA: usize = 4200;

pub const TYPE_CMD: u8 = 0x00;
pub const TYPE_RESP: u8 = 0x01;
pub const TYPE_EVENT: u8 = 0x02;
pub const TYPE_LOG: u8 = 0x03;

pub const CMD_INFO: u16 = 0x0000;
pub const CMD_VERSION: u16 = 0x0001;
pub const CMD_FW_BEGIN: u16 = 0x0002; // [size:4][target:1]
pub const CMD_FW_ERASE: u16 = 0x0003; // [offset:4][len:4]
pub const CMD_FW_WRITE: u16 = 0x0004; // [offset:4][data]
pub const CMD_FW_READ: u16 = 0x0005; // [offset:4][len:4][target:1]
pub const CMD_FW_END: u16 = 0x0006; // -> [size:4][crc:4]
pub const CMD_FW_VERIFY: u16 = 0x0007;
pub const CMD_FW_UPDATE: u16 = 0x0008; // 앱: 부트로더로 리셋
pub const CMD_FW_JUMP: u16 = 0x0009; // 부트로더: 앱으로 리셋
pub const CMD_FW_CRC: u16 = 0x000A; // [offset:4][len:4][target:1] -> [crc:4]
pub const CMD_RESET: u16 = 0x0021;

// 장치 공통 0x01xx (펌웨어 60, firmware/docs/60-device-protocol.md)
pub const CMD_DEV_INFO: u16 = 0x0100; // -> DevInfo (172 B 이상)
pub const CMD_PING: u16 = 0x0101; // -> [flags:2][uptime:4][event_seq:4] — 1 초마다 (3 초 안이면 런처 Studio 아이콘)
pub const CMD_TIME_SET: u16 = 0x0102; // [epoch:4 UTC][tz_min:i16, 15 분 단위]
pub const CMD_DEV_HW_SET: u16 = 0x0104; // [magic "M42F" u32][model_id u16][hw_rev u8][rsv][serial 24][epoch u32] 36 B — 공장 설정 쓰기 (`factory_record`, 새 보드 세팅)
pub const CMD_DEV_HW: u16 = 0x0103; // -> DevHw (머리 40 B + 부품 항목, 펌웨어 66)
pub const CMD_DEV_EVENT: u16 = 0x0130; // TYPE_EVENT, [code:1] + 내용

// 파일 · 게임 관리 0x02xx (펌웨어 61, firmware/docs/61-file-transfer.md). 글자는 0 으로 끝나는 UTF-8
pub const CMD_LS: u16 = 0x0200; // [start:2][path] -> [start:2][count:2][more:1] + 칸
pub const CMD_CRC: u16 = 0x0201; // [path] -> [size:4][crc:4]
pub const CMD_PUT_BEGIN: u16 = 0x0202; // [size:4][crc:4][path] (4 MB 까지)
pub const CMD_PUT_DATA: u16 = 0x0203; // [offset:4][data] -> [got:4]
pub const CMD_PUT_END: u16 = 0x0204; // -> [size:4][crc:4][ms:4]
pub const CMD_PUT_ABORT: u16 = 0x0205;
pub const CMD_GET_BEGIN: u16 = 0x0206; // [path] -> [size:4][crc:4]
pub const CMD_GET_DATA: u16 = 0x0207; // [offset:4][len:2] -> data
pub const CMD_RM: u16 = 0x0208; // [flags:1 b0 폴더째][path]
pub const CMD_MKDIR: u16 = 0x0209; // [path]
pub const CMD_GAME_LIST: u16 = 0x0210; // [start:2] -> GameList
pub const CMD_GAME_RM: u16 = 0x0211; // [flags:1 b0 저장 남김][id]
pub const CMD_GAME_SCAN: u16 = 0x0212;
pub const CMD_STORE_INFO: u16 = 0x0213; // → StoreInfo 83 B (플래시 · RAM 자리, 펌웨어 64)
/// 게임 자리 (GAME_LIST where · RUN / GAME_RM 의 where 바이트, 펌웨어 64)
pub const WHERE_BUILTIN: u8 = 0;
pub const WHERE_SD: u8 = 1;
pub const WHERE_FLASH: u8 = 2;
pub const WHERE_RAM: u8 = 3;
pub const CMD_SAVE_GET: u16 = 0x0218; // [offset:4][id] -> [total:4] + 조각
pub const CMD_SAVE_PUT: u16 = 0x0219; // [total:4][offset:4][id_len:1][id][data] -> [got:4] (16 KB 까지)
pub const CMD_SAVE_DEL: u16 = 0x021A; // [id]

// 게임 0x03xx (펌웨어 62, firmware/docs/62-game-commands.md)
pub const CMD_RUN: u16 = 0x0300; // [id] — 다른 게임이 돌면 GAME_RUNNING (먼저 STOP)
pub const CMD_STOP: u16 = 0x0301; // 끝날 때까지 (최대 3 초)
pub const CMD_SHOT: u16 = 0x0302; // [offset:2][len:2] -> [total:2][offset:2] + data (offset 0 이면 새로 찍음)
pub const CMD_KEY: u16 = 0x0303; // [mask:1][ms:2]
pub const CMD_STAT: u16 = 0x0304; // -> 68 B
pub const CMD_STAT_EVENT: u16 = 0x0305; // [period_ms:2]
pub const CMD_GAME_TOUCH: u16 = 0x0306; // [mode:1 0 풀기 · 1 누름][x:i16][y:i16][ms:2 (0 = 풀 때까지)]
pub const CMD_GAME_TILT: u16 = 0x0307; // [mode:1][x:i16][y:i16][z:i16 mg][ms:2]
pub const CMD_INPUT: u16 = 0x0308; // → Input 14 B (기기 버튼 · 터치 · 기울기, 펌웨어 V261219R12)
pub const CMD_INPUT_EVENT: u16 = 0x0309; // [period_ms:2 (0 끔, 16 아래는 16)][flags:1 INPUT_GRAB · INPUT_CHANGES] → DEV_EVENT 7
pub const CMD_MIRROR: u16 = 0x030A; // [mode:1 0 끔 · 1 켬][max_fps:1 (0 = 30)] → DEV_EVENT 8 (펌웨어 V261219R17)
pub const CMD_MIRROR_STAT: u16 = 0x030B; // → 28 B (fps · frames · bytes · drops …)
pub const MIRROR_FULL: u8 = 1 << 0; // 이 프레임은 화면 전체
pub const MIRROR_END: u8 = 1 << 1; // 이 프레임의 마지막 조각
pub const INPUT_GRAB: u8 = 1 << 0; // 실제 버튼을 기기 런처 · 게임에서 뺀다
pub const INPUT_CHANGES: u8 = 1 << 1; // 바뀔 때만 (그래도 1 초마다)

// 무선 모듈 0x04xx (펌웨어 35-5, firmware/docs/35-ble.md 8절) — USB 로만
pub const CMD_RF_INFO: u16 = 0x0400; // -> RfInfo 32 B
pub const CMD_RF_BEGIN: u16 = 0x0401; // [size:4][crc:4][chip:2][flags:2 RF_UNLOCK]
pub const CMD_RF_DATA: u16 = 0x0402; // [offset:4][data] 차례대로
pub const CMD_RF_END: u16 = 0x0403; // crc 를 보고 굽기 시작 (응답은 바로)
pub const CMD_RF_ABORT: u16 = 0x0404; // 받던 것을 버림 (굽는 중이면 RF_BUSY)
pub const CMD_RF_STAT: u16 = 0x0405; // -> RfStat 12 B
pub const RF_CHIP_NRF52840: u16 = 12;
/// 보호가 걸렸으면 모듈 전체를 지워 풀고 굽는다.
pub const RF_UNLOCK: u16 = 1 << 0;

/// PUT 한 파일 최대 (기기 PSRAM 에 모은다).
pub const PUT_MAX: usize = 4 * 1024 * 1024;
/// SAVE_PUT 최대 (펌웨어 56 에서 GB .sav 때문에 16 → 32 KB).
pub const SAVE_MAX: usize = 32 * 1024;

pub const DEV_FLAG_BOOTLOADER: u32 = 1 << 0;
pub const DEV_FLAG_FW_UPDATE: u32 = 1 << 1;
pub const DEV_FLAG_FILES: u32 = 1 << 2;
pub const DEV_FLAG_GAME: u32 = 1 << 3;
pub const DEV_FLAG_SD_READY: u32 = 1 << 4;
pub const DEV_FLAG_GAME_RUNNING: u32 = 1 << 5;
pub const DEV_FLAG_CHARGING: u32 = 1 << 6;
pub const DEV_FLAG_HOST: u32 = 1 << 7;
pub const DEV_FLAG_INPUT: u32 = 1 << 8;
pub const DEV_FLAG_MIRROR: u32 = 1 << 9;
pub const DEV_FLAG_FLASH_GAMES: u32 = 1 << 10; // 플래시 게임 설치 (/flash/games, 펌웨어 64)
pub const DEV_FLAG_RAM_RUN: u32 = 1 << 11; // RAM 실행 (/ram/games, 펌웨어 64)
pub const DEV_FLAG_HW_INFO: u32 = 1 << 12; // DEV_HW · DEV_INFO model_id · hw_rev (펌웨어 66)
pub const DEV_FLAG_BLE: u32 = 1 << 13; // BLE 모듈이 있다 — 무선으로 붙을 수 있는 기기 (켜졌는지는 아님, 펌웨어 35)
pub const DEV_FLAG_WIFI: u32 = 1 << 14; // WiFi (자리, 펌웨어 66)
pub const DEV_FLAG_RF_UPDATE: u32 = 1 << 15; // 무선 모듈을 구울 수 있다 (0x04xx, 펌웨어 35-5)
/// Studio 가 아는 장치 프로토콜 판. 1 = flags u16 (V261219R25 까지), 2 = flags u32 (R26 부터, 뒤 칸 +2 B).
pub const DEV_PROTO_MAX: u16 = 2;

pub const ERR_PARAM_RANGE: u16 = 0x0052;
pub const ERR_NO_SD: u16 = 0x0060;
pub const ERR_NOT_FOUND: u16 = 0x0061;
pub const ERR_BUILTIN: u16 = 0x0064;
pub const ERR_GAME_RUNNING: u16 = 0x0065;
pub const ERR_NO_SPACE: u16 = 0x0063;
pub const ERR_NO_MEM: u16 = 0x0069;
pub const ERR_RF_LOCKED: u16 = 0x0071; // 무선 모듈에 보호가 걸려 있다
pub const ERR_CH_BUSY: u16 = 0x0078; // 다른 길 (USB · BLE) 로 붙은 PC 가 쓰는 중 (펌웨어 67)
pub const ERR_USB_ONLY: u16 = 0x0079; // BLE 로는 안 되는 명령 (펌웨어 굽기 등)

pub const TARGET_FW: u8 = 0; // 앱 (TAG 4 KB + 이미지)
pub const TARGET_BOOT: u8 = 1; // 읽기만
pub const TARGET_ASSET: u8 = 3; // 자산 (글꼴, M42A)

pub const MODE_BOOT: u32 = 0;
pub const MODE_APP: u32 = 1;

pub const ERR_CMD_NO_CMD: u16 = 0x0023;

/// USB 장치 번호.
pub const VID: u16 = 0xCAFE;
pub const PID_APP: u16 = 0x4D42;
pub const PID_BOOT: u16 = 0x4D43;

/// 펌웨어 묶음 (mkapp.py 의 `mono42-fw-app.bin`) 앞 TAG 섹터.
pub const TAG_SIZE: usize = 0x1000;
pub const TAG_MAGIC: &[u8; 4] = b"M42P";
/// 자산 (mkasset.py) 머리.
pub const ASSET_MAGIC: &[u8; 4] = b"M42A";
/// 견주기 · 지우기 단위 (64 KB 블록 지우기).
pub const BLOCK: usize = 0x10000;
/// FW_WRITE 한 번의 데이터 (부트로더 최대 4100 B − offset 4 B, 페이지 256 B 단위).
pub const CHUNK: usize = 4096;

/// 오류 번호 → 이름 (cmdproto.py 의 ERR_STR).
pub fn err_name(err: u16) -> &'static str {
    match err {
        0x000A => "WRONG_CMD",
        0x000C => "FLASH_ERASE",
        0x000D => "WRONG_RANGE",
        0x000E => "FLASH_WRITE",
        0x0010 => "INVALID_FW",
        0x0011 => "FW_CRC",
        0x0012 => "JUMP_TO_FW",
        0x0014 => "TAG_SIZE",
        0x0015 => "FLASH_READ",
        0x0016 => "NO_PENDING",
        0x0017 => "NO_SLOT",
        0x0020 => "CMD_MAX_LENGTH",
        0x0021 => "CMD_CHECKSUM",
        0x0023 => "CMD_NO_CMD",
        0x0052 => "PARAM_RANGE",
        0x0060 => "NO_SD",
        0x0061 => "NOT_FOUND",
        0x0062 => "EXISTS",
        0x0063 => "NO_SPACE",
        0x0064 => "BUILTIN",
        0x0065 => "GAME_RUNNING",
        0x0066 => "CRC",
        0x0067 => "IO",
        0x0068 => "BAD_ARG",
        0x0069 => "NO_MEM",
        0x006A => "NOT_EMPTY",
        0x006B => "NO_SESSION",
        0x0070 => "RF_NO_MODULE",
        0x0071 => "RF_LOCKED",
        0x0072 => "RF_BAD_IMAGE",
        0x0073 => "RF_BUSY",
        0x0074 => "RF_WRITE",
        0x0075 => "RF_BOOT",
        0x0078 => "CH_BUSY",
        0x0079 => "USB_ONLY",
        _ => "?",
    }
}

fn checksum(bytes: &[u8]) -> u8 {
    let sum = bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    (!sum).wrapping_add(1)
}

/// 명령 패킷 하나.
pub fn build(cmd: u16, data: &[u8]) -> Vec<u8> {
    build_typed(TYPE_CMD, cmd, 0, data)
}

pub fn build_typed(typ: u8, cmd: u16, err: u16, data: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(HEAD + data.len() + 1);
    v.extend_from_slice(&[STX0, STX1, typ]);
    v.extend_from_slice(&cmd.to_le_bytes());
    v.extend_from_slice(&err.to_le_bytes());
    v.extend_from_slice(&(data.len() as u16).to_le_bytes());
    v.extend_from_slice(data);
    v.push(checksum(&v));
    v
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    pub typ: u8,
    pub cmd: u16,
    pub err: u16,
    pub data: Vec<u8>,
}

/// 받은 바이트를 모아 패킷으로 푼다. 체크섬이 틀린 것 · 길이가 터무니없는 것은 버리고 다음 STX 를 찾는다.
#[derive(Default)]
pub struct Parser {
    buf: Vec<u8>,
}

impl Parser {
    pub fn push(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    /// 완전한 패킷 하나 (없으면 None).
    pub fn next_packet(&mut self) -> Option<Packet> {
        loop {
            let i = match self.buf.windows(2).position(|w| w == [STX0, STX1]) {
                Some(i) => i,
                None => {
                    let keep = self.buf.last() == Some(&STX0);
                    self.buf.clear();
                    if keep {
                        self.buf.push(STX0);
                    }
                    return None;
                }
            };
            self.buf.drain(..i);
            if self.buf.len() < HEAD {
                return None;
            }
            let b = &self.buf;
            let typ = b[2];
            let cmd = u16::from_le_bytes([b[3], b[4]]);
            let err = u16::from_le_bytes([b[5], b[6]]);
            let len = u16::from_le_bytes([b[7], b[8]]) as usize;
            if len > MAX_DATA {
                self.buf.drain(..2);
                continue;
            }
            if self.buf.len() < HEAD + len + 1 {
                return None;
            }
            let pkt: Vec<u8> = self.buf.drain(..HEAD + len + 1).collect();
            if checksum(&pkt[..HEAD + len]) != pkt[HEAD + len] {
                continue;
            }
            return Some(Packet { typ, cmd, err, data: pkt[HEAD..HEAD + len].to_vec() });
        }
    }
}

fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

fn u16_at(d: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([d[i], d[i + 1]])
}

/// 0 으로 끝나는 글자 (경로 · id 요청용).
pub fn zstr(s: &str) -> Vec<u8> {
    let mut v = s.as_bytes().to_vec();
    v.push(0);
    v
}

/// DEV_INFO 응답 (펌웨어 60 — proto 1 은 172 B · flags u16, proto 2 는 174 B · flags u32 · 뒤 칸 +2 B. 더 길면 앞부분만).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DevInfo {
    pub proto: u16,
    pub flags: u32,
    pub uid: [u8; 8],
    pub model: String,
    pub version: String,
    pub runtime_rev: String,
    pub api: u16,
    pub screen_w: u16,
    pub screen_h: u16,
    pub fps: u8,
    /// % , 0xFF = 모름
    pub battery: u8,
    pub game_count: u16,
    pub game_builtin: u16,
    pub sd_total_kb: u32,
    pub sd_free_kb: u32,
    pub cur_game: String,
    pub uptime_ms: u32,
    pub max_data: u16,
    pub lua_heap_kb: u16,
    pub lua_sram_kb: u16,
    pub lfs_total_kb: u32,
    pub lfs_free_kb: u32,
    pub asset_ver: u32,
    pub asset_crc: u32,
    /// 모델 번호 (MONO42 = 1, 옛 174 B 응답이면 0) · 기판 판 (0 모름) · 판을 어디서 읽었나 (0 빌드 · 1 ID 핀 · 2 OTP) — 펌웨어 66.
    /// UI 를 켜고 끄는 판단은 flags 로만 (모델로 나누지 않음).
    pub model_id: u16,
    pub hw_rev: u8,
    pub hw_rev_src: u8,
    /// 공장 설정의 일련번호 (펌웨어 66 7절, 202 B 응답) — 없으면 빈 글
    pub serial: String,
}

impl DevInfo {
    pub const SIZE: usize = 172;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < 2 {
            return Err(alloc::format!("DEV_INFO 가 짧다 ({} B)", d.len()));
        }
        let proto = u16_at(d, 0);
        if proto > DEV_PROTO_MAX {
            return Err(alloc::format!("기기 장치 프로토콜 {proto} — 이 Studio 는 {DEV_PROTO_MAX} 까지 안다 (Studio 를 업데이트)"));
        }
        // proto 2 부터 flags 가 u32 라 그 뒤 칸이 모두 2 B 밀린다
        let (flags, o) = if proto >= 2 { (1, 2) } else { (0, 0) };
        if d.len() < Self::SIZE + o {
            return Err(alloc::format!("DEV_INFO 가 짧다 ({} B)", d.len()));
        }
        let mut uid = [0u8; 8];
        uid.copy_from_slice(&d[4 + o..12 + o]);
        Ok(DevInfo {
            proto,
            flags: if flags == 1 { u32_at(d, 2) } else { u16_at(d, 2) as u32 },
            uid,
            model: cstr(&d[12 + o..44 + o]),
            version: cstr(&d[44 + o..76 + o]),
            runtime_rev: cstr(&d[76 + o..92 + o]),
            api: u16_at(d, 92 + o),
            screen_w: u16_at(d, 94 + o),
            screen_h: u16_at(d, 96 + o),
            fps: d[98 + o],
            battery: d[99 + o],
            game_count: u16_at(d, 100 + o),
            game_builtin: u16_at(d, 102 + o),
            sd_total_kb: u32_at(d, 104 + o),
            sd_free_kb: u32_at(d, 108 + o),
            cur_game: cstr(&d[112 + o..144 + o]),
            uptime_ms: u32_at(d, 144 + o),
            max_data: u16_at(d, 148 + o),
            lua_heap_kb: u16_at(d, 150 + o),
            lua_sram_kb: u16_at(d, 152 + o),
            lfs_total_kb: u32_at(d, 156 + o),
            lfs_free_kb: u32_at(d, 160 + o),
            asset_ver: u32_at(d, 164 + o),
            asset_crc: u32_at(d, 168 + o),
            model_id: if d.len() >= 174 + o { u16_at(d, 172 + o) } else { 0 },
            hw_rev: d.get(174 + o).copied().unwrap_or(0),
            hw_rev_src: d.get(175 + o).copied().unwrap_or(0),
            serial: d.get(176 + o..200 + o).map(cstr).unwrap_or_default(),
        })
    }

    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub fn uid_hex(&self) -> String {
        self.uid.iter().map(|b| alloc::format!("{b:02X}")).collect()
    }
}

/// PING 응답.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ping {
    pub flags: u32,
    pub uptime_ms: u32,
    pub event_seq: u32,
}

impl Ping {
    pub fn parse(d: &[u8]) -> Result<Self, String> {
        // proto 2 (12 B): flags u32 · uptime · seq, proto 1 (10 B): flags u16 · uptime · seq
        if d.len() >= 12 {
            return Ok(Ping { flags: u32_at(d, 0), uptime_ms: u32_at(d, 4), event_seq: u32_at(d, 8) });
        }
        if d.len() < 10 {
            return Err("PING 응답이 짧다".into());
        }
        Ok(Ping { flags: u16_at(d, 0) as u32, uptime_ms: u32_at(d, 2), event_seq: u32_at(d, 6) })
    }
}

/// DEV_EVENT (TYPE_EVENT, cmd 0x0130).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    GameStart { id: String },
    /// reason 0 나가기 · 1 Lua 오류 · 2 멈춤
    GameEnd { id: String, reason: u8, error: String },
    SdIn,
    SdOut,
    ListChanged { gen: u32, count: u16 },
    GameLog(String),
    /// 6 GAME_STAT (STAT 응답과 같은 68 B)
    GameStat(Vec<u8>),
    /// 7 INPUT (INPUT_EVENT 를 켰을 때)
    Input(Input),
    /// 8 MIRROR: 줄 y 부터 n 줄 (PackBits 로 줄인 채 — [`unpack_bits`] 로 n × 50 B)
    Mirror { frame: u16, y: u16, n: u8, flags: u8, packed: Vec<u8> },
    Unknown(u8),
}

/// PackBits 풀기 (MIRROR 줄 자료): c < 0x80 → 뒤 c + 1 B 그대로, c ≥ 0x80 → 뒤 1 B 를 c − 0x7E 번. 정확히 `len` B 가 안 나오면 None.
pub fn unpack_bits(src: &[u8], len: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(len);
    let mut i = 0;
    while i < src.len() {
        let c = src[i] as usize;
        i += 1;
        if c < 0x80 {
            out.extend_from_slice(src.get(i..i + c + 1)?);
            i += c + 1;
        } else {
            let b = *src.get(i)?;
            i += 1;
            out.extend(core::iter::repeat_n(b, c - 0x7E));
        }
        if out.len() > len {
            return None;
        }
    }
    (out.len() == len).then_some(out)
}

/// 기기 입력 (INPUT 응답 · INPUT 알림, 14 B, 뒤에 더하기만).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Input {
    pub seq: u16,
    /// KEY 비트: up down left right a b start select (런타임 `btn(k)` 순서)
    pub buttons: u8,
    /// b0 터치 누름 · b1 기울기 OK · b2 grab
    pub flags: u8,
    /// 뗐으면 마지막 자리
    pub touch: (i16, i16),
    /// mg, 런타임 축 (실제 IMU)
    pub tilt: (i16, i16, i16),
}

impl Input {
    pub fn parse(d: &[u8]) -> Option<Self> {
        if d.len() < 14 {
            return None;
        }
        let i = |k: usize| i16::from_le_bytes([d[k], d[k + 1]]);
        Some(Input { seq: u16_at(d, 0), buttons: d[2], flags: d[3], touch: (i(4), i(6)), tilt: (i(8), i(10), i(12)) })
    }
    pub fn touching(&self) -> bool {
        self.flags & 1 != 0
    }
    pub fn tilt_ok(&self) -> bool {
        self.flags & 2 != 0
    }
    pub fn grabbed(&self) -> bool {
        self.flags & 4 != 0
    }
}

impl Event {
    pub fn parse(d: &[u8]) -> Option<Self> {
        let (&code, rest) = d.split_first()?;
        let id = |r: &[u8]| cstr(&r[..r.len().min(32)]);
        Some(match code {
            0 => Event::GameStart { id: id(rest) },
            1 => Event::GameEnd {
                id: id(rest),
                reason: rest.get(32).copied().unwrap_or(0),
                error: rest.get(33..).map(|e| String::from_utf8_lossy(e).trim_end_matches('\0').into()).unwrap_or_default(),
            },
            2 => Event::SdIn,
            3 => Event::SdOut,
            4 if rest.len() >= 6 => Event::ListChanged { gen: u32_at(rest, 0), count: u16_at(rest, 4) },
            5 => Event::GameLog(String::from_utf8_lossy(rest).trim_end_matches('\0').into()),
            6 => Event::GameStat(rest.to_vec()),
            8 if rest.len() >= 6 => Event::Mirror { frame: u16_at(rest, 0), y: u16_at(rest, 2), n: rest[4], flags: rest[5], packed: rest[6..].to_vec() },
            7 => match Input::parse(rest) {
                Some(i) => Event::Input(i),
                None => Event::Unknown(7),
            },
            c => Event::Unknown(c),
        })
    }
}

/// LS 칸.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LsEntry {
    pub dir: bool,
    pub size: u32,
    pub name: String,
}

/// LS 응답 → (start, 칸들, 더 있음).
pub fn parse_ls(d: &[u8]) -> Result<(u16, Vec<LsEntry>, bool), String> {
    if d.len() < 5 {
        return Err("LS 응답이 짧다".into());
    }
    let (start, count, more) = (u16_at(d, 0), u16_at(d, 2), d[4] != 0);
    let mut i = 5;
    let mut out = Vec::new();
    for _ in 0..count {
        if i + 10 > d.len() {
            return Err("LS 칸이 잘렸다".into());
        }
        let (attr, size, nlen) = (d[i], u32_at(d, i + 1), d[i + 9] as usize);
        i += 10;
        let name = d.get(i..i + nlen).ok_or("LS 이름이 잘렸다")?;
        out.push(LsEntry { dir: attr & 1 != 0, size, name: String::from_utf8_lossy(name).trim_end_matches('\0').into() });
        i += nlen;
    }
    Ok((start, out, more))
}

/// 기기에서 도는 게임 통계 (STAT 응답 · DEV_EVENT 6, 68 B, 뒤에 더하기만 — 펌웨어 62).
/// 프레임 시간 = `m42_vm_frame` (update + draw). 평균 · fps 는 게임 시작부터.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameStat {
    /// 0 없음 · 1 도는 중 · 2 일시정지 · 3 오류 화면
    pub state: u8,
    pub hold: u8,
    pub fps_x10: u16,
    pub id: String,
    pub frames: u32,
    pub run_ms: u32,
    pub avg_us: u32,
    pub max_us: u32,
    /// 40 ms 넘은 프레임 수
    pub late: u32,
    pub heap_kb: u16,
    pub sram_kb: u16,
    pub psram_kb: u16,
    pub log_drop: u16,
    pub snd_under: u32,
}

impl GameStat {
    pub const SIZE: usize = 68;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < Self::SIZE {
            return Err(alloc::format!("game_stat 가 짧다 ({} B)", d.len()));
        }
        Ok(GameStat {
            state: d[0],
            hold: d[1],
            fps_x10: u16_at(d, 2),
            id: cstr(&d[4..36]),
            frames: u32_at(d, 36),
            run_ms: u32_at(d, 40),
            avg_us: u32_at(d, 44),
            max_us: u32_at(d, 48),
            late: u32_at(d, 52),
            heap_kb: u16_at(d, 56),
            sram_kb: u16_at(d, 58),
            psram_kb: u16_at(d, 60),
            log_drop: u16_at(d, 62),
            snd_under: u32_at(d, 64),
        })
    }
}

/// DEV_HW 응답 (펌웨어 66): 모델 · 판 + 부품 항목 (기능마다 하나 — 한 칩이 여러 기능이면 같은 chip 이 여러 번).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DevHw {
    pub ver: u8,
    pub model_id: u16,
    pub hw_rev: u8,
    pub hw_rev_src: u8,
    pub model: String,
    pub parts: Vec<DevPart>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DevPart {
    /// 1 mcu · 2 display · 3 touch · 4 imu · 5 rtc · 6 fuel · 7 audio · 8 vibrator · 9 sd · 10 psram · 11 flash · 12 ble · 13 wifi
    pub kind: u8,
    pub chip: u16,
    /// 0 none · 1 ok · 2 fail · 3 unknown
    pub state: u8,
    pub rev: u8,
    pub attr: u32,
    pub name: String,
}

pub const HW_STATE_NONE: u8 = 0;
pub const HW_STATE_OK: u8 = 1;
pub const HW_STATE_FAIL: u8 = 2;
pub const HW_STATE_UNKNOWN: u8 = 3;

impl DevHw {
    pub const HEAD: usize = 40;
    const BODY: usize = 8;

    /// 모르는 kind 도 두고, 본문이 늘어나도 len 으로 건너뛴다. 모자란 항목은 버린다.
    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < Self::HEAD {
            return Err(alloc::format!("DEV_HW 가 짧다 ({} B)", d.len()));
        }
        let count = d[1] as usize;
        let mut parts = Vec::with_capacity(count);
        let mut o = Self::HEAD;
        for _ in 0..count {
            if o + 2 > d.len() {
                break;
            }
            let (kind, len) = (d[o], d[o + 1] as usize);
            let body = &d[(o + 2).min(d.len())..(o + 2 + len).min(d.len())];
            o += 2 + len;
            if body.len() < Self::BODY {
                continue;
            }
            parts.push(DevPart { kind, chip: u16_at(body, 0), state: body[2], rev: body[3], attr: u32_at(body, 4), name: cstr(&body[Self::BODY..]) });
        }
        Ok(DevHw { ver: d[0], model_id: u16_at(d, 2), hw_rev: d[4], hw_rev_src: d[5], model: cstr(&d[6..38]), parts })
    }
}

/// 무선 모듈 상태 (RF_INFO). 판 · 주소는 `state` 가 준비됨일 때만.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RfInfo {
    /// 0 찾는 중 · 1 준비됨 · 2 답 없음 · 3 굽는 중
    pub state: u8,
    pub chip: u16,
    pub mac: [u8; 6],
    pub version: String,
}

impl RfInfo {
    pub const READY: u8 = 1;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < 32 {
            return Err(alloc::format!("RF_INFO 가 짧다 ({} B)", d.len()));
        }
        Ok(RfInfo { state: d[0], chip: u16_at(d, 4), mac: [d[10], d[11], d[12], d[13], d[14], d[15]], version: cstr(&d[16..32]) })
    }
}

/// 모듈 굽기 진행 (RF_STAT).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RfStat {
    /// 0 쉼 · 1 받는 중 · 2 쓰는 중 · 3 모듈이 뜨기를 기다림 · 4 끝 · 5 실패
    pub phase: u8,
    pub percent: u8,
    pub err: u16,
    pub pages: u16,
    pub written: u16,
    pub ms: u32,
}

impl RfStat {
    pub const WRITE: u8 = 2;
    pub const BOOT: u8 = 3;
    pub const DONE: u8 = 4;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < 12 {
            return Err(alloc::format!("RF_STAT 이 짧다 ({} B)", d.len()));
        }
        Ok(RfStat { phase: d[0], percent: d[1], err: u16_at(d, 2), pages: u16_at(d, 4), written: u16_at(d, 6), ms: u32_at(d, 8) })
    }
}

/// 모듈 이미지 (플래시 0 부터의 .bin) 를 검사하고 안에 적힌 판 (`N261224R12`) 을 찾는다. 판을 못 찾으면 빈 글.
/// 구울 수 있는지는 기기가 다시 본다 — 여기서는 다른 파일을 잘못 고른 것을 거른다.
pub fn rf_image_version(b: &[u8]) -> Result<String, String> {
    const MAX: usize = 992 * 1024; // 끝 32 KB 는 등록 자리
    if b.len() < 0x200 || b.len() > MAX {
        return Err(alloc::format!("nRF52840 이미지가 아니다 ({} B — 992 KB 까지)", b.len()));
    }
    let (sp, reset) = (u32_at(b, 0), u32_at(b, 4));
    if !(0x2000_0000..=0x2004_0000).contains(&sp) || reset & 1 == 0 || reset as usize >= b.len() {
        return Err("nRF52840 이미지가 아니다 (벡터가 맞지 않음)".into());
    }
    Ok(find_version(b, b'N').unwrap_or_default())
}

/// 부트로더 자리 (플래시 0 부터 256 KB). UF2 가 이 밖에 쓰면 앱 · 저장 · 공장 설정이 지워진다.
pub const BOOT_ADDR: u32 = 0x1000_0000;
pub const BOOT_SIZE: usize = 0x40000;
/// UF2 family: RP2350 ARM Secure
const UF2_RP2350_ARM_S: u32 = 0xE48B_FF59;

/// 부트로더 UF2 를 검사하고 (이미지, 판 `B261219R2`) 로 편다. 빈틈없이 이어지고 부트로더 자리 안에만 쓰는 것만 받는다.
pub fn boot_uf2(b: &[u8]) -> Result<(Vec<u8>, String), String> {
    let bad = |s: &str| Err(alloc::format!("부트로더 UF2 가 아니다 ({s})"));
    if b.is_empty() || b.len() % 512 != 0 {
        return bad("크기");
    }
    let total = b.len() / 512;
    let mut img = Vec::new();
    for (i, k) in b.chunks_exact(512).enumerate() {
        if u32_at(k, 0) != 0x0A32_4655 || u32_at(k, 4) != 0x9E5D_5157 || u32_at(k, 508) != 0x0AB1_6F30 {
            return bad("UF2 표시");
        }
        if u32_at(k, 8) & 0x2000 == 0 || u32_at(k, 28) != UF2_RP2350_ARM_S {
            return bad("RP2350 용이 아님");
        }
        let n = u32_at(k, 16) as usize;
        if n != 256 || u32_at(k, 20) as usize != i || u32_at(k, 24) as usize != total || u32_at(k, 12) != BOOT_ADDR + img.len() as u32 {
            return bad("블록 차례 · 주소");
        }
        img.extend_from_slice(&k[32..32 + n]);
        if img.len() > BOOT_SIZE {
            return bad("부트로더 자리를 넘음");
        }
    }
    // 앱의 UF2 도 0 부터일 수 있다 (시험 펌웨어) → 'B' 로 시작하는 판이 있어야 한다
    match find_version(&img, b'B') {
        Some(v) => Ok((img, v)),
        None => bad("판이 없음"),
    }
}

/// `<머리 글자>` + 숫자 6 + 'R' + 숫자 1 ~ 3.
fn find_version(b: &[u8], head: u8) -> Option<String> {
    b.windows(9).position(|w| w[0] == head && w[7] == b'R' && w[1..7].iter().all(u8::is_ascii_digit) && w[8].is_ascii_digit()).map(|i| {
        let n = b[i + 8..].iter().take(3).take_while(|c| c.is_ascii_digit()).count();
        String::from_utf8_lossy(&b[i..i + 8 + n]).into_owned()
    })
}

/// DEV_HW_SET 의 36 B (공장 설정). 일련번호는 영문 · 숫자 · `-` `_` `.` 23 자까지 (비워도 된다).
pub fn factory_record(model: u16, rev: u8, serial: &str, epoch: u32) -> Result<Vec<u8>, String> {
    if model == 0 {
        return Err("모델 번호 0 은 기록 지우기다".into());
    }
    if serial.len() > 23 || !serial.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)) {
        return Err("일련번호는 영문 · 숫자 · - _ . 으로 23 자까지".into());
    }
    let mut d = b"M42F".to_vec();
    d.extend_from_slice(&model.to_le_bytes());
    d.extend_from_slice(&[rev, 0]);
    d.extend_from_slice(serial.as_bytes());
    d.resize(8 + 24, 0);
    d.extend_from_slice(&epoch.to_le_bytes());
    Ok(d)
}

impl DevPart {
    pub fn kind_name(&self) -> String {
        const K: [&str; 14] = ["?", "mcu", "display", "touch", "imu", "rtc", "fuel", "audio", "vibrator", "sd", "psram", "flash", "ble", "wifi"];
        K.get(self.kind as usize).filter(|_| self.kind != 0).map_or_else(|| alloc::format!("kind {}", self.kind), |s| (*s).into())
    }

    pub fn state_name(&self) -> &'static str {
        match self.state {
            HW_STATE_NONE => "none",
            HW_STATE_OK => "ok",
            HW_STATE_FAIL => "fail",
            HW_STATE_UNKNOWN => "unknown",
            _ => "?",
        }
    }

    /// attr 를 kind 에 맞게 읽은 글 (없으면 빈 글)
    pub fn attr_text(&self) -> String {
        let a = self.attr;
        match self.kind {
            1 if a > 0 => alloc::format!("{a} MHz"),
            2 if a > 0 => alloc::format!("{} × {}", a & 0xFFFF, a >> 16),
            3 if a > 0 => alloc::format!("{a} points"),
            7 if a > 0 => alloc::format!("{a} Hz"),
            10 | 11 if a >= 1024 => alloc::format!("{} MB", a / 1024),
            10 | 11 if a > 0 => alloc::format!("{a} KB"),
            _ => String::new(),
        }
    }
}

/// 판을 어디서 읽었나 (hw_rev_src)
pub fn hw_rev_src_name(s: u8) -> &'static str {
    match s {
        0 => "default",
        1 => "ID pins",
        2 => "OTP",
        3 => "factory",
        _ => "?",
    }
}

/// STORE_INFO 응답 (83 B, 펌웨어 64): 플래시 게임 영역 · RAM 실행 자리.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StoreInfo {
    pub flash_total: u32,
    pub flash_free: u32,
    /// 가장 큰 이어진 빈 자리 — 넣을 수 있나는 이것으로 (빈 자리가 조각난다)
    pub flash_max: u32,
    pub block: u32,
    pub flash_games: u16,
    /// 한 번에 모을 수 있는 (새로 보내는) 파일 합
    pub stage_max: u32,
    pub ram_max: u32,
    pub ram_used: u32,
    pub ram_loaded: bool,
    pub ram_dir: String,
    pub last_ms: u32,
}

/// 플래시 · RAM 게임 한도 (펌웨어 64): 파일 수 · 폴더 안 경로 길이 (<) · 폴더 이름 길이 (<) · 플래시 게임 수.
pub const STORE_MAX_FILES: usize = 128;
pub const STORE_MAX_PATH: usize = 56;
pub const STORE_MAX_DIR: usize = 48;
pub const STORE_MAX_FLASH_GAMES: u16 = 32;

impl StoreInfo {
    pub const SIZE: usize = 83;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < Self::SIZE {
            return Err(alloc::format!("STORE_INFO 가 짧다 ({} B)", d.len()));
        }
        Ok(StoreInfo {
            flash_total: u32_at(d, 0),
            flash_free: u32_at(d, 4),
            flash_max: u32_at(d, 8),
            block: u32_at(d, 12),
            flash_games: u16_at(d, 16),
            stage_max: u32_at(d, 18),
            ram_max: u32_at(d, 22),
            ram_used: u32_at(d, 26),
            ram_loaded: d[30] != 0,
            ram_dir: cstr(&d[31..79]),
            last_ms: u32_at(d, 79),
        })
    }
}

/// 플래시에 한 게임이 차지하는 자리 (펌웨어 64 판정 식): align(align(96 + 68 × 파일 수, 4096) + Σ align(크기 + 1, 4), 65536).
/// `sizes` = 넣을 파일들의 크기 (점 파일 · save.m42 빼고).
pub fn flash_need(sizes: &[u64]) -> u64 {
    let al = |v: u64, a: u64| v.div_ceil(a) * a;
    al(al(96 + 68 * sizes.len() as u64, 4096) + sizes.iter().map(|&n| al(n + 1, 4)).sum::<u64>(), 65536)
}

/// GAME_LIST 칸.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameEntry {
    /// 자리: WHERE_BUILTIN · WHERE_SD · WHERE_FLASH (RAM 게임은 목록에 없음)
    pub place: u8,
    /// 펌웨어에 박힌 내장 게임 (지울 수 없음, 저장은 lfs)
    pub builtin: bool,
    pub has_save: bool,
    pub running: bool,
    pub size: u32,
    pub save_size: u32,
    pub id: String,
    pub title: String,
    pub version: String,
    /// SD 폴더 (`/games/<dir>`) — 내장은 빈 글자일 수 있다
    pub dir: String,
}

/// GAME_LIST 한 쪽.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameList {
    pub gen: u32,
    pub total: u16,
    pub start: u16,
    pub games: Vec<GameEntry>,
}

impl GameList {
    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < 10 {
            return Err("GAME_LIST 응답이 짧다".into());
        }
        let (gen, total, start, count) = (u32_at(d, 0), u16_at(d, 4), u16_at(d, 6), u16_at(d, 8));
        let mut i = 10;
        let mut games = Vec::new();
        let text = |i: &mut usize| -> Result<String, String> {
            let n = *d.get(*i).ok_or("GAME_LIST 글자가 잘렸다")? as usize;
            let s = d.get(*i + 1..*i + 1 + n).ok_or("GAME_LIST 글자가 잘렸다")?;
            *i += 1 + n;
            Ok(String::from_utf8_lossy(s).trim_end_matches('\0').into())
        };
        for _ in 0..count {
            if i + 10 > d.len() {
                return Err("GAME_LIST 칸이 잘렸다".into());
            }
            let (whr, fl, size, save_size) = (d[i], d[i + 1], u32_at(d, i + 2), u32_at(d, i + 6));
            i += 10;
            games.push(GameEntry {
                place: whr,
                builtin: whr == 0,
                has_save: fl & 1 != 0,
                running: fl & 2 != 0,
                size,
                save_size,
                id: text(&mut i)?,
                title: text(&mut i)?,
                version: text(&mut i)?,
                dir: text(&mut i)?,
            });
        }
        Ok(GameList { gen, total, start, games })
    }
}

fn cstr(d: &[u8]) -> String {
    let end = d.iter().position(|&c| c == 0).unwrap_or(d.len());
    String::from_utf8_lossy(&d[..end]).trim().into()
}

/// INFO 응답 (`boot_info_t`, packed). 앞 104 B 는 공통, 뒤 20 B 는 cmd_ver 부터의 확장.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Info {
    pub magic: u32,
    pub mode: u32,
    pub boot_addr: u32,
    pub boot_size: u32,
    pub firm_addr: u32,
    pub firm_vec_addr: u32,
    pub firm_size: u32,
    pub tag_size: u32,
    pub max_fw_size: u32,
    pub family_id: u32,
    pub name: String,
    pub version: String,
    pub cmd_ver: u32,
    /// 자산 영역 (MONO42).
    pub data_addr: u32,
    pub data_size: u32,
}

impl Info {
    pub const SIZE: usize = 104;
    pub const EXT_SIZE: usize = 20;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < Self::SIZE {
            return Err(alloc::format!("INFO 응답이 {} B (104 B 이상이어야 한다)", d.len()));
        }
        let mut i = Info {
            magic: u32_at(d, 0),
            mode: u32_at(d, 4),
            boot_addr: u32_at(d, 8),
            boot_size: u32_at(d, 12),
            firm_addr: u32_at(d, 16),
            firm_vec_addr: u32_at(d, 20),
            firm_size: u32_at(d, 24),
            tag_size: u32_at(d, 28),
            max_fw_size: u32_at(d, 32),
            family_id: u32_at(d, 36),
            name: cstr(&d[40..72]),
            version: cstr(&d[72..104]),
            ..Default::default()
        };
        if d.len() >= Self::SIZE + Self::EXT_SIZE {
            i.cmd_ver = u32_at(d, 104);
            i.data_addr = u32_at(d, 112);
            i.data_size = u32_at(d, 116);
        }
        Ok(i)
    }

    pub fn is_boot(&self) -> bool {
        self.mode == MODE_BOOT
    }
}

/// VERSION 응답 (`boot_version_t`): 앱 TAG 의 판정 · 크기 · CRC · 버전.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Version {
    /// 0 NONE · 1 RAW · 2 VER · 3 TAG
    pub img_type: u8,
    pub fw_size: u32,
    pub fw_crc: u32,
    pub name: String,
    pub version: String,
}

impl Version {
    pub const SIZE: usize = 76;

    pub fn parse(d: &[u8]) -> Result<Self, String> {
        if d.len() < Self::SIZE {
            return Err(alloc::format!("VERSION 응답이 {} B (76 B 이어야 한다)", d.len()));
        }
        Ok(Version {
            img_type: d[0],
            fw_size: u32_at(d, 4),
            fw_crc: u32_at(d, 8),
            name: cstr(&d[12..44]),
            version: cstr(&d[44..76]),
        })
    }
}

/// 펌웨어 묶음 (`mono42-fw-app.bin`) 앞 TAG (펌웨어 mkapp.py · 부트로더 boot.h 의 app_tag_t):
/// magic "M42P" · fmt · addr · size · crc (이미지 CRC32) · ver[32] · tag_crc (앞 52 B 의 CRC32), 섹터 나머지는 0xFF, 이미지는 0x1000 부터.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppTag {
    pub addr: u32,
    pub size: u32,
    pub crc: u32,
    pub version: String,
}

impl AppTag {
    /// 묶음을 검사한다: TAG magic · tag_crc · 이미지 크기 · 이미지 CRC.
    pub fn parse(bundle: &[u8]) -> Result<Self, String> {
        if bundle.len() < TAG_SIZE + 4 || &bundle[..4] != TAG_MAGIC {
            return Err("앞에 TAG (M42P) 가 없다 — 펌웨어 mkapp.py 가 만든 mono42-fw-app.bin 이어야 한다".into());
        }
        if crc32(&bundle[..52]) != u32_at(bundle, 52) {
            return Err("TAG 의 CRC 가 맞지 않는다".into());
        }
        let t = AppTag { addr: u32_at(bundle, 8), size: u32_at(bundle, 12), crc: u32_at(bundle, 16), version: cstr(&bundle[20..52]) };
        let img = &bundle[TAG_SIZE..];
        if img.len() < t.size as usize {
            return Err(alloc::format!("이미지가 TAG 의 크기 ({} B) 보다 짧다", t.size));
        }
        if crc32(&img[..t.size as usize]) != t.crc {
            return Err("이미지 CRC 가 TAG 와 다르다".into());
        }
        Ok(t)
    }
}

/// 자산 묶음 "M42A" 머리 48 B (펌웨어 mkasset.py · service/asset/asset.h):
/// magic · fmt · count · size (머리 포함 전체) · crc (머리 뒤 전부의 CRC32) · ver · tag[24]. 뒤에 표 count × 32 B · 데이터.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetHead {
    pub fmt: u32,
    pub count: u32,
    pub size: u32,
    pub crc: u32,
    pub ver: u32,
    pub tag: String,
}

impl AssetHead {
    pub const SIZE: usize = 48;

    pub fn parse(bundle: &[u8]) -> Result<Self, String> {
        if bundle.len() < Self::SIZE || &bundle[..4] != ASSET_MAGIC {
            return Err("M42A 자산 묶음이 아니다".into());
        }
        let h = AssetHead {
            fmt: u32_at(bundle, 4),
            count: u32_at(bundle, 8),
            size: u32_at(bundle, 12),
            crc: u32_at(bundle, 16),
            ver: u32_at(bundle, 20),
            tag: cstr(&bundle[24..48]),
        };
        if (h.size as usize) < Self::SIZE || bundle.len() < h.size as usize {
            return Err(alloc::format!("머리의 크기 ({} B) 와 파일이 맞지 않는다", h.size));
        }
        if crc32(&bundle[Self::SIZE..h.size as usize]) != h.crc {
            return Err("자산 CRC 가 머리와 다르다".into());
        }
        Ok(h)
    }
}

/// 자산 영역 크기 (플래시 0x620000 부터 2 MB) — 묶음이 이보다 크면 안 된다.
pub const ASSET_AREA: usize = 0x20_0000;
/// 묶음 형식 번호 (mkasset.py FMT).
pub const ASSET_FMT: u32 = 1;

/// M42A 묶음을 만든다. 펌웨어 `tools/mkasset.py` 와 같은 바이트:
/// 항목은 이름순, 표 count × 32 B (name[24] NUL 끝 0 채움 · ofs (묶음 처음부터) · len),
/// 데이터는 항목마다 4 B 정렬 (빈 곳 0), 끝도 4 B 로 채움. tag 는 23 B 까지.
pub fn build_asset(items: &[(&str, &[u8])], ver: u32, tag: &str) -> Result<Vec<u8>, String> {
    let mut items: Vec<(&str, &[u8])> = items.to_vec();
    items.sort_by(|a, b| a.0.cmp(b.0).then(a.1.cmp(b.1)));
    for w in items.windows(2) {
        if w[0].0 == w[1].0 {
            return Err(alloc::format!("이름이 겹친다: {}", w[0].0));
        }
    }
    let count = items.len();
    let mut table = Vec::with_capacity(32 * count);
    let mut data = Vec::new();
    let mut ofs = AssetHead::SIZE + 32 * count;
    for (name, blob) in &items {
        if name.len() >= 24 {
            return Err(alloc::format!("이름이 길다 (23 B 까지): {name}"));
        }
        let pad = ofs.wrapping_neg() % 4;
        data.resize(data.len() + pad, 0);
        ofs += pad;
        let mut n = [0u8; 24];
        n[..name.len()].copy_from_slice(name.as_bytes());
        table.extend_from_slice(&n);
        table.extend_from_slice(&(ofs as u32).to_le_bytes());
        table.extend_from_slice(&(blob.len() as u32).to_le_bytes());
        data.extend_from_slice(blob);
        ofs += blob.len();
    }
    data.resize(data.len() + ofs.wrapping_neg() % 4, 0);
    let size = AssetHead::SIZE + table.len() + data.len();
    if size > ASSET_AREA {
        return Err(alloc::format!("자산 {size} B 가 영역 {ASSET_AREA} B 보다 크다"));
    }
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(ASSET_MAGIC);
    let mut tg = [0u8; 24];
    let tb = tag.as_bytes();
    let tn = tb.len().min(23);
    tg[..tn].copy_from_slice(&tb[..tn]);
    let mut body = table;
    body.extend_from_slice(&data);
    for v in [ASSET_FMT, count as u32, size as u32, crc32(&body), ver] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&tg);
    out.extend_from_slice(&body);
    Ok(out)
}

/// 묶음의 항목 (이름 · 크기) — 머리는 `AssetHead::parse` 로 먼저 확인한 것.
pub fn asset_items(bundle: &[u8]) -> Vec<(String, u32)> {
    let count = u32_at(bundle, 8) as usize;
    (0..count)
        .filter_map(|i| {
            let o = AssetHead::SIZE + 32 * i;
            (o + 32 <= bundle.len()).then(|| (cstr(&bundle[o..o + 24]), u32_at(bundle, o + 28)))
        })
        .collect()
}

const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut b = 0;
        while b < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            b += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}
static CRC_TABLE: [u32; 256] = crc_table();

/// CRC-32 (IEEE 802.3 반사형 = zlib · 펌웨어 bootCrc32). 블록 비교 · FW_END 확인 · 대사 음성 파일 이름에 쓴다.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn crc32_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn shot_size() {
        assert_eq!(SHOT_BYTES, 15_000);
    }

    #[test]
    fn build_matches_cmdproto() {
        // cmdproto.build(0x0000) = 02 FD 00 00 00 00 00 00 00 + checksum ((~0x01 + 1) & 0xFF = 0x01)
        assert_eq!(build(CMD_INFO, &[]), vec![0x02, 0xFD, 0, 0, 0, 0, 0, 0, 0, 0x01]);
        let p = build(CMD_FW_CRC, &[1, 2, 3]);
        assert_eq!(p.len(), HEAD + 3 + 1);
        assert_eq!(p.iter().fold(0u8, |a, &b| a.wrapping_add(b)), 0, "합이 0 이 되는 체크섬");
    }

    #[test]
    fn parser_skips_junk_and_log() {
        let mut ps = Parser::default();
        let mut bytes = vec![0x55, 0x02, 0x99];
        bytes.extend(build_typed(TYPE_LOG, 0, 0, b"hello\n"));
        let mut bad = build_typed(TYPE_RESP, 1, 0, b"x");
        *bad.last_mut().unwrap() ^= 0xFF; // 체크섬 틀림 → 버림
        bytes.extend(bad);
        let good = build_typed(TYPE_RESP, CMD_VERSION, 0x0D, &[7; 76]);
        // 조각내 넣어도 된다
        bytes.extend(&good);
        for c in bytes.chunks(5) {
            ps.push(c);
        }
        let a = ps.next_packet().unwrap();
        assert_eq!((a.typ, a.data.as_slice()), (TYPE_LOG, &b"hello\n"[..]));
        let b = ps.next_packet().unwrap();
        assert_eq!((b.typ, b.cmd, b.err, b.data.len()), (TYPE_RESP, CMD_VERSION, 0x0D, 76));
        assert!(ps.next_packet().is_none());
        assert_eq!(err_name(0x0D), "WRONG_RANGE");
    }

    #[test]
    fn parse_info_and_version() {
        let mut d = vec![0u8; 124];
        d[4] = 1; // APP
        d[16..20].copy_from_slice(&0x1004_0000u32.to_le_bytes());
        d[40..46].copy_from_slice(b"MONO42");
        d[72..82].copy_from_slice(b"V261219R46");
        d[104] = 1;
        d[112..116].copy_from_slice(&0x1062_0000u32.to_le_bytes());
        d[116..120].copy_from_slice(&(2u32 << 20).to_le_bytes());
        let i = Info::parse(&d).unwrap();
        assert_eq!((i.mode, i.name.as_str(), i.version.as_str(), i.cmd_ver, i.data_size), (1, "MONO42", "V261219R46", 1, 2 << 20));
        assert!(!i.is_boot());
        assert!(Info::parse(&d[..50]).is_err());

        let mut v = vec![0u8; 76];
        v[0] = 3;
        v[4..8].copy_from_slice(&735_000u32.to_le_bytes());
        v[8..12].copy_from_slice(&0xCBCE_786Au32.to_le_bytes());
        v[44..54].copy_from_slice(b"V261219R46");
        let v = Version::parse(&v).unwrap();
        assert_eq!((v.img_type, v.fw_size, v.fw_crc, v.version.as_str()), (3, 735_000, 0xCBCE_786A, "V261219R46"));
    }

    #[test]
    fn app_tag_and_asset_head() {
        // mkapp.py 처럼: TAG 52 B + tag_crc, 섹터 나머지 0xFF, 이미지
        let img: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
        let mut head = Vec::new();
        head.extend_from_slice(b"M42P");
        for v in [1u32, 0x1004_1000, img.len() as u32, crc32(&img)] {
            head.extend_from_slice(&v.to_le_bytes());
        }
        let mut ver = [0u8; 32];
        ver[..10].copy_from_slice(b"V261219R46");
        head.extend_from_slice(&ver);
        let tc = crc32(&head);
        head.extend_from_slice(&tc.to_le_bytes());
        head.resize(TAG_SIZE, 0xFF);
        let mut bundle = head;
        bundle.extend_from_slice(&img);
        let t = AppTag::parse(&bundle).unwrap();
        assert_eq!((t.size, t.version.as_str()), (5000, "V261219R46"));
        let mut bad = bundle.clone();
        bad[TAG_SIZE + 10] ^= 1;
        assert!(AppTag::parse(&bad).is_err(), "이미지가 바뀌면");
        assert!(AppTag::parse(&img).is_err());

        // mkasset.py 처럼: 머리 48 B + 뒤
        let body = [9u8; 40];
        let mut a = Vec::new();
        a.extend_from_slice(b"M42A");
        for v in [1u32, 1, 88, crc32(&body), 3] {
            a.extend_from_slice(&v.to_le_bytes());
        }
        let mut tag = [0u8; 24];
        tag[..5].copy_from_slice(b"fonts");
        a.extend_from_slice(&tag);
        a.extend_from_slice(&body);
        let h = AssetHead::parse(&a).unwrap();
        assert_eq!((h.count, h.size, h.ver, h.tag.as_str()), (1, 88, 3, "fonts"));
        a[60] ^= 1;
        assert!(AssetHead::parse(&a).is_err());
    }

    #[test]
    fn build_asset_matches_mkasset() {
        // python3 mkasset.py 로 만든 것과 같은 바이트: 이름순 · 4 B 정렬 · tag 23 B
        let b = build_asset(&[("zz", &[1, 2, 3]), ("aa", &[9; 5])], 7, "fonts").unwrap();
        let h = AssetHead::parse(&b).unwrap();
        assert_eq!((h.fmt, h.count, h.ver, h.tag.as_str()), (1, 2, 7, "fonts"));
        assert_eq!(h.size as usize, b.len());
        assert_eq!(b.len(), 48 + 64 + 8 + 4);
        assert_eq!(asset_items(&b), vec![("aa".into(), 5), ("zz".into(), 3)]);
        assert_eq!(u32_at(&b, 48 + 24), 112); // aa ofs
        assert_eq!(u32_at(&b, 80 + 24), 120); // zz ofs (117 → 4 B 정렬)
        assert_eq!(&b[112..117], &[9; 5]);
        assert_eq!(&b[117..120], &[0; 3]);
        assert!(build_asset(&[("a", &[]), ("a", &[])], 1, "x").is_err());
        assert!(build_asset(&[("123456789012345678901234", &[])], 1, "x").is_err());
    }

    #[test]
    fn dev_hw_parts() {
        // 펌웨어 66 형식: 머리 40 B + [kind][len][chip u16 · state · rev · attr u32 · 이름 NUL]
        let mut d = vec![0u8; 40];
        d[0] = 1;
        d[2..4].copy_from_slice(&1u16.to_le_bytes());
        d[4] = 1;
        d[6..12].copy_from_slice(b"MONO42");
        let mut part = |kind: u8, chip: u16, state: u8, attr: u32, name: &str, extra: usize| {
            let mut b = vec![];
            b.extend_from_slice(&chip.to_le_bytes());
            b.extend_from_slice(&[state, 0]);
            b.extend_from_slice(&attr.to_le_bytes());
            b.extend_from_slice(name.as_bytes());
            b.push(0);
            b.extend(core::iter::repeat_n(0xEE, extra)); // 나중에 늘어난 본문
            d.extend_from_slice(&[kind, b.len() as u8]);
            d.extend_from_slice(&b);
        };
        part(1, 1, HW_STATE_OK, 300, "RP2350B", 0);
        part(2, 2, HW_STATE_OK, 400 | (300 << 16), "ST7305", 4);
        part(99, 77, HW_STATE_OK, 0, "future", 0); // 모르는 kind
        part(12, 12, HW_STATE_UNKNOWN, 0, "nRF52840", 0);
        part(10, 10, HW_STATE_OK, 8192, "APS6404L", 0);
        d[1] = 6; // 항목 수가 실제보다 많아도 (잘림) 있는 것까지
        let h = DevHw::parse(&d).unwrap();
        assert_eq!((h.ver, h.model_id, h.hw_rev, h.model.as_str(), h.parts.len()), (1, 1, 1, "MONO42", 5));
        assert_eq!((h.parts[0].kind_name(), h.parts[0].attr_text(), h.parts[0].name.as_str()), ("mcu".into(), "300 MHz".into(), "RP2350B"));
        assert_eq!((h.parts[1].attr_text(), h.parts[1].name.as_str()), ("400 × 300".into(), "ST7305"));
        assert_eq!((h.parts[2].kind_name(), h.parts[2].name.as_str()), ("kind 99".into(), "future"));
        assert_eq!((h.parts[3].state_name(), h.parts[4].attr_text()), ("unknown", "8 MB".into()));
        assert!(DevHw::parse(&d[..39]).is_err());
    }

    #[test]
    fn dev_info_ping_event_lists() {
        let mut d = vec![0u8; 176];
        d[0] = 1;
        d[2] = (DEV_FLAG_FILES | DEV_FLAG_SD_READY) as u8;
        d[12..18].copy_from_slice(b"MONO42");
        d[44..54].copy_from_slice(b"V261219R2\0");
        d[98] = 27;
        d[99] = 0xFF;
        d[112..117].copy_from_slice(b"timer");
        d[148..150].copy_from_slice(&1024u16.to_le_bytes());
        d[168..172].copy_from_slice(&0x60FC74FAu32.to_le_bytes());
        let i = DevInfo::parse(&d).unwrap();
        assert_eq!((i.model.as_str(), i.version.as_str(), i.cur_game.as_str(), i.fps), ("MONO42", "V261219R2", "timer", 27));
        assert!(i.has(DEV_FLAG_FILES) && !i.has(DEV_FLAG_GAME));
        assert_eq!((i.max_data, i.asset_crc), (1024, 0x60FC74FA));
        assert!(DevInfo::parse(&d[..100]).is_err());

        let p = Ping::parse(&[0x80, 0, 1, 0, 0, 0, 7, 0, 0, 0]).unwrap();
        assert_eq!((p.flags, p.uptime_ms, p.event_seq), (0x80, 1, 7));
        let p = Ping::parse(&[0x00, 0x0C, 0, 0, 1, 0, 0, 0, 7, 0, 0, 0]).unwrap();
        assert_eq!((p.flags, p.uptime_ms, p.event_seq), (DEV_FLAG_FLASH_GAMES | DEV_FLAG_RAM_RUN, 1, 7));

        // proto 2: flags u32, 뒤 칸 +2 B (174 B)
        let mut d2 = vec![0u8; 174];
        d2[0] = 2;
        d2[2..6].copy_from_slice(&(DEV_FLAG_FILES | DEV_FLAG_MIRROR | DEV_FLAG_RAM_RUN).to_le_bytes());
        d2[14..20].copy_from_slice(b"MONO42");
        d2[46..56].copy_from_slice(b"V261219R26");
        d2[100] = 30;
        d2[114..119].copy_from_slice(b"molly");
        d2[150..152].copy_from_slice(&1024u16.to_le_bytes());
        d2[170..174].copy_from_slice(&0x60FC74FAu32.to_le_bytes());
        let i = DevInfo::parse(&d2).unwrap();
        assert_eq!((i.proto, i.model.as_str(), i.version.as_str(), i.cur_game.as_str(), i.fps), (2, "MONO42", "V261219R26", "molly", 30));
        assert!(i.has(DEV_FLAG_FILES) && i.has(DEV_FLAG_MIRROR) && i.has(DEV_FLAG_RAM_RUN) && !i.has(DEV_FLAG_GAME));
        assert_eq!((i.max_data, i.asset_crc), (1024, 0x60FC74FA));
        assert_eq!((i.model_id, i.hw_rev), (0, 0), "174 B 옛 응답은 모델 0");
        assert!(DevInfo::parse(&d2[..173]).is_err());
        // 펌웨어 66: 178 B, 뒤에 model_id · hw_rev · hw_rev_src
        let mut d3 = d2.clone();
        d3.extend_from_slice(&[1, 0, 1, 0]);
        let i = DevInfo::parse(&d3).unwrap();
        assert_eq!((i.model_id, i.hw_rev, i.hw_rev_src, i.asset_crc, i.serial.as_str()), (1, 1, 0, 0x60FC74FA, ""));
        // 66 7절: 202 B, 뒤에 serial[24] (공장 설정)
        d3[177] = 3;
        let mut sn = [0u8; 24];
        sn[..9].copy_from_slice(b"TEST-0001");
        d3.extend_from_slice(&sn);
        let i = DevInfo::parse(&d3).unwrap();
        assert_eq!((i.hw_rev_src, i.serial.as_str(), hw_rev_src_name(i.hw_rev_src)), (3, "TEST-0001", "factory"));
        d2[0] = 3;
        assert!(DevInfo::parse(&d2).unwrap_err().contains("Studio 를 업데이트"));

        let mut e = vec![1u8];
        let mut id = [0u8; 32];
        id[..5].copy_from_slice(b"cube1");
        e.extend_from_slice(&id);
        e.push(1);
        e.extend_from_slice(b"main.lua:3: boom");
        assert_eq!(Event::parse(&e), Some(Event::GameEnd { id: "cube1".into(), reason: 1, error: "main.lua:3: boom".into() }));
        assert_eq!(Event::parse(&[4, 3, 0, 0, 0, 11, 0]), Some(Event::ListChanged { gen: 3, count: 11 }));
        let mut w = vec![7u8, 5, 0, 0b0001_0001, 0b011];
        for v in [200i16, 150, -500, 300, -812] {
            w.extend_from_slice(&v.to_le_bytes());
        }
        let Some(Event::Input(n)) = Event::parse(&w) else { panic!() };
        assert_eq!((n.seq, n.buttons, n.touch, n.tilt), (5, 0x11, (200, 150), (-500, 300, -812)));
        assert!(n.touching() && n.tilt_ok() && !n.grabbed());
        assert_eq!(Event::parse(&w[..10]), Some(Event::Unknown(7)));
        // STORE_INFO · 플래시 자리 식
        let mut st = vec![0u8; 83];
        st[8..12].copy_from_slice(&(3u32 << 20).to_le_bytes());
        st[22..26].copy_from_slice(&(3u32 << 20).to_le_bytes());
        st[30] = 1;
        st[31..36].copy_from_slice(b"molly");
        let si = StoreInfo::parse(&st).unwrap();
        assert_eq!((si.flash_max, si.ram_max, si.ram_loaded, si.ram_dir.as_str()), (3 << 20, 3 << 20, true, "molly"));
        assert!(StoreInfo::parse(&st[..82]).is_err());
        assert_eq!(flash_need(&[100]), 65536);
        // game_stat 68 B
        let mut gs = vec![0u8; 68];
        gs[0] = 1;
        gs[2..4].copy_from_slice(&267u16.to_le_bytes());
        gs[4..9].copy_from_slice(b"molly");
        gs[36..40].copy_from_slice(&2017u32.to_le_bytes());
        gs[44..48].copy_from_slice(&21500u32.to_le_bytes());
        gs[56..58].copy_from_slice(&146u16.to_le_bytes());
        gs[64..68].copy_from_slice(&3u32.to_le_bytes());
        let g = GameStat::parse(&gs).unwrap();
        assert_eq!((g.state, g.fps_x10, g.id.as_str(), g.frames, g.avg_us, g.heap_kb, g.snd_under), (1, 267, "molly", 2017, 21500, 146, 3));
        assert!(GameStat::parse(&gs[..67]).is_err());
        assert_eq!(flash_need(&[65536 - 4096 - 4]), 65536); // 머리 4096 + 파일 (61437 → 61440) = 65536
        assert_eq!(flash_need(&[61440]), 131072); // 61441 → 61444 + 4096 > 65536
        // MIRROR: 1 줄 = 50 B → [0x01 AA BB] (2 B 그대로) + [0xFE 00] (128 번) 은 넘침, [0xAE 00] (48 번)
        let packed = [0x01, 0xAA, 0xBB, 0xAE, 0x00];
        let row = unpack_bits(&packed, 50).unwrap();
        assert_eq!((&row[..2], row[2..].iter().all(|&b| b == 0)), (&[0xAA, 0xBB][..], true));
        assert_eq!(unpack_bits(&packed, 51), None);
        assert_eq!(unpack_bits(&[0xFF, 0x00], 50), None);
        assert_eq!(unpack_bits(&[0x05, 1], 50), None);
        let mut m = vec![8u8, 7, 0, 10, 0, 1, 3];
        m.extend_from_slice(&packed);
        assert_eq!(Event::parse(&m), Some(Event::Mirror { frame: 7, y: 10, n: 1, flags: 3, packed: packed.to_vec() }));

        // LS: 칸 하나 (폴더 "games")
        let mut l = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 5];
        l.extend_from_slice(b"games");
        let (st, en, more) = parse_ls(&l).unwrap();
        assert_eq!((st, more), (0, false));
        assert_eq!(en, vec![LsEntry { dir: true, size: 0, name: "games".into() }]);

        // GAME_LIST: SD 게임 하나, 저장 있음
        let mut g = Vec::new();
        g.extend_from_slice(&5u32.to_le_bytes());
        g.extend_from_slice(&[1, 0, 0, 0, 1, 0]);
        g.extend_from_slice(&[1, 1]);
        g.extend_from_slice(&1000u32.to_le_bytes());
        g.extend_from_slice(&60u32.to_le_bytes());
        for t in ["molly", "몰리", "0.1.0", "molly"] {
            g.push(t.len() as u8);
            g.extend_from_slice(t.as_bytes());
        }
        let gl = GameList::parse(&g).unwrap();
        assert_eq!((gl.gen, gl.total, gl.games.len()), (5, 1, 1));
        let m = &gl.games[0];
        assert!(!m.builtin && m.has_save && !m.running);
        assert_eq!((m.id.as_str(), m.title.as_str(), m.size, m.save_size), ("molly", "몰리", 1000, 60));
    }

    #[test]
    fn boot_uf2_and_factory() {
        let mk = |addr: u32, fam: u32, n: u32| {
            let mut b = Vec::new();
            for i in 0..n {
                let mut k = vec![0u8; 512];
                for (o, v) in [(0, 0x0A32_4655), (4, 0x9E5D_5157), (8, 0x2000), (12, addr + i * 256), (16, 256), (20, i), (24, n), (28, fam), (508, 0x0AB1_6F30)] {
                    k[o..o + 4].copy_from_slice(&u32::to_le_bytes(v));
                }
                b.extend(k);
            }
            b
        };
        let mut ok = mk(BOOT_ADDR, UF2_RP2350_ARM_S, 3);
        assert!(boot_uf2(&ok).is_err()); // 판이 없다
        // 판이 두 블록에 걸쳐도 찾는다
        ok[32 + 252..32 + 256].copy_from_slice(b"B261");
        ok[512 + 32..512 + 37].copy_from_slice(b"219R2");
        let (img, v) = boot_uf2(&ok).unwrap();
        assert_eq!((img.len(), v.as_str()), (768, "B261219R2"));
        assert!(boot_uf2(&ok[..1024]).is_err()); // 잘렸다
        assert!(boot_uf2(&ok[..1000]).is_err());
        let put = |mut b: Vec<u8>| {
            b[32..41].copy_from_slice(b"B261219R2");
            b
        };
        assert!(boot_uf2(&put(mk(BOOT_ADDR, UF2_RP2350_ARM_S, 1024))).is_ok());
        assert!(boot_uf2(&put(mk(BOOT_ADDR, UF2_RP2350_ARM_S, 1025))).is_err()); // 앱 자리를 덮는다
        assert!(boot_uf2(&put(mk(BOOT_ADDR + 0x40000, UF2_RP2350_ARM_S, 3))).is_err()); // 앱 UF2
        assert!(boot_uf2(&put(mk(BOOT_ADDR, 0xE48B_FF56, 3))).is_err()); // RP2040

        let d = factory_record(1, 2, "TEST-0001", 0x01020304).unwrap();
        assert_eq!((d.len(), &d[..8], &d[8..17], &d[32..]), (36, &b"M42F\x01\0\x02\0"[..], &b"TEST-0001"[..], &[4, 3, 2, 1][..]));
        assert!(factory_record(0, 1, "", 0).is_err() && factory_record(1, 1, "a b", 0).is_err());
        assert!(factory_record(1, 1, &"9".repeat(23), 0).is_ok() && factory_record(1, 1, &"9".repeat(24), 0).is_err());
    }

    #[test]
    fn rf_packets_and_image() {
        let mut d = vec![1u8, 0, 1, 0, 12, 0, 2, 0, 0, 0, 1, 2, 3, 4, 5, 6];
        d.extend_from_slice(b"N261224R12\0\0\0\0\0\0");
        let i = RfInfo::parse(&d).unwrap();
        assert_eq!((i.state, i.chip, i.mac, i.version.as_str()), (RfInfo::READY, RF_CHIP_NRF52840, [1, 2, 3, 4, 5, 6], "N261224R12"));
        assert!(RfInfo::parse(&d[..31]).is_err());
        let s = RfStat::parse(&[4, 100, 0x74, 0, 71, 0, 31, 0, 0x10, 0x27, 0, 0]).unwrap();
        assert_eq!((s.phase, s.percent, s.err, s.pages, s.written, s.ms), (RfStat::DONE, 100, 0x74, 71, 31, 10000));

        let mut b = vec![0u8; 0x1000];
        b[..8].copy_from_slice(&[0xC0, 0x4F, 0x01, 0x20, 0xE1, 0x05, 0, 0]);
        assert_eq!(rf_image_version(&b).unwrap(), "");
        b[0x300..0x30A].copy_from_slice(b"N261224R12");
        assert_eq!(rf_image_version(&b).unwrap(), "N261224R12");
        b[2] = 0x08; // RP2350 의 스택 자리
        assert!(rf_image_version(&b).is_err());
        assert!(rf_image_version(&[0; 16]).is_err());
    }
}
