//! 게임패드 (Xbox 패드 등) 를 시뮬레이터 버튼으로, 그리고 그 설정 창 (Run > Gamepad…).
//!
//! - 패드 찾기: `gilrs` (macOS · Windows · Linux, 꽂고 뽑기 감지). 흔한 패드는 SDL 매핑으로 표준 배치(Xbox 이름:
//!   아래 단추 = A …) 가 된다. 매핑이 없는 패드는 단추가 원시 코드(`#번호`)로 들어온다.
//!   macOS 의 Xbox · PlayStation · Switch 패드는 HID 로 버튼이 안 들어와서 GameController 프레임워크로 읽는다 (`gc`).
//! - 두 쪽 모두 매 프레임 패드 모습 [`Snap`] 으로 떠서 쓴다. 매핑 받기 = 지난 프레임과 비교해 새로 눌린 입력.
//! - 선택: 패드마다 Use 체크. 끈 패드는 시뮬레이터에 들어가지 않는다. 켠 패드는 모두 합친다.
//! - 매핑: 기기 버튼 8 개마다 패드 입력 여러 개 (단추 · 스틱 방향 · 원시 코드). 패드 종류(UUID)마다 따로 저장하고,
//!   고친 적 없으면 기본 배치 [`default_map`] 를 쓴다.
//! - 저장: 앱 설정 (eframe 저장소) 의 `gamepad` 키에 JSON 하나.

use std::collections::{HashMap, HashSet};

use eframe::egui;
use gilrs::{Axis, Button, Gilrs, MappingSource};

use crate::shell::{Btn, Buttons, BTN_ALL, BTN_COUNT, BTN_NAMES};
use crate::theme::{self, Tone};

/// 스틱을 이만큼 넘게 기울여야 방향 버튼이 눌린 것으로 본다.
const STICK: f32 = 0.5;
/// 매핑을 받을 때 축은 이만큼 넘게 기울여야 잡는다 (스틱이 살짝 흔들린 걸 잡지 않게).
const CAPTURE: f32 = 0.7;

/// 패드 입력 하나.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Btn(Button),
    /// 축과 방향 (+1 / -1). 스틱 Y 는 위가 +.
    Axis(Axis, i8),
    /// 매핑 없는 패드의 원시 단추 코드.
    Raw(u32),
    RawAxis(u32, i8),
}

/// 기기 버튼 순서(`BTN_ALL`)대로 패드 입력 목록.
pub type Map = [Vec<Input>; BTN_COUNT];

const BUTTONS: [Button; 19] = [
    Button::South,
    Button::East,
    Button::North,
    Button::West,
    Button::C,
    Button::Z,
    Button::LeftTrigger,
    Button::LeftTrigger2,
    Button::RightTrigger,
    Button::RightTrigger2,
    Button::Select,
    Button::Start,
    Button::Mode,
    Button::LeftThumb,
    Button::RightThumb,
    Button::DPadUp,
    Button::DPadDown,
    Button::DPadLeft,
    Button::DPadRight,
];
const AXES: [Axis; 8] = [
    Axis::LeftStickX,
    Axis::LeftStickY,
    Axis::LeftZ,
    Axis::RightStickX,
    Axis::RightStickY,
    Axis::RightZ,
    Axis::DPadX,
    Axis::DPadY,
];

/// 기본 배치 (Xbox 모양): D-pad · 왼쪽 스틱 = 방향, A · Y = A, B · X = B, Menu = START, View = SELECT.
pub fn default_map() -> Map {
    use Input::*;
    [
        vec![Btn(Button::DPadUp), Axis(gilrs::Axis::LeftStickY, 1)],
        vec![Btn(Button::DPadDown), Axis(gilrs::Axis::LeftStickY, -1)],
        vec![Btn(Button::DPadLeft), Axis(gilrs::Axis::LeftStickX, -1)],
        vec![Btn(Button::DPadRight), Axis(gilrs::Axis::LeftStickX, 1)],
        vec![Btn(Button::South), Btn(Button::North)],
        vec![Btn(Button::East), Btn(Button::West)],
        vec![Btn(Button::Start)],
        vec![Btn(Button::Select)],
    ]
}

