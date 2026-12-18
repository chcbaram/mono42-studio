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
}

