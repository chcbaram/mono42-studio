//! 시뮬레이터 본체 모양: 화면 테두리 · D-pad · SELECT · START · B · A.
//!
//! 그림 파일이 아니라 도형으로 그린다 (어떤 배율에서도 선명, 실제 케이스가 정해지면 아래 수치만 바꾼다).
//! 모든 길이는 LCD 픽셀 단위 (화면 = 400 × 300). PCB 아트웍 중이라 지금 배치는 임시.
//!
//! 본체 버튼은 화면 버튼 입력도 맡는다: 마우스로 누를 수 있고, 키보드로 눌린 버튼도 눌린 모양으로 보인다 (게임패드도 같은 자리로, `gamepad.rs`).
//! 색은 기기 색이라 테마(`theme.rs`)를 따르지 않는다 (노란 본체, 2026-12-06 시안).

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Stroke, TextureId, Vec2};

/// 버튼 순서 = API `btn(k)` 의 순서 (`docs/00-handoff.md` 5.4절).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    Start,
    Select,
}

pub const BTN_COUNT: usize = 8;
pub const BTN_ALL: [Btn; BTN_COUNT] =
    [Btn::Up, Btn::Down, Btn::Left, Btn::Right, Btn::A, Btn::B, Btn::Start, Btn::Select];
pub const BTN_NAMES: [&str; BTN_COUNT] = ["up", "down", "left", "right", "a", "b", "start", "select"];

/// 눌린 버튼들. 비트 k = `BTN_ALL[k]`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons(pub u8);

impl Buttons {
    pub fn get(self, b: Btn) -> bool {
        self.0 & (1 << b as u8) != 0
    }
    pub fn set(&mut self, b: Btn, on: bool) {
        if on {
            self.0 |= 1 << b as u8;
        } else {
            self.0 &= !(1 << b as u8);
        }
    }
}

impl std::ops::BitOr for Buttons {
    type Output = Self;
    fn bitor(self, o: Self) -> Self {
        Self(self.0 | o.0)
    }
}

// ── 배치 (LCD 픽셀 단위) ──────────────────────────────────────

// 기기 그림(2026-12-06 시안)에서 잰 값: 화면 폭 750 px = LCD 400 → 1.875 px 를 1 로 환산.
// 세로로 긴 본체, 위쪽 큰 화면, 아래 왼쪽 D-pad, 오른쪽 B · A 가로 한 줄, 그 아래 가운데 SELECT · START.

pub const BODY_W: f32 = 508.0;
pub const BODY_H: f32 = 544.0;
const BODY_R: f32 = 22.0;
/// 화면 테두리(검은 유리) 바깥 사각형.
const BEZEL: Rect = Rect { min: Pos2::new(18.0, 17.0), max: Pos2::new(490.0, 364.0) };
const BEZEL_R: f32 = 10.0;
/// LCD 화면 왼쪽 위.
const SCREEN_AT: Pos2 = Pos2::new(54.0, 40.0);
const DPAD_C: Pos2 = Pos2::new(107.0, 448.0);
/// D-pad 팔 길이(가운데에서 끝까지) · 반폭.
const DPAD_ARM: f32 = 45.0;
const DPAD_HALF: f32 = 16.5;
const SELECT_C: Pos2 = Pos2::new(226.0, 503.0);
const START_C: Pos2 = Pos2::new(281.0, 503.0);
const PILL: Vec2 = Vec2::new(40.0, 15.0);
const B_C: Pos2 = Pos2::new(352.0, 447.0);
const A_C: Pos2 = Pos2::new(420.0, 447.0);
const AB_R: f32 = 22.0;

// 배치 수치를 바꿔도 본체 밖으로 나가지 않게 (컴파일할 때 검사).
const _: () = {
    assert!(BEZEL.max.x <= BODY_W && A_C.x + AB_R <= BODY_W - 8.0);
    assert!(DPAD_C.y + DPAD_ARM <= BODY_H - 8.0 && B_C.y + AB_R <= BODY_H - 8.0);
    assert!(SELECT_C.y + PILL.y / 2.0 + 14.0 <= BODY_H - 4.0);
    assert!(SCREEN_AT.x >= BEZEL.min.x && SCREEN_AT.x + 400.0 <= BEZEL.max.x);
    assert!(SCREEN_AT.y >= BEZEL.min.y && SCREEN_AT.y + 300.0 <= BEZEL.max.y);
};

