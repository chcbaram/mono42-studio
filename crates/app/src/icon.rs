//! 앱 아이콘을 코드로 그린다 (그림 파일 없이). 시뮬레이터 본체(`shell.rs`)와 같은 색의 노란 MONO42 를 단순하게:
//! 둥근 본체 · 검은 화면 테두리 · RLCD 화면 안 로봇 하나 · D-pad · A/B · SELECT/START.
//! 작은 크기(16 · 32 px)에서도 알아보게 화면 안은 로봇 한 마리와 땅 한 줄만 둔다.
//!
//! - 실행 중: `main` 이 창 · Dock 아이콘으로 붙인다 (`rgba`).
//! - 배포: `mono42-studio icon DIR` 이 PNG · `.icns` · `.ico` 를 쓴다. 꺼져 있는 앱의 Finder · 탐색기 아이콘은
//!   파일에 박힌 것을 보이므로 묶을 때 쓴다. 두 형식 다 PNG 를 그대로 담을 수 있어 다른 도구가 필요 없다
//!   (baram-can-studio `icon.rs` 와 같은 방식).

use std::path::Path;

use eframe::egui::Color32;

use crate::shell;

/// 로봇 도트 그림 (`#` = 검정). 시안 그림의 주인공을 줄인 것.
const ROBOT: [&str; 10] = [
    "....##....",
    "....##....",
    ".########.",
    ".#......#.",
    "##.#..#.##",
    ".#......#.",
    ".#.####.#.",
    ".########.",
    "..#....#..",
    ".##....##.",
];

/// 둥근 사각형 안인가.
fn in_rrect(x: f32, y: f32, (x0, y0, x1, y1): (f32, f32, f32, f32), r: f32) -> bool {
    if x < x0 || x > x1 || y < y0 || y > y1 {
        return false;
    }
    let cx = x.clamp(x0 + r, x1 - r);
    let cy = y.clamp(y0 + r, y1 - r);
    (x - cx).powi(2) + (y - cy).powi(2) <= r * r
}

/// 한 점의 색 (`u`, `v` = 0..1 아이콘 좌표, `s` = 아이콘 한 변 픽셀). 본체 밖이면 None (투명).
fn paint(u: f32, v: f32, s: f32) -> Option<Color32> {
    // 본체: 세로로 조금 긴 비율 (실물 508 : 544 에 가깝게), 둘레에 macOS 아이콘처럼 여백
    let body = (0.12, 0.07, 0.88, 0.93);
    if !in_rrect(u, v, body, 0.09) {
        return None;
    }
    // 본체 테두리 선 (큰 크기에서만 보인다)
    let line = (1.0 / s).max(0.006);
    if !in_rrect(u, v, (body.0 + line, body.1 + line, body.2 - line, body.3 - line), 0.09 - line) {
        return Some(shell::BODY_EDGE);
    }

    // 화면 테두리 · 화면 (4 : 3)
    if in_rrect(u, v, (0.18, 0.13, 0.82, 0.62), 0.035) {
        let scr = (0.235, 0.175, 0.765, 0.5725);
        if !(u >= scr.0 && u < scr.2 && v >= scr.1 && v < scr.3) {
            return Some(shell::BEZEL_COL);
        }
        // 화면 안: 땅 한 줄 + 로봇. 칸 크기는 화면 높이의 1/14
        let unit = (scr.3 - scr.1) / 14.0;
        let ground = scr.3 - unit * 2.5;
        if v >= ground {
            return Some(if v < ground + unit * 0.6 { crate::app::RLCD_BLACK } else { RLCD_GROUND });
        }
        let ox = (scr.0 + scr.2) / 2.0 - unit * 5.0;
        let oy = ground - unit * ROBOT.len() as f32;
        let (gx, gy) = (((u - ox) / unit).floor(), ((v - oy) / unit).floor());
        if gx >= 0.0
            && gy >= 0.0
            && (gy as usize) < ROBOT.len()
            && (gx as usize) < ROBOT[0].len()
            && ROBOT[gy as usize].as_bytes()[gx as usize] == b'#'
        {
            return Some(crate::app::RLCD_BLACK);
        }
        return Some(crate::app::RLCD_WHITE);
    }

    // D-pad
    let (dx, dy) = (u - 0.31, v - 0.765);
    let (arm, half) = (0.095, 0.034);
    if (dx.abs() <= half && dy.abs() <= arm) || (dy.abs() <= half && dx.abs() <= arm) {
        return Some(if dx * dx + dy * dy <= 0.012 * 0.012 { shell::KEY_DOWN } else { shell::KEY });
    }
    // B · A
    for cx in [0.615, 0.745] {
        if (u - cx).powi(2) + (v - 0.765).powi(2) <= 0.05 * 0.05 {
            return Some(shell::AB);
        }
    }
    // SELECT · START
    for cx in [0.45, 0.55] {
        if in_rrect(u, v, (cx - 0.035, 0.865, cx + 0.035, 0.89), 0.0125) {
            return Some(shell::PILL_COL);
        }
    }
    Some(shell::BODY)
}

