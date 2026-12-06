//! `.m42f` 글꼴 파일 쓰기 (읽는 쪽은 `runtime/src/m42_font.c`). 형식은 `docs/05-fonts.md`.
//!
//! ```text
//! 0   "M42F"
//! 4   u8  판 (1)
//! 5   u8  줄 높이 (ascent + descent)
//! 6   u8  ascent (줄 위에서 기준선까지)
//! 7   u8  예약 (0)
//! 8   u32 글자 수 N
//! 12  u32 비트맵 시작 위치 (파일 처음부터)
//! 16  글자 표 N × 12 바이트, 글자 코드 순:
//!       u32 글자 코드
//!       u32 비트맵 위치 (비트맵 시작부터, 아래 24비트) | 펜 이동 폭 << 24
//!       u8 w, u8 h, i8 xoff, i8 yoff     (yoff: 비트맵 아래 모서리, 기준선 위가 +)
//! ..  비트맵: 글자마다 줄당 (w+7)/8 바이트, MSB 가 왼쪽, 위 줄부터
//! ```
//! 모든 수는 little-endian. 런타임은 이 덩어리를 메모리(플래시 · PSRAM)에서 그대로 읽는다.

use crate::bdf::{Font, Glyph};

pub const MAGIC: &[u8; 4] = b"M42F";
pub const VERSION: u8 = 1;
const HEADER: usize = 16;
const ENTRY: usize = 12;

/// `keep` 에 맞는 글자만 담아 `.m42f` 바이트를 만든다.
pub fn write(font: &Font, keep: impl Fn(u32) -> bool) -> Result<Vec<u8>, String> {
    let glyphs: Vec<&Glyph> = font.glyphs.iter().filter(|g| keep(g.codepoint)).collect();
    let line_h = font.ascent + font.descent;
    if font.ascent > 255 || line_h > 255 {
        return Err(format!("font too tall: ascent {} line {}", font.ascent, line_h));
    }
    let bitmap_start = HEADER + glyphs.len() * ENTRY;
    let mut table = Vec::with_capacity(glyphs.len() * ENTRY);
    let mut bitmaps = Vec::new();
    for g in &glyphs {
        let fits = |v: i32| (-128..=127).contains(&v);
        if g.w > 255 || g.h > 255 || g.advance > 255 || !fits(g.xoff) || !fits(g.yoff) {
            return Err(format!("glyph U+{:04X} too big", g.codepoint));
        }
        let off = bitmaps.len() as u32;
        if off >= 1 << 24 {
            return Err("font too big (bitmaps over 16 MB)".into());
        }
        table.extend_from_slice(&g.codepoint.to_le_bytes());
        table.extend_from_slice(&(off | (g.advance << 24)).to_le_bytes());
        table.extend_from_slice(&[g.w as u8, g.h as u8, g.xoff as i8 as u8, g.yoff as i8 as u8]);
        bitmaps.extend_from_slice(&g.rows);
    }
    let mut out = Vec::with_capacity(bitmap_start + bitmaps.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&[VERSION, line_h as u8, font.ascent as u8, 0]);
    out.extend_from_slice(&(glyphs.len() as u32).to_le_bytes());
    out.extend_from_slice(&(bitmap_start as u32).to_le_bytes());
    out.extend_from_slice(&table);
    out.extend_from_slice(&bitmaps);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_and_table() {
        let f = crate::bdf::parse(crate::bdf::tests::SAMPLE).unwrap();
        let b = write(&f, |_| true).unwrap();
        assert_eq!(&b[0..4], MAGIC);
        assert_eq!((b[4], b[5], b[6]), (1, 10, 8));
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 2);
        let bm = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        assert_eq!(bm, 16 + 24);
        // 두 번째 글자 'A': 비트맵 위치 0 (공백은 비트맵이 없다), 폭 6
        let e = &b[28..40];
        assert_eq!(u32::from_le_bytes(e[0..4].try_into().unwrap()), 65);
        assert_eq!(u32::from_le_bytes(e[4..8].try_into().unwrap()), 6 << 24);
        assert_eq!(&e[8..12], &[5, 3, 0, 0]);
        assert_eq!(&b[bm..], &[0x20, 0x50, 0xF8]);
        // 고르기
        assert_eq!(u32::from_le_bytes(write(&f, |c| c == 65).unwrap()[8..12].try_into().unwrap()), 1);
    }
}