// ── 색 (기기 그림 시안: 노란 본체 · 검은 화면 테두리 · 짙은 회색 D-pad · 자주색 A/B · 회색 SELECT/START) ──

pub(crate) const BODY: Color32 = Color32::from_rgb(0xF8, 0xE3, 0x5A);
pub(crate) const BODY_EDGE: Color32 = Color32::from_rgb(0xE0, 0xC6, 0x3E);
pub(crate) const BEZEL_COL: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x1E);
/// D-pad.
pub(crate) const KEY: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x3C);
pub(crate) const KEY_DOWN: Color32 = Color32::from_rgb(0x1C, 0x1C, 0x1E);
/// SELECT · START.
pub(crate) const PILL_COL: Color32 = Color32::from_rgb(0x86, 0x86, 0x82);
const PILL_DOWN: Color32 = Color32::from_rgb(0x5E, 0x5E, 0x5A);
/// 단추 위 글자 · 화살표.
const LABEL: Color32 = Color32::from_rgb(0xE8, 0xE6, 0xE0);
const LABEL_DOWN: Color32 = Color32::from_rgb(0x9A, 0x98, 0x92);
/// 본체에 인쇄한 글자 (SELECT · START).
const PRINT: Color32 = Color32::from_rgb(0x8C, 0x7A, 0x22);
pub(crate) const AB: Color32 = Color32::from_rgb(0x9C, 0x36, 0x62);
const AB_DOWN: Color32 = Color32::from_rgb(0x6E, 0x22, 0x44);

