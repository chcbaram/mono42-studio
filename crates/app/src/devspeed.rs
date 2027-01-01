//! 기기 프레임 시간 어림 (Run > Device speed, `run` 결과의 `device est`).
//!
//! 한 프레임 = Lua 명령 수 × 명령 하나 시간 + 그리기 일 (런타임이 센 `DrawStat`) × 일마다 시간 + 고정 몫 (소리 섞기 등).
//! 계수는 Pico 2 (RP2350, 150 MHz, 코드 플래시 XIP, Lua 64 비트) 실측 — docs/12-device-speed.md 「결과 — C 그리기」.
//! 실측이 없는 것 (`*` 표시) 은 같은 종류 코드에서 어림했다. 실기기가 나오면 다시 맞춘다.

use mono42_runtime_sys::DrawStat;

/// 그리기 일마다 걸리는 시간 (µs, 150 MHz · XIP).
mod us {
    /// 점 하나: 대각선 400 점 89 µs · 선 24 점 6.2 µs (2026-12-13 다시 잼, 전 71 µs).
    pub const PSET: f32 = 0.23;
    /// 가로줄 하나 + 바이트마다: 사각형 400×300 채우기 = 줄 300 개 320 µs, 가로 400 한 줄 1 µs.
    pub const SPAN: f32 = 0.9;
    pub const SPAN_BYTE: f32 = 0.004;
    /// 비트 줄 하나 · 글자 하나: 글자 28 자 (galmuri11, 줄 약 11) 300 µs.
    pub const BITS: f32 = 0.8;
    pub const GLYPH: f32 = 2.0;
    /// 스프라이트 줄 풀기: 16×16 한 장 139 µs (비트 줄 몫을 뺀 나머지, 2026-12-13 다시 잼 — 전 106 µs).
    pub const SPR_ROW: f32 = 7.5;
    /// 화면 지우기 (흰 · 검정 / 회색).
    pub const CLS: f32 = 56.0;
    pub const CLS_GRAY: f32 = 275.0;
    /// * screen_save · screen_load (15 KB memcpy).
    pub const COPY: f32 = 50.0;
    /// poly 채우기 (정수 길, 2026-12-13 다시 잼 — 무늬 4 줄 미리 · 가로줄을 안에서): 한 번 (변 준비) 6 + 줄마다 0.7
    /// (가로줄 포함, span 으로 세지 않음) + 줄 × 변 0.095. 회색 정수 4 각 36 줄 46 µs · 150 줄 181 µs · 8 각 150 줄 238 µs.
    /// 좌표가 소수면 double 바꾸기로 한 번에 약 9 µs 더 (세지 않음).
    pub const POLY: f32 = 6.0;
    pub const POLY_ROW: f32 = 0.7;
    pub const POLY_EDGE: f32 = 0.095;
    /// * fog: 줄 × 덩어리 (sqrtf) · 점마다 (float 몇 번).
    pub const FOG_ROW: f32 = 0.6;
    pub const FOG_PX: f32 = 0.15;
    /// iso:draw 칸 하나: 모으기 · 정렬 · 꼭짓점 · 면 고르기 (채우기 · 선은 따로 셈). 측정 장면 (pico-bench `iso`, 칸 149 개)
    /// 실측 22.3 ms 에서 poly · 선 몫을 뺀 나머지 (2026-12-13, poly 계수와 같이 맞춤).
    pub const ISO_CELL: f32 = 8.0;
    /// * stroke (굵은 선): 마디 하나 (준비, 테두리 · 속을 따로 셈) · 줄마다 (sqrtf 둘 + 변 넷, 가로줄은 span 으로 따로).
    /// * cam: 옮긴 점 하나 (표에서 셋 읽기 + float 계산 + 표에 쓰기). 기기에서 아직 재지 않은 어림 (2027-01-01).
    pub const STROKE: f32 = 5.0;
    pub const STROKE_ROW: f32 = 1.0;
    pub const CAM_PT: f32 = 3.0;
    /// * v:shapes (깊이 버퍼 몸): 막대 하나 · 막대의 줄 · 깊이를 견준 점 · 선을 고른 점.
    /// 몸만 그리는 시험 카트 실측 (한 번에 두 명 2.6 ms · 네 명 5.1 ms, 2027-01-02) 과 맞는다.
    pub const CAP: f32 = 4.0;
    pub const CAP_ROW: f32 = 1.2;
    pub const CAP_PX: f32 = 0.08;
    pub const CAP_OUT: f32 = 0.15;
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
        + f(d.polys, us::POLY)
        + f(d.strokes, us::STROKE)
        + f(d.stroke_rows, us::STROKE_ROW)
        + f(d.cam_pts, us::CAM_PT)
        + f(d.caps, us::CAP)
        + f(d.cap_rows, us::CAP_ROW)
        + f(d.cap_px, us::CAP_PX)
        + f(d.cap_out, us::CAP_OUT)
}