impl Input {
    /// 창에 보이는 이름 (Xbox 단추 이름).
    pub fn label(self) -> String {
        let dir = |s: i8| if s > 0 { "+" } else { "−" };
        match self {
            Input::Btn(b) => match b {
                Button::South => "A".into(),
                Button::East => "B".into(),
                Button::West => "X".into(),
                Button::North => "Y".into(),
                Button::Start => "Menu".into(),
                Button::Select => "View".into(),
                Button::Mode => "Guide".into(),
                Button::LeftTrigger => "LB".into(),
                Button::RightTrigger => "RB".into(),
                Button::LeftTrigger2 => "LT".into(),
                Button::RightTrigger2 => "RT".into(),
                Button::LeftThumb => "LS".into(),
                Button::RightThumb => "RS".into(),
                Button::DPadUp => "D-pad ↑".into(),
                Button::DPadDown => "D-pad ↓".into(),
                Button::DPadLeft => "D-pad ←".into(),
                Button::DPadRight => "D-pad →".into(),
                other => format!("{other:?}"),
            },
            Input::Axis(a, s) => match a {
                Axis::LeftStickX => format!("L stick {}", if s > 0 { "→" } else { "←" }),
                Axis::LeftStickY => format!("L stick {}", if s > 0 { "↑" } else { "↓" }),
                Axis::RightStickX => format!("R stick {}", if s > 0 { "→" } else { "←" }),
                Axis::RightStickY => format!("R stick {}", if s > 0 { "↑" } else { "↓" }),
                Axis::LeftZ => format!("LT axis {}", dir(s)),
                Axis::RightZ => format!("RT axis {}", dir(s)),
                other => format!("{other:?} {}", dir(s)),
            },
            Input::Raw(c) => format!("#{c}"),
            Input::RawAxis(c, s) => format!("axis #{c} {}", dir(s)),
        }
    }

    /// 저장 글: `btn:South` · `axis:LeftStickX:-` · `raw:123` · `rawaxis:123:+`.
    fn encode(self) -> String {
        let sg = |s: i8| if s > 0 { '+' } else { '-' };
        match self {
            Input::Btn(b) => format!("btn:{b:?}"),
            Input::Axis(a, s) => format!("axis:{a:?}:{}", sg(s)),
            Input::Raw(c) => format!("raw:{c}"),
            Input::RawAxis(c, s) => format!("rawaxis:{c}:{}", sg(s)),
        }
    }

    fn decode(s: &str) -> Option<Self> {
        let mut it = s.split(':');
        let (kind, a, b) = (it.next()?, it.next()?, it.next());
        let sign = || match b? {
            "+" => Some(1),
            "-" => Some(-1),
            _ => None,
        };
        match kind {
            "btn" => BUTTONS.into_iter().find(|x| format!("{x:?}") == a).map(Input::Btn),
            "axis" => Some(Input::Axis(AXES.into_iter().find(|x| format!("{x:?}") == a)?, sign()?)),
            "raw" => a.parse().ok().map(Input::Raw),
            "rawaxis" => Some(Input::RawAxis(a.parse().ok()?, sign()?)),
            _ => None,
        }
    }
}

/// 한 프레임의 패드 모습. gilrs · macOS GameController 둘 다 이것으로 맞춘다.
#[derive(Debug, Clone, Default)]
struct Snap {
    /// 이번 실행에서 이 패드를 가리키는 키 (창에서 고르기 · 매핑 받기).
    key: String,
    /// 설정 키 (패드 종류마다 하나).
    uuid: String,
    name: String,
    source: &'static str,
    /// 눌린 표준 단추.
    btns: Vec<Button>,
    /// 표준 축 값 (-1 ~ 1, 스틱 Y 는 위가 +).
    axes: Vec<(Axis, f32)>,
    /// 눌린 원시 단추 코드 · 원시 축 값 (gilrs 만).
    raw: Vec<u32>,
    raw_axes: Vec<(u32, f32)>,
}

