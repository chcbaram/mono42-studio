//! 개발용 화면 캡처: `MONO42_SCREENSHOT=out.png` 로 실행하면 잠시 뒤 창을 PNG 로 저장하고 닫는다.
//! 선택: `MONO42_SCREENSHOT_WAIT_MS` (기본 1500), `MONO42_SCREENSHOT_HOLD=a,left` (그 버튼을 누른 채로),
//! `MONO42_CLICKS=x,y@ms;x,y@ms` (그 시각에 창 좌표 (논리 px) 를 클릭 — 메뉴를 열어 둔 화면 등).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

pub struct Shot {
    path: String,
    start: Instant,
    wait: Duration,
    requested: bool,
    done: Arc<AtomicBool>,
    /// 누른 채로 둘 버튼.
    pub hold: crate::shell::Buttons,
    /// 넣을 클릭 (x, y, ms) — 지난 것은 지운다
    clicks: Vec<(f32, f32, u64)>,
}

impl Shot {
    pub fn from_env() -> Option<Self> {
        Self::from("MONO42_SCREENSHOT")
    }

    /// 2인용의 두 번째 창 (net.rs): `MONO42_PEER_SCREENSHOT` · `…_WAIT_MS` · `…_HOLD`.
    pub fn peer_from_env() -> Option<Self> {
        Self::from("MONO42_PEER_SCREENSHOT")
    }

    fn from(key: &str) -> Option<Self> {
        let path = std::env::var(key).ok().filter(|p| !p.is_empty())?;
        let ms = std::env::var(format!("{key}_WAIT_MS")).ok().and_then(|s| s.parse().ok()).unwrap_or(1500);
        Some(Self {
            path,
            start: Instant::now(),
            wait: Duration::from_millis(ms),
            requested: false,
            done: Arc::new(AtomicBool::new(false)),
            hold: crate::shell::parse(&std::env::var(format!("{key}_HOLD")).unwrap_or_default()),
            clicks: std::env::var("MONO42_CLICKS")
                .unwrap_or_default()
                .split(';')
                .filter_map(|c| {
                    let (xy, ms) = c.split_once('@')?;
                    let (x, y) = xy.split_once(',')?;
                    Some((x.trim().parse().ok()?, y.trim().parse().ok()?, ms.trim().parse().ok()?))
                })
                .collect(),
        })
    }

    /// 때가 된 클릭을 입력에 넣는다 (App::raw_input_hook 에서).
    pub fn inject(&mut self, raw: &mut egui::RawInput) {
        let now = self.start.elapsed().as_millis() as u64;
        while self.clicks.first().is_some_and(|c| c.2 <= now) {
            let (x, y, _) = self.clicks.remove(0);
            let pos = egui::pos2(x, y);
            raw.events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() });
            }
        }
    }

    /// 매 프레임 부른다. 때가 되면 캡처를 요청하고, 저장이 끝나면 창을 닫는다.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.done.load(Ordering::SeqCst) || self.start.elapsed() > self.wait + Duration::from_secs(10) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if !self.requested && self.start.elapsed() >= self.wait {
            self.requested = true;
            let (path, done, c2) = (self.path.clone(), self.done.clone(), ctx.clone());
            ctx.request_screenshot(move |img| {
                match save_png(&path, &img) {
                    Ok(()) => eprintln!("screenshot: {path} ({}x{})", img.size[0], img.size[1]),
                    Err(e) => eprintln!("screenshot: {path}: {e}"),
                }
                done.store(true, Ordering::SeqCst);
                c2.request_repaint();
            });
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

fn save_png(path: &str, img: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = img.size;
    let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&rgba).map_err(|e| e.to_string())
}
