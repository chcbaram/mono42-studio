//! 시뮬레이터 화면 위 성능 오버레이 (View > Perf overlay): FPS · Lua 명령 수 · 기기 CPU 부하 · 최근 1초 부하 막대.
//!
//! 게임 화면(프레임버퍼)에 그리지 않고 egui 로 위에 겹친다 — 게임 화면 · 캡처 · `run` 결과는 그대로.
//! 색은 눈에 띄는 녹색 (게임 화면이 흑백이라 겹쳐도 구별된다), 예산을 넘은 값 · 막대는 빨강.
//! CPU = 기기 시간 어림 (`devspeed`, STATS 의 DEVICE 와 같은 가정) ÷ 한 프레임 (27 fps 면 37 ms). 100 % 를 넘으면 그 프레임은 cart.json 의 fps 를 놓친다.

use eframe::egui::{self, Color32, FontFamily, FontId, Pos2, Rect, Stroke, Vec2};

use crate::devspeed;
use crate::sim::Sim;

const GREEN: Color32 = Color32::from_rgb(0x3C, 0xFF, 0x6E);
const RED: Color32 = Color32::from_rgb(0xFF, 0x50, 0x46);
const BG: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 170);

/// `scr` = LCD 화면 자리. 그 왼쪽 위에 겹친다.
pub fn overlay(ui: &egui::Ui, scr: Rect, sim: &Sim) {
    let budget = 1000.0 / sim.fps.max(1) as f32;
    let k = |v: u32| if v < 1000 { "<1k".to_string() } else { format!("{}k", v / 1000) };
    let (ops_avg, ops_max) = sim.ops_stats().unwrap_or((0, 0));
    let dev = sim.dev_stats();
    let (load, load_max) = dev.map_or((0.0, 0.0), |(a, m)| (a.total() / budget * 100.0, m / budget * 100.0));
    let dev_fps = dev.map_or(0.0, |(a, _)| devspeed::fps(a.total(), sim.fps));

    let mut lines: Vec<(String, bool)> = vec![
        // Device speed 를 켜면 실제 FPS 가 곧 기기 어림 FPS
        (
            if sim.pace {
                format!("FPS {:>3}  (device speed)", sim.real_fps())
            } else {
                format!("FPS {:>3}  device {:>4.1}", sim.real_fps(), dev_fps)
            },
            dev_fps < sim.fps as f32 - 0.5,
        ),
        (format!("OPS {:>4} avg {:>4} max", k(ops_avg), k(ops_max)), false),
        (format!("CPU {:>3.0}%  max {:>3.0}%", load, load_max), load > 100.0 || load_max > 100.0),
    ];
    if let Some((a, _)) = dev {
        lines.push((format!("    lua {:.1} + draw {:.1} ms", a.lua, a.draw), false));
    }

    let size = (scr.height() / 300.0 * 9.0).clamp(10.0, 15.0);
    let font = FontId::new(size, FontFamily::Monospace);
    let painter = ui.painter_at(scr);
    let pad = size * 0.4;
    let line_h = size * 1.2;
    let galleys: Vec<_> = lines
        .iter()
        .map(|(s, warn)| painter.layout_no_wrap(s.clone(), font.clone(), if *warn { RED } else { GREEN }))
        .collect();
    let text_w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max);
    let graph_h = size * 2.2;
    let box_w = text_w + pad * 2.0;
    let box_h = pad * 2.0 + line_h * galleys.len() as f32 + pad + graph_h;
    let at = scr.min + Vec2::splat(size * 0.5);
    painter.rect_filled(Rect::from_min_size(at, Vec2::new(box_w, box_h)), 3.0, BG);
    for (i, g) in galleys.into_iter().enumerate() {
        painter.galley(at + Vec2::new(pad, pad + line_h * i as f32), g, GREEN);
    }

    // 최근 1초의 프레임마다 부하 막대 (높이 = 200 % 까지, 가는 선 = 100 %)
    let g0 = Pos2::new(at.x + pad, at.y + box_h - pad - graph_h);
    let gw = box_w - pad * 2.0;
    let cap = sim.fps.max(1) as usize;
    let bw = gw / cap as f32;
    let hist: Vec<f32> = sim.dev_history().map(|c| c.total() / budget).collect();
    let skip = hist.len().saturating_sub(cap);
    for (i, v) in hist[skip..].iter().enumerate() {
        let h = (v / 2.0).min(1.0) * graph_h;
        let x = g0.x + bw * i as f32;
        let r = Rect::from_min_max(Pos2::new(x, g0.y + graph_h - h), Pos2::new(x + (bw - 1.0).max(1.0), g0.y + graph_h));
        painter.rect_filled(r, 0.0, if *v > 1.0 { RED } else { GREEN });
    }
    let y100 = g0.y + graph_h / 2.0;
    painter.line_segment([Pos2::new(g0.x, y100), Pos2::new(g0.x + gw, y100)], Stroke::new(1.0, GREEN.gamma_multiply(0.5)));
}
