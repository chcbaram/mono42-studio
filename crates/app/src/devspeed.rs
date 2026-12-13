//! 기기 프레임 시간 어림 (Run > Device speed, `run` 결과의 `device est`).
//!
//! 한 프레임 = Lua 명령 수 × 명령 하나 시간 + 그리기 일 (런타임이 센 `DrawStat`) × 일마다 시간 + 고정 몫 (소리 섞기 등).
//! 계수는 Pico 2 (RP2350, 150 MHz, 코드 플래시 XIP, Lua 64 비트) 실측 — docs/12-device-speed.md 「결과 — C 그리기」.
//! 실측이 없는 것 (`*` 표시) 은 같은 종류 코드에서 어림했다. 실기기가 나오면 다시 맞춘다.

use mono42_runtime_sys::DrawStat;

/// 그리기 일마다 걸리는 시간 (µs, 150 MHz · XIP).
mod us {
    /// 점 하나: 대각선 400 점 71 µs.
    pub const PSET: f32 = 0.17;
    /// 가로줄 하나 + 바이트마다: 사각형 400×300 채우기 = 줄 300 개 320 µs, 가로 400 한 줄 1 µs.
    pub const SPAN: f32 = 0.9;
    pub const SPAN_BYTE: f32 = 0.004;
    /// 비트 줄 하나 · 글자 하나: 글자 28 자 (galmuri11, 줄 약 11) 300 µs.
    pub const BITS: f32 = 0.8;
    pub const GLYPH: f32 = 2.0;
    /// 스프라이트 줄 풀기: 16×16 한 장 106 µs (비트 줄 몫을 뺀 나머지).
    pub const SPR_ROW: f32 = 5.0;
    /// 화면 지우기 (흰 · 검정 / 회색).
    pub const CLS: f32 = 56.0;
    pub const CLS_GRAY: f32 = 205.0;
    /// * screen_save · screen_load (15 KB memcpy).
    pub const COPY: f32 = 50.0;
    /// * poly 채우기: 줄마다 (반올림 · 무늬) + 변마다 (double 비교 · 교점, softfp).
    pub const POLY_ROW: f32 = 1.5;
    pub const POLY_EDGE: f32 = 0.5;
    /// * fog: 줄 × 덩어리 (sqrtf) · 점마다 (float 몇 번).
    pub const FOG_ROW: f32 = 0.6;
    pub const FOG_PX: f32 = 0.15;
    /// * iso:draw 칸 하나: 모으기 (double 몇 번, softfp) · 정렬 · 꼭짓점 반올림 · 면 고르기 (채우기 · 선은 따로 셈).
    pub const ISO_CELL: f32 = 6.0;
    /// 프레임마다 고정: 소리 섞기 (조용할 때 610 µs) · GC · Lua 명령 수의 1000 단위 버림 등 세지 않는 몫.
    /// 예제 4 개 (blocks · bricks · bugtap · tiltball) 실측 평균에 맞춰 잡았다 (docs/12 「기기 속도 흉내」).
    pub const FRAME: f32 = 1500.0;
}

/// 기기 속도 가정. 실기기 설정 (Lua 32 비트 · SRAM 실행 · 클럭) 이 아직 안 정해져서 고른다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    pub name: &'static str,
    pub hint: &'static str,
    /// Lua 명령 하나 (µs).
    pub op_us: f32,
    /// 그리기 · 고정 몫 배율 (1 = XIP 실측).
    pub draw: f32,
}

pub const PROFILES: [Profile; 3] = [
    Profile {
        name: "Conservative",
        hint: "예산 기준: Lua 명령 0.7 µs (실측 중 가장 느린 값), 그리기 XIP 실측",
        op_us: 0.7,
        draw: 1.0,
    },
    Profile { name: "Measured", hint: "Pico 2 실측 보통값: Lua 명령 0.45 µs, 그리기 XIP 실측", op_us: 0.45, draw: 1.0 },
    Profile {
        name: "Fast",
        hint: "Lua 32 비트 · 뜨거운 코드 SRAM 가정: Lua 명령 0.3 µs, 그리기 절반 (예제 SRAM 실행이 약 2 배)",
        op_us: 0.3,
        draw: 0.5,
    },
];

pub fn profile(name: &str) -> Option<Profile> {
    PROFILES.iter().copied().find(|p| p.name == name)
}

/// 한 프레임 어림 (ms): Lua · 그리기 (고정 몫 포함).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cost {
    pub lua: f32,
    pub draw: f32,
}

impl Cost {
    pub fn total(self) -> f32 {
        self.lua + self.draw
    }
}

/// 그리기 일 → µs (XIP 기준).
pub fn draw_us(d: &DrawStat) -> f32 {
    let f = |n: u32, c: f32| n as f32 * c;
    f(d.pset, us::PSET)
        + f(d.span, us::SPAN)
        + f(d.span_bytes, us::SPAN_BYTE)
        + f(d.bits, us::BITS)
        + f(d.glyph, us::GLYPH)
        + f(d.spr_rows, us::SPR_ROW)
        + f(d.cls, us::CLS)
        + f(d.cls_gray, us::CLS_GRAY)
        + f(d.copy, us::COPY)
        + f(d.poly_rows, us::POLY_ROW)
        + f(d.poly_edges, us::POLY_EDGE)
        + f(d.fog_rows, us::FOG_ROW)
        + f(d.fog_px, us::FOG_PX)
        + f(d.iso_cells, us::ISO_CELL)
}

pub fn estimate(ops: u32, d: &DrawStat, p: Profile) -> Cost {
    Cost { lua: ops as f32 * p.op_us / 1000.0, draw: (draw_us(d) + us::FRAME) * p.draw / 1000.0 }
}

/// 어림 시간으로 도는 기기 fps (30 fps 위로는 안 간다).
pub fn fps(ms: f32, target: u32) -> f32 {
    let frame = 1000.0 / target.max(1) as f32;
    1000.0 / ms.max(frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 계수가 실측표를 다시 낸다 (±20 %).
    #[test]
    fn matches_measurements() {
        let near = |got: f32, want: f32| (got - want).abs() <= want * 0.2;
        // 사각형 400×300 채우기: 줄 300 개 · 줄마다 50 바이트
        assert!(near(draw_us(&DrawStat { span: 300, span_bytes: 300 * 50, ..Default::default() }), 320.0));
        // 대각선 400 점
        assert!(near(draw_us(&DrawStat { pset: 400, ..Default::default() }), 71.0));
        // 글자 28 자, 줄 11
        assert!(near(draw_us(&DrawStat { glyph: 28, bits: 28 * 11, ..Default::default() }), 300.0));
        // 스프라이트 16×16: 줄 16 · 비트 줄 약 24
        assert!(near(draw_us(&DrawStat { spr_rows: 16, bits: 24, ..Default::default() }), 106.0));
    }

    #[test]
    fn fps_caps_at_target() {
        assert!((fps(10.0, 30) - 30.0).abs() < 1e-3);
        assert!((fps(100.0, 30) - 10.0).abs() < 1e-3);
    }
}