impl Snap {
    fn axis(&self, a: Axis) -> f32 {
        self.axes.iter().find(|x| x.0 == a).map_or(0.0, |x| x.1)
    }

    fn raw_axis(&self, c: u32) -> f32 {
        self.raw_axes.iter().find(|x| x.0 == c).map_or(0.0, |x| x.1)
    }

    fn on(&self, i: Input) -> bool {
        match i {
            Input::Btn(b) => self.btns.contains(&b),
            Input::Axis(a, s) => self.axis(a) * s as f32 > STICK,
            Input::Raw(c) => self.raw.contains(&c),
            Input::RawAxis(c, s) => self.raw_axis(c) * s as f32 > STICK,
        }
    }

    fn active(&self) -> bool {
        !self.btns.is_empty()
            || !self.raw.is_empty()
            || self.axes.iter().any(|x| x.1.abs() > STICK)
            || self.raw_axes.iter().any(|x| x.1.abs() > STICK)
    }

    /// 지난 프레임(`prev`)에는 없고 이번에 새로 눌린 입력 (매핑 받기). 표준 단추 → 표준 축 → 원시 순서로 고른다
    /// (매핑된 패드는 같은 단추가 표준 · 원시로 함께 들어오므로).
    fn pressed_since(&self, prev: &Snap) -> Option<Input> {
        let sign = |v: f32| if v > 0.0 { 1 } else { -1 };
        let crossed = |v: f32, p: f32| v.abs() > CAPTURE && !(p.abs() > CAPTURE && sign(p) == sign(v));
        if let Some(&b) = self.btns.iter().find(|b| !prev.btns.contains(b)) {
            return Some(Input::Btn(b));
        }
        if let Some(&(a, v)) = self.axes.iter().find(|(a, v)| crossed(*v, prev.axis(*a))) {
            return Some(Input::Axis(a, sign(v)));
        }
        if let Some(&c) = self.raw.iter().find(|c| !prev.raw.contains(c)) {
            return Some(Input::Raw(c));
        }
        self.raw_axes.iter().find(|(c, v)| crossed(*v, prev.raw_axis(*c))).map(|&(c, v)| Input::RawAxis(c, sign(v)))
    }
}

/// gilrs 가 찾은 패드들.
fn gilrs_snaps(g: &Gilrs, out: &mut Vec<Snap>) {
    for (id, pad) in g.gamepads() {
        let uuid = pad.uuid();
        // macOS 에서 Xbox · PlayStation · Switch 패드는 HID 로는 버튼이 안 들어온다 (드라이버가 표준 단추 대신
        // 제조사 전용 값 하나로 보낸다) → GameController 쪽에서 읽으니 여기서는 뺀다
        if cfg!(target_os = "macos") && GC_VENDORS.contains(&u16::from_le_bytes([uuid[4], uuid[5]])) {
            continue;
        }
        let st = pad.state();
        out.push(Snap {
            key: format!("g{id}"),
            uuid: uuid.iter().map(|b| format!("{b:02x}")).collect(),
            name: pad.name().to_string(),
            source: match pad.mapping_source() {
                MappingSource::SdlMappings => "SDL mapping",
                MappingSource::Driver => "driver",
                MappingSource::None => "no mapping",
            },
            btns: BUTTONS.into_iter().filter(|b| pad.is_pressed(*b)).collect(),
            axes: AXES.into_iter().map(|a| (a, pad.value(a))).collect(),
            raw: st.buttons().filter(|(_, d)| d.is_pressed()).map(|(c, _)| c.into_u32()).collect(),
            raw_axes: st.axes().map(|(c, d)| (c.into_u32(), d.value())).collect(),
        });
    }
}