/// 본체를 그린다. `px` = LCD 픽셀 하나의 크기(포인트), `held` = 키보드 등으로 눌린 버튼 (눌린 모양으로).
/// `shake` = 진동 흔들림 (LCD 픽셀). 돌려주는 값: 이번 화면에서 마우스로 누르고 있는 버튼 · 터치 · LCD 화면 자리.
/// 점을 실제 화면 픽셀 경계에 맞춘다. LCD 화면은 실제 픽셀 정수 배로 그리는데, 시작점이 픽셀 사이에 걸리면
/// NEAREST 샘플링이 어떤 줄은 두 번 · 어떤 줄은 한 번 골라 디더 무늬에 줄무늬가 생기고 글자 획 굵기가 들쭉날쭉해진다.
pub fn snap(ui: &egui::Ui, p: Pos2) -> Pos2 {
    let ppp = ui.ctx().pixels_per_point();
    Pos2::new((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp)
}

/// LCD 화면을 마우스로 누르고 있으면 그 자리 (화면 픽셀) = 터치. 누르기 시작한 곳이 화면 안일 때만
/// (단추를 누른 채 화면으로 끌어와도 터치가 아니다). 누른 채 화면 밖으로 나가면 가장자리로 자른다.
pub fn touch_at(ui: &egui::Ui, resp: &egui::Response, scr: Rect, px: f32) -> Option<(i32, i32)> {
    if !resp.is_pointer_button_down_on() {
        return None;
    }
    let (origin, p) = ui.input(|i| (i.pointer.press_origin(), i.pointer.interact_pos()));
    if !scr.contains(origin?) {
        return None;
    }
    let u = (p? - scr.min) / px;
    Some((u.x.floor() as i32, u.y.floor() as i32))
}

/// 화면 위에서는 십자 모양 (누르면 터치).
pub fn touch_cursor(ui: &egui::Ui, resp: &egui::Response, scr: Rect) {
    if resp.hover_pos().is_some_and(|p| scr.contains(p)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
}

pub fn show(
    ui: &mut egui::Ui,
    screen: TextureId,
    px: f32,
    held: Buttons,
    shake: Vec2,
) -> (Buttons, Option<(i32, i32)>, Rect) {
    let (outer, resp) = ui.allocate_exact_size(Vec2::new(BODY_W, BODY_H) * px, egui::Sense::drag());
    let o = outer.min + shake * px;
    let at = |p: Pos2| o + p.to_vec2() * px;
    let rect = |r: Rect| Rect::from_min_max(at(r.min), at(r.max));
    let r = |v: f32| CornerRadius::same((v * px).round().clamp(0.0, 255.0) as u8);

    // 마우스: 누르고 있는 동안, 그 자리의 버튼
    let mut mouse = Buttons::default();
    if resp.is_pointer_button_down_on() {
        if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
            let u = ((p - o) / px).to_pos2();
            if let Some(b) = hit(u) {
                mouse.set(b, true);
            }
        }
    }
    let down = held | mouse;

    let painter = ui.painter_at(outer.expand(8.0 * px));
    let body = Rect::from_min_size(o, Vec2::new(BODY_W, BODY_H) * px);
    painter.rect(body, r(BODY_R), BODY, Stroke::new(px.max(1.0), BODY_EDGE), egui::StrokeKind::Inside);
    painter.rect_filled(rect(BEZEL), r(BEZEL_R), BEZEL_COL);
    let scr = Rect::from_min_size(snap(ui, at(SCREEN_AT)), Vec2::new(400.0, 300.0) * px);
    painter.image(screen, scr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    let touch = touch_at(ui, &resp, scr, px);
    touch_cursor(ui, &resp, scr);

    // D-pad: 십자 바탕 + 눌린 팔만 어둡게 + 화살표
    let arm = |b: Btn| -> Rect {
        let (c, a, h) = (DPAD_C, DPAD_ARM, DPAD_HALF);
        match b {
            Btn::Up => Rect::from_min_max(Pos2::new(c.x - h, c.y - a), Pos2::new(c.x + h, c.y - h)),
            Btn::Down => Rect::from_min_max(Pos2::new(c.x - h, c.y + h), Pos2::new(c.x + h, c.y + a)),
            Btn::Left => Rect::from_min_max(Pos2::new(c.x - a, c.y - h), Pos2::new(c.x - h, c.y + h)),
            _ => Rect::from_min_max(Pos2::new(c.x + h, c.y - h), Pos2::new(c.x + a, c.y + h)),
        }
    };
    let (c, a, h) = (DPAD_C, DPAD_ARM, DPAD_HALF);
    painter.rect_filled(
        rect(Rect::from_min_max(Pos2::new(c.x - h, c.y - a), Pos2::new(c.x + h, c.y + a))),
        r(3.0),
        KEY,
    );
    painter.rect_filled(
        rect(Rect::from_min_max(Pos2::new(c.x - a, c.y - h), Pos2::new(c.x + a, c.y + h))),
        r(3.0),
        KEY,
    );
    for (b, dir) in [(Btn::Up, Vec2::UP), (Btn::Down, Vec2::DOWN), (Btn::Left, Vec2::LEFT), (Btn::Right, Vec2::RIGHT)] {
        let ar = arm(b);
        if down.get(b) {
            painter.rect_filled(rect(ar), r(2.0), KEY_DOWN);
        }
        // 팔 끝 쪽에 작은 세모
        let tip = DPAD_C + dir * (a - 12.0);
        let side = Vec2::new(-dir.y, dir.x) * 6.0;
        let base = tip - dir * 9.0;
        let col = if down.get(b) { LABEL_DOWN } else { LABEL };
        painter.add(egui::Shape::convex_polygon(vec![at(tip), at(base + side), at(base - side)], col, Stroke::NONE));
    }

    // D-pad 가운데 오목한 점
    painter.circle_filled(at(DPAD_C), 5.0 * px, KEY_DOWN);

    // SELECT · START: 작은 알약 모양
    let font = |s: f32| FontId::new(s * px, FontFamily::Proportional);
    for (b, cen, name) in [(Btn::Select, SELECT_C, "SELECT"), (Btn::Start, START_C, "START")] {
        let pr = rect(Rect::from_center_size(cen, PILL));
        let d = down.get(b);
        painter.rect_filled(pr, r(PILL.y / 2.0), if d { PILL_DOWN } else { PILL_COL });
        // 단추가 작아서 이름은 본체에 인쇄한 것처럼 아래에
        painter.text(at(cen + Vec2::new(0.0, PILL.y / 2.0 + 3.0)), egui::Align2::CENTER_TOP, name, font(8.0), PRINT);
    }

    // B · A: 둥근 단추
    for (b, cen, name) in [(Btn::B, B_C, "B"), (Btn::A, A_C, "A")] {
        let d = down.get(b);
        painter.circle_filled(at(cen), AB_R * px, if d { AB_DOWN } else { AB });
        painter.text(at(cen), egui::Align2::CENTER_CENTER, name, font(15.0), if d { LABEL_DOWN } else { LABEL });
    }

    if hit(((ui.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::ZERO) - o) / px).to_pos2()).is_some() && resp.hovered()
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    (mouse, touch, scr)
}

/// 본체 좌표(LCD 픽셀 단위) `u` 에 있는 버튼. 누르기 쉽게 그린 모양보다 조금 넓게 잡는다.
fn hit(u: Pos2) -> Option<Btn> {
    let d = u - DPAD_C;
    if d.x.abs() <= DPAD_ARM + 4.0 && d.y.abs() <= DPAD_ARM + 4.0 && (d.x.abs() > 4.0 || d.y.abs() > 4.0) {
        // 가운데 대각선으로 네 쪽을 나눈다 (팔 사이 빈 곳도 가까운 쪽으로)
        return Some(if d.x.abs() > d.y.abs() {
            if d.x < 0.0 {
                Btn::Left
            } else {
                Btn::Right
            }
        } else if d.y < 0.0 {
            Btn::Up
        } else {
            Btn::Down
        });
    }
    for (b, c) in [(Btn::Select, SELECT_C), (Btn::Start, START_C)] {
        if Rect::from_center_size(c, PILL + Vec2::splat(6.0)).contains(u) {
            return Some(b);
        }
    }
    for (b, c) in [(Btn::B, B_C), (Btn::A, A_C)] {
        if (u - c).length() <= AB_R + 4.0 {
            return Some(b);
        }
    }
    None
}

/// 이름 목록("a,left")으로 버튼 묶음을 만든다 (개발용 캡처 `MONO42_SCREENSHOT_HOLD`).
pub fn parse(names: &str) -> Buttons {
    let mut k = Buttons::default();
    for n in names.split(',').map(str::trim) {
        if let Some(i) = BTN_NAMES.iter().position(|x| x.eq_ignore_ascii_case(n)) {
            k.set(BTN_ALL[i], true);
        }
    }
    k
}

/// 키보드로 누른 버튼: 화살표, X = A, Z = B, Enter = START, Shift = SELECT. (게임패드는 `gamepad.rs`.)
/// 편집기 등 글자 입력칸이 키보드를 쓰는 중이면 아무것도 누르지 않은 것으로 본다.
pub fn keyboard(ctx: &egui::Context) -> Buttons {
    let mut k = Buttons::default();
    if ctx.egui_wants_keyboard_input() {
        return k;
    }
    ctx.input(|i| {
        for (b, key) in [
            (Btn::Up, egui::Key::ArrowUp),
            (Btn::Down, egui::Key::ArrowDown),
            (Btn::Left, egui::Key::ArrowLeft),
            (Btn::Right, egui::Key::ArrowRight),
            (Btn::A, egui::Key::X),
            (Btn::B, egui::Key::Z),
            (Btn::Start, egui::Key::Enter),
        ] {
            k.set(b, i.key_down(key));
        }
        k.set(Btn::Select, i.modifiers.shift);
    });
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_each_button_center() {
        assert_eq!(hit(DPAD_C + Vec2::new(0.0, -30.0)), Some(Btn::Up));
        assert_eq!(hit(DPAD_C + Vec2::new(0.0, 30.0)), Some(Btn::Down));
        assert_eq!(hit(DPAD_C + Vec2::new(-30.0, 0.0)), Some(Btn::Left));
        assert_eq!(hit(DPAD_C + Vec2::new(30.0, 0.0)), Some(Btn::Right));
        assert_eq!(hit(SELECT_C), Some(Btn::Select));
        assert_eq!(hit(START_C), Some(Btn::Start));
        assert_eq!(hit(A_C), Some(Btn::A));
        assert_eq!(hit(B_C), Some(Btn::B));
        assert_eq!(hit(Pos2::new(200.0, 150.0)), None); // 화면 위
    }
}
