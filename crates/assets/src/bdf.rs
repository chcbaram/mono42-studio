//! BDF (Glyph Bitmap Distribution Format) 읽기. 픽셀 폰트 비트맵을 그대로 담은 텍스트 형식.

/// 글자 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glyph {
    pub codepoint: u32,
    /// 다음 글자까지 펜이 움직이는 폭 (DWIDTH x).
    pub advance: u32,
    /// 비트맵 크기.
    pub w: u32,
    pub h: u32,
    /// 비트맵 왼쪽 아래 모서리의 위치 (펜 · 기준선 기준, 위가 +). BDF `BBX` 의 xoff · yoff.
    pub xoff: i32,
    pub yoff: i32,
    /// 줄마다 (w+7)/8 바이트, MSB 가 왼쪽, 위 줄부터.
    pub rows: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct Font {
    pub ascent: u32,
    pub descent: u32,
    pub glyphs: Vec<Glyph>,
}

pub fn parse(text: &str) -> Result<Font, String> {
    let mut font = Font::default();
    let mut bbox_h = 0i32;
    let mut bbox_yoff = 0i32;
    let mut lines = text.lines().enumerate();
    while let Some((n, line)) = lines.next() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("FONT_ASCENT") => font.ascent = num(it.next(), n)?,
            Some("FONT_DESCENT") => font.descent = num(it.next(), n)?,
            Some("FONTBOUNDINGBOX") => {
                let v: Vec<i32> = it.map(|s| s.parse().unwrap_or(0)).collect();
                if v.len() == 4 {
                    bbox_h = v[1];
                    bbox_yoff = v[3];
                }
            }
            Some("STARTCHAR") => {
                if let Some(g) = parse_char(&mut lines)? {
                    font.glyphs.push(g);
                }
            }
            _ => {}
        }
    }
    // FONT_ASCENT 가 없는 BDF 는 글꼴 상자에서
    if font.ascent == 0 && font.descent == 0 {
        font.ascent = (bbox_h + bbox_yoff).max(0) as u32;
        font.descent = (-bbox_yoff).max(0) as u32;
    }
    font.glyphs.sort_by_key(|g| g.codepoint);
    font.glyphs.dedup_by_key(|g| g.codepoint);
    Ok(font)
}

fn num<T: std::str::FromStr>(s: Option<&str>, line: usize) -> Result<T, String> {
    s.and_then(|s| s.parse().ok()).ok_or_else(|| format!("line {}: bad number", line + 1))
}

/// STARTCHAR 다음부터 ENDCHAR 까지. ENCODING 이 음수(코드 없음)면 None.
fn parse_char<'a>(lines: &mut impl Iterator<Item = (usize, &'a str)>) -> Result<Option<Glyph>, String> {
    let mut g = Glyph { codepoint: 0, advance: 0, w: 0, h: 0, xoff: 0, yoff: 0, rows: Vec::new() };
    let mut enc: i64 = -1;
    let mut in_bitmap = false;
    for (n, line) in lines.by_ref() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or("");
        if key == "ENDCHAR" {
            if enc < 0 {
                return Ok(None);
            }
            g.codepoint = enc as u32;
            let stride = g.w.div_ceil(8) as usize;
            g.rows.resize(stride * g.h as usize, 0);
            return Ok(Some(g));
        }
        if in_bitmap {
            let stride = g.w.div_ceil(8) as usize;
            for k in 0..stride {
                let b = key.get(k * 2..k * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
                g.rows.push(b);
            }
            continue;
        }
        match key {
            "ENCODING" => enc = num(it.next(), n)?,
            "DWIDTH" => g.advance = num(it.next(), n)?,
            "BBX" => {
                g.w = num(it.next(), n)?;
                g.h = num(it.next(), n)?;
                g.xoff = num(it.next(), n)?;
                g.yoff = num(it.next(), n)?;
            }
            "BITMAP" => in_bitmap = true,
            _ => {}
        }
    }
    Err("unexpected end of file inside STARTCHAR".into())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const SAMPLE: &str = "STARTFONT 2.1
FONT test
FONTBOUNDINGBOX 8 10 0 -2
FONT_ASCENT 8
FONT_DESCENT 2
CHARS 3
STARTCHAR A
ENCODING 65
DWIDTH 6 0
BBX 5 3 0 0
BITMAP
20
50
F8
ENDCHAR
STARTCHAR space
ENCODING 32
DWIDTH 4 0
BBX 0 0 0 0
BITMAP
ENDCHAR
STARTCHAR nocode
ENCODING -1
DWIDTH 4 0
BBX 1 1 0 0
BITMAP
80
ENDCHAR
ENDFONT
";

    #[test]
    fn parses_metrics_and_bitmaps() {
        let f = parse(SAMPLE).unwrap();
        assert_eq!((f.ascent, f.descent), (8, 2));
        assert_eq!(f.glyphs.len(), 2); // 코드 없는 글자는 뺀다
        assert_eq!(f.glyphs[0].codepoint, 32);
        let a = &f.glyphs[1];
        assert_eq!((a.codepoint, a.advance, a.w, a.h), (65, 6, 5, 3));
        assert_eq!(a.rows, vec![0x20, 0x50, 0xF8]);
    }
}