/// macOS 에서 GameController 가 맡는 패드 제조사 (USB vendor id): Microsoft · Sony · Nintendo.
const GC_VENDORS: [u16; 3] = [0x045e, 0x054c, 0x057e];

/// macOS GameController 프레임워크로 읽는 패드 (Xbox · PlayStation · Switch Pro · MFi).
#[cfg(target_os = "macos")]
mod gc {
    use gilrs::{Axis, Button};
    use objc2_game_controller::{GCController, GCControllerButtonInput, GCDevice};

    use super::Snap;

    pub fn init() {
        // Studio 창이 앞에 없어도 패드를 읽는다 (키보드와 달리 다른 앱과 다툴 일이 적다)
        unsafe { GCController::setShouldMonitorBackgroundEvents(true) };
    }

    pub fn snaps(out: &mut Vec<Snap>) {
        let list = unsafe { GCController::controllers() };
        for c in list.iter() {
            let Some(g) = (unsafe { c.extendedGamepad() }) else { continue };
            let vendor = unsafe { c.vendorName() }.map_or("Controller".to_string(), |s| s.to_string());
            let cat = unsafe { c.productCategory() }.to_string();
            let name = if cat.is_empty() || cat == vendor { vendor.clone() } else { format!("{cat} ({vendor})") };
            let on = |b: &GCControllerButtonInput| unsafe { b.isPressed() };
            let mut btns = Vec::new();
            unsafe {
                let d = g.dpad();
                let opt = [
                    (Button::South, Some(g.buttonA())),
                    (Button::East, Some(g.buttonB())),
                    (Button::West, Some(g.buttonX())),
                    (Button::North, Some(g.buttonY())),
                    (Button::LeftTrigger, Some(g.leftShoulder())),
                    (Button::RightTrigger, Some(g.rightShoulder())),
                    (Button::LeftTrigger2, Some(g.leftTrigger())),
                    (Button::RightTrigger2, Some(g.rightTrigger())),
                    (Button::Start, Some(g.buttonMenu())),
                    (Button::Select, g.buttonOptions()),
                    (Button::Mode, g.buttonHome()),
                    (Button::LeftThumb, g.leftThumbstickButton()),
                    (Button::RightThumb, g.rightThumbstickButton()),
                    (Button::DPadUp, Some(d.up())),
                    (Button::DPadDown, Some(d.down())),
                    (Button::DPadLeft, Some(d.left())),
                    (Button::DPadRight, Some(d.right())),
                ];
                for (b, x) in opt {
                    if x.is_some_and(|x| on(&x)) {
                        btns.push(b);
                    }
                }
            }
            let axes = unsafe {
                let (l, r) = (g.leftThumbstick(), g.rightThumbstick());
                vec![
                    (Axis::LeftStickX, l.xAxis().value()),
                    (Axis::LeftStickY, l.yAxis().value()),
                    (Axis::RightStickX, r.xAxis().value()),
                    (Axis::RightStickY, r.yAxis().value()),
                    (Axis::LeftZ, g.leftTrigger().value()),
                    (Axis::RightZ, g.rightTrigger().value()),
                ]
            };
            out.push(Snap {
                key: format!("gc{:p}", objc2::rc::Retained::as_ptr(&c)),
                uuid: format!("gc:{vendor}:{cat}"),
                name,
                source: "GameController",
                btns,
                axes,
                ..Default::default()
            });
        }
    }
}

pub struct Pads {
    gilrs: Option<Gilrs>,
    /// 이번 프레임 · 지난 프레임의 패드들.
    snaps: Vec<Snap>,
    prev: Vec<Snap>,
    /// 끈 패드 (UUID).
    off: HashSet<String>,
    /// 고친 매핑 (UUID → 매핑). 없으면 기본 배치.
    maps: HashMap<String, Map>,
    /// 창.
    pub open: bool,
    place: bool,
    /// 창에서 고르고 있는 패드 (`Snap::key`).
    edit: Option<String>,
    /// 이 패드의 이 버튼에 붙일 입력을 기다리는 중.
    listen: Option<(String, usize)>,
}