/// 기기 Lua 힙 중 내장 SRAM 에 드는 양 (펌웨어 55 단계 끝: 뜨거운 코드 약 80 KB 를 SRAM 에서 실행하고 남은 몫, 2026-12-18 —
/// docs/12 「PSRAM 힙」). 넘으면 PSRAM 을 같이 쓴다.
pub const HEAP_SRAM: usize = 160 * 1024;

/// 힙이 SRAM 몫에 찰수록 Lua 명령 하나가 느려지는 배율 (1 = 작은 게임).
///
/// 뜨거운 코드 (lvm · ltable · lgc … · m42_lua · m42_iso) 를 SRAM 에서 돌린 뒤 (55 단계 끝) 는 PSRAM 힙 몫이 작다: 코드가
/// 플래시에 있을 때는 코드와 PSRAM 힙이 XIP 캐시 16 KB 를 같이 써서 서로 밀어냈다 (그때 CUBE 2.5 ~ 4.8 배). 지금 실측
/// CUBE (프레임 힙 약 230 KB, u ≈ 1.4) 스크롤 평균 12 ~ 13.5 ms — 보수적 프로필 (0.7 µs) 에 배율 1.2 를 곱하면 약 1.3 배
/// 느리게 (작은 게임과 같은 여유) 나온다. 그 위 (u > 1.5) 는 잰 것이 없어 같은 기울기로 늘린다 (2 까지).
pub fn heap_spill(heap_used: usize) -> f32 {
    let u = heap_used as f32 / HEAP_SRAM as f32;
    (1.0 + 0.2 * (u - 0.5).max(0.0)).min(2.0)
}

/// 시뮬레이터 힙 → 기기 힙: 기기는 불러온 코드의 지역 변수 이름을 버린다 (`M42_STRIP_LOCALS` 1, 02 문서).
pub fn device_heap(heap_used: usize, strip_bytes: usize) -> usize {
    heap_used.saturating_sub(strip_bytes)
}

pub fn estimate(ops: u32, d: &DrawStat, p: Profile, heap_used: usize) -> Cost {
    Cost { lua: ops as f32 * p.op_us * heap_spill(heap_used) / 1000.0, draw: (draw_us(d) + us::FRAME) * p.draw / 1000.0 }
}

/// 어림 시간으로 도는 기기 fps (게임 fps `target` 위로는 안 간다).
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
        assert!(near(draw_us(&DrawStat { pset: 400, ..Default::default() }), 89.0));
        // 글자 28 자, 줄 11
        assert!(near(draw_us(&DrawStat { glyph: 28, bits: 28 * 11, ..Default::default() }), 300.0));
        // 스프라이트 16×16: 줄 16 · 비트 줄 약 24
        assert!(near(draw_us(&DrawStat { spr_rows: 16, bits: 24, ..Default::default() }), 139.0));
        // poly 회색 4 각 36 줄 (정수 좌표, 가로 3 바이트) · 150 줄 · 8 각 150 줄
        let poly = |rows: u32, n: u32| DrawStat { polys: 1, poly_rows: rows, poly_edges: rows * n, span_bytes: rows * 3, ..Default::default() };
        assert!(near(draw_us(&poly(36, 4)), 45.8));
        assert!(near(draw_us(&poly(150, 4)), 181.0));
        assert!(near(draw_us(&poly(150, 8)), 237.8));
    }

    /// PSRAM 배율: 몫 반 아래는 1, CUBE (u ≈ 1.4) 는 약 1.2, 2 를 넘지 않는다.
    #[test]
    fn heap_spill_matches_device() {
        assert_eq!(heap_spill(HEAP_SRAM / 2), 1.0);
        assert!((heap_spill(230 * 1024) - 1.19).abs() < 0.02);
        assert_eq!(heap_spill(HEAP_SRAM * 20), 2.0);
    }

    #[test]
    fn fps_caps_at_target() {
        assert!((fps(10.0, 30) - 30.0).abs() < 1e-3);
        assert!((fps(100.0, 30) - 10.0).abs() < 1e-3);
    }
}