/// RLCD 화면 땅 무늬 (검정과 흰색 사이).
const RLCD_GROUND: Color32 = Color32::from_rgb(0x7E, 0x82, 0x74);

/// `size` × `size` RGBA (투명 바탕). 가장자리는 4 × 4 표본으로 부드럽게.
pub fn rgba(size: u32) -> Vec<u8> {
    const N: usize = 4;
    let s = size as f32;
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let (mut acc, mut hit) = ([0u32; 3], 0u32);
            for sy in 0..N {
                for sx in 0..N {
                    let x = (px as f32 + (sx as f32 + 0.5) / N as f32) / s;
                    let y = (py as f32 + (sy as f32 + 0.5) / N as f32) / s;
                    if let Some(c) = paint(x, y, s) {
                        for (k, v) in [c.r(), c.g(), c.b()].into_iter().enumerate() {
                            acc[k] += v as u32;
                        }
                        hit += 1;
                    }
                }
            }
            let i = ((py * size + px) * 4) as usize;
            for k in 0..3 {
                out[i + k] = acc[k].checked_div(hit).unwrap_or(0) as u8;
            }
            out[i + 3] = (hit * 255 / (N * N) as u32) as u8;
        }
    }
    out
}

/// PNG 바이트.
pub fn png(size: u32) -> Vec<u8> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("png header");
        w.write_image_data(&rgba(size)).expect("png data");
    }
    buf
}

/// macOS `.icns`: 크기별 PNG 를 담는다. ic04/ic05(16 · 32 1 배)는 PNG 가 아니라 빼고, 그 크기는 macOS 가 줄여 쓴다.
pub fn icns() -> Vec<u8> {
    const TYPES: [(&[u8; 4], u32); 8] = [
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ];
    let mut body = Vec::new();
    for (kind, size) in TYPES {
        let p = png(size);
        body.extend_from_slice(kind);
        body.extend_from_slice(&(8 + p.len() as u32).to_be_bytes());
        body.extend_from_slice(&p);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(8 + body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

/// Windows `.ico`: 크기별 PNG 를 담는다.
pub fn ico() -> Vec<u8> {
    const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = SIZES.iter().map(|&s| png(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pngs.len() as u32;
    for (&size, p) in SIZES.iter().zip(&pngs) {
        let side = (size % 256) as u8; // 256 은 0 으로 적는다
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(p.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += p.len() as u32;
    }
    for p in &pngs {
        out.extend_from_slice(p);
    }
    out
}

/// `mono42-studio icon DIR`: 배포용 아이콘 파일을 쓴다.
pub fn write_files(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("mono42-studio.png"), png(1024))?;
    std::fs::write(dir.join("mono42-studio.icns"), icns())?;
    std::fs::write(dir.join("mono42-studio.ico"), ico())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_clear_body_drawn() {
        let n = 64;
        let px = rgba(n);
        let at = |x: u32, y: u32| &px[((y * n + x) * 4) as usize..((y * n + x) * 4 + 4) as usize];
        assert_eq!(at(0, 0)[3], 0, "바깥 모서리는 투명");
        assert_eq!(at(n / 2, n / 2)[3], 255, "가운데는 불투명");
        let has = |c: Color32| px.chunks(4).any(|p| p[..3] == [c.r(), c.g(), c.b()] && p[3] == 255);
        assert!(has(shell::BODY) && has(shell::AB) && has(crate::app::RLCD_BLACK));
    }

    #[test]
    fn containers_are_well_formed() {
        let i = icns();
        assert_eq!(&i[..4], b"icns");
        assert_eq!(u32::from_be_bytes(i[4..8].try_into().unwrap()) as usize, i.len());
        let o = ico();
        assert_eq!(&o[..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([o[4], o[5]]), 7);
    }
}