impl Pads {
    /// `saved` = 지난번 저장한 설정 JSON.
    pub fn new(saved: Option<&str>) -> Self {
        let mut p = Self::empty();
        p.gilrs = match Gilrs::new() {
            Ok(g) => Some(g),
            // 이 OS 에서 지원하지 않으면 빈 것으로 돌지만 패드는 없다
            Err(gilrs::Error::NotImplemented(g)) => Some(g),
            Err(e) => {
                eprintln!("gamepad: {e}");
                None
            }
        };
        #[cfg(target_os = "macos")]
        gc::init();
        if let Some(v) = saved.and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()) {
            p.load(&v);
        }
        p
    }

    fn empty() -> Self {
        Self {
            gilrs: None,
            snaps: Vec::new(),
            prev: Vec::new(),
            off: HashSet::new(),
            maps: HashMap::new(),
            open: false,
            place: false,
            edit: None,
            listen: None,
        }
    }

    fn load(&mut self, v: &serde_json::Value) {
        if let Some(a) = v["off"].as_array() {
            self.off = a.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        }
        if let Some(m) = v["maps"].as_object() {
            for (uuid, mv) in m {
                let mut map: Map = Default::default();
                for (i, name) in BTN_NAMES.iter().enumerate() {
                    if let Some(a) = mv[*name].as_array() {
                        map[i] = a.iter().filter_map(|x| x.as_str().and_then(Input::decode)).collect();
                    }
                }
                self.maps.insert(uuid.clone(), map);
            }
        }
    }

    /// 저장할 설정 JSON.
    pub fn to_json(&self) -> String {
        let mut maps = serde_json::Map::new();
        for (uuid, map) in &self.maps {
            let mut m = serde_json::Map::new();
            for (i, name) in BTN_NAMES.iter().enumerate() {
                m.insert(name.to_string(), map[i].iter().map(|x| x.encode()).collect());
            }
            maps.insert(uuid.clone(), m.into());
        }
        let mut off: Vec<&String> = self.off.iter().collect();
        off.sort();
        serde_json::json!({ "off": off, "maps": maps }).to_string()
    }

    pub fn show_window(&mut self) {
        self.open = true;
        self.place = true;
    }

    fn map_of(&self, uuid: &str) -> Map {
        self.maps.get(uuid).cloned().unwrap_or_else(default_map)
    }

    /// 패드들을 다시 읽고 (매핑을 기다리는 중이면 새로 눌린 입력을 붙이고) 지금 눌린 버튼을 돌려준다. 매 화면마다 부른다.
    pub fn poll(&mut self) -> Buttons {
        let mut snaps = Vec::new();
        if let Some(g) = self.gilrs.as_mut() {
            // 이벤트를 비워야 gilrs 가 패드 상태를 고친다
            while g.next_event().is_some() {}
            gilrs_snaps(g, &mut snaps);
        }
        #[cfg(target_os = "macos")]
        gc::snaps(&mut snaps);
        self.prev = std::mem::replace(&mut self.snaps, snaps);

        if let Some((key, slot)) = self.listen.clone() {
            let prev = self.prev.iter().find(|s| s.key == key).cloned().unwrap_or_default();
            match self.snaps.iter().find(|s| s.key == key) {
                None => self.listen = None, // 뽑혔다
                Some(s) => {
                    if let Some(inp) = s.pressed_since(&prev) {
                        let map = self.maps.entry(s.uuid.clone()).or_insert_with(default_map);
                        if !map[slot].contains(&inp) {
                            map[slot].push(inp);
                        }
                        self.listen = None;
                    }
                }
            }
        }

        let mut k = Buttons::default();
        for s in self.snaps.iter().filter(|s| !self.off.contains(&s.uuid)) {
            for (i, ins) in self.map_of(&s.uuid).iter().enumerate() {
                if ins.iter().any(|x| s.on(*x)) {
                    k.set(BTN_ALL[i], true);
                }
            }
        }
        k
    }

    /// 켠 패드 이름들 (STATS 표시용).
    pub fn names(&self) -> Vec<String> {
        self.snaps.iter().filter(|s| !self.off.contains(&s.uuid)).map(|s| s.name.clone()).collect()
    }

    /// 설정 창 (Run > Gamepad…).
    pub fn window_ui(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        // 패드 입력을 바로 보여 주려면 계속 다시 그려야 한다 (패드는 egui 입력이 아니라 깨우지 않는다)
        ctx.request_repaint_after(std::time::Duration::from_millis(16));

        if !self.snaps.iter().any(|s| Some(&s.key) == self.edit.as_ref()) {
            self.edit = self.snaps.first().map(|s| s.key.clone());
        }
        if self.listen.as_ref().is_some_and(|(k, _)| Some(k) != self.edit.as_ref()) {
            self.listen = None;
        }
        let edit = self.snaps.iter().find(|s| Some(&s.key) == self.edit.as_ref()).cloned();
        let custom = edit.as_ref().is_some_and(|s| self.maps.contains_key(&s.uuid));
        let map = edit.as_ref().map_or_else(default_map, |s| self.map_of(&s.uuid));

        enum Act {
            Use(String, bool),
            Edit(String),
            Remove(usize, usize),
            Listen(usize),
            Cancel,
            Swap,
            Reset,
        }
        let mut acts = Vec::new();
        let listen = self.listen.as_ref().map(|(_, s)| *s);
        let mut open = self.open;
        let snaps = &self.snaps;
        let off = &self.off;
        theme::window_middle(ctx, "Gamepad", &mut open, [560.0, 480.0], self.place, [true, false], |ui| {
            ui.label(theme::text(
                ui,
                "USB · Bluetooth 로 연결하면 바로 나타난다. 켠 패드는 모두 시뮬레이터 버튼으로 들어간다.",
                Tone::Dim,
            ));
            ui.add_space(6.0);
            theme::head(ui, "PADS");
            if snaps.is_empty() {
                ui.label(theme::text(ui, "No gamepad connected", Tone::Dim));
            }
            egui::Grid::new("pads").num_columns(3).show(ui, |ui| {
                for s in snaps {
                    let mut on = !off.contains(&s.uuid);
                    if ui.checkbox(&mut on, "Use").changed() {
                        acts.push(Act::Use(s.uuid.clone(), on));
                    }
                    let sel = Some(&s.key) == edit.as_ref().map(|e| &e.key);
                    if ui.selectable_label(sel, &s.name).on_hover_text(format!("ID {}", s.uuid)).clicked() {
                        acts.push(Act::Edit(s.key.clone()));
                    }
                    ui.horizontal(|ui| {
                        theme::dot(ui, s.active(), Tone::Ok);
                        ui.label(theme::text(ui, s.source, Tone::Dim));
                    });
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            let title = match &edit {
                Some(s) => format!("MAPPING — {}{}", s.name, if custom { "" } else { "  (default)" }),
                None => "MAPPING".to_string(),
            };
            theme::head(ui, &title);
            ui.add_enabled_ui(edit.is_some(), |ui| {
                egui::Grid::new("pad_map").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                    for (i, name) in BTN_NAMES.iter().enumerate() {
                        theme::field(ui, name);
                        ui.horizontal_wrapped(|ui| {
                            for (j, inp) in map[i].iter().enumerate() {
                                let on = edit.as_ref().is_some_and(|s| s.on(*inp));
                                let label =
                                    theme::text(ui, format!("{}  ×", inp.label()), if on { Tone::Ok } else { Tone::Normal });
                                if ui.button(label).on_hover_text("눌러서 지운다").clicked() {
                                    acts.push(Act::Remove(i, j));
                                }
                            }
                            if listen == Some(i) {
                                ui.label(theme::text(ui, "Press a pad button…", Tone::Warn));
                                if ui.button("Cancel").clicked() {
                                    acts.push(Act::Cancel);
                                }
                            } else if ui.button("+").on_hover_text("누른 다음 패드 단추를 누르면 붙는다").clicked() {
                                acts.push(Act::Listen(i));
                            }
                        });
                        ui.end_row();
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Swap A/B").on_hover_text("Nintendo 배치처럼 A · B 자리가 반대인 패드").clicked() {
                        acts.push(Act::Swap);
                    }
                    if ui.add_enabled(custom, egui::Button::new("Reset to default")).clicked() {
                        acts.push(Act::Reset);
                    }
                });
            });
        });
        self.place = false;
        self.open = open;
        if !open {
            self.listen = None;
        }

        let uuid = edit.map(|s| s.uuid);
        for a in acts {
            match a {
                Act::Use(u, on) => {
                    if on {
                        self.off.remove(&u);
                    } else {
                        self.off.insert(u);
                    }
                }
                Act::Edit(k) => {
                    self.edit = Some(k);
                    self.listen = None;
                }
                Act::Listen(slot) => self.listen = self.edit.clone().map(|k| (k, slot)),
                Act::Cancel => self.listen = None,
                Act::Remove(i, j) => {
                    if let Some(u) = &uuid {
                        let m = self.maps.entry(u.clone()).or_insert_with(default_map);
                        if j < m[i].len() {
                            m[i].remove(j);
                        }
                    }
                }
                Act::Swap => {
                    if let Some(u) = &uuid {
                        self.maps.entry(u.clone()).or_insert_with(default_map).swap(Btn::A as usize, Btn::B as usize);
                    }
                }
                Act::Reset => {
                    if let Some(u) = &uuid {
                        self.maps.remove(u);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_encode_roundtrip() {
        for x in [
            Input::Btn(Button::South),
            Input::Btn(Button::DPadLeft),
            Input::Axis(Axis::LeftStickY, -1),
            Input::Axis(Axis::RightZ, 1),
            Input::Raw(65_538),
            Input::RawAxis(7, -1),
        ] {
            assert_eq!(Input::decode(&x.encode()), Some(x));
        }
        assert_eq!(Input::decode("btn:Nope"), None);
    }

    #[test]
    fn config_roundtrip() {
        let mut p = Pads::empty();
        p.off.insert("ab".into());
        let mut m = default_map();
        m.swap(Btn::A as usize, Btn::B as usize);
        p.maps.insert("cd".into(), m.clone());
        let q = Pads::new(Some(&p.to_json()));
        assert!(q.off.contains("ab"));
        assert_eq!(q.maps.get("cd"), Some(&m));
    }

    #[test]
    fn capture_new_press() {
        let prev = Snap { axes: vec![(Axis::LeftStickX, 0.8)], ..Default::default() };
        // 이미 기울어 있던 축은 잡지 않고, 새로 누른 단추를 잡는다
        let now = Snap { btns: vec![Button::East], axes: vec![(Axis::LeftStickX, 0.9)], raw: vec![5], ..Default::default() };
        assert_eq!(now.pressed_since(&prev), Some(Input::Btn(Button::East)));
        let now = Snap { axes: vec![(Axis::LeftStickX, -0.9)], ..Default::default() };
        assert_eq!(now.pressed_since(&prev), Some(Input::Axis(Axis::LeftStickX, -1)));
        let now = Snap { raw: vec![5], ..Default::default() };
        assert_eq!(now.pressed_since(&Snap::default()), Some(Input::Raw(5)));
        assert_eq!(prev.pressed_since(&prev), None);
    }
}
