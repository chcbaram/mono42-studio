//! MONO42 USB 프로토콜 (펌웨어 CLI · USB CDC 위). 설계: `docs/00-handoff.md` 5.6절.
//!
//! 명령: `ls`, `put`(청크 + CRC), `get`, `run`, `stop`, `shot`(화면 1비트 15 KB), `log`.
//! 아직 뼈대만. 시리얼 입출력은 app 쪽(`serialport`)이 맡고, 여기는 명령 줄 만들기 · 응답 해석만 둔다.
#![no_std]

/// 화면 크기 (MONO42 RLCD, 1비트).
pub const SCREEN_W: usize = 400;
pub const SCREEN_H: usize = 300;
/// `shot` 응답 크기: 400×300 / 8 = 15 000 바이트.
pub const SHOT_BYTES: usize = SCREEN_W * SCREEN_H / 8;

/// CRC-32 (IEEE 802.3, 반사형). `put` 청크 검사 · 음성 파일 이름(대사 CRC32)에 같이 쓴다.
pub const fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    let mut i = 0;
    while i < data.len() {
        crc ^= data[i] as u32;
        let mut b = 0;
        while b < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            b += 1;
        }
        i += 1;
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn shot_size() {
        assert_eq!(SHOT_BYTES, 15_000);
    }
}
