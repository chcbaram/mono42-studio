//! Device ▸ New board setup… 창: 빈 보드를 부트로더부터 차례로 준비하고 점검한다 (setup.rs, docs/14-device-update.md 「새 보드 세팅」).

use crate::device::{self, Msg};
use crate::release::{self, Release};
use crate::setup::{self, Factory, Found, Out, Plan, State, Step};
use crate::theme::{self, Tone};
use crate::update_ui::side_button;
use eframe::egui;
use mono42_proto as p;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 릴리스에서 받아 검사한 것.
struct Files {
    rel: Release,
    /// UF2 그대로 · 편 이미지 · 판
    boot: (Vec<u8>, Vec<u8>, String),
    app: (Vec<u8>, String, u32),
    fonts: (Vec<u8>, u32),
    module: (Vec<u8>, String),
}

fn fetch() -> Result<Files, String> {
    let rel = release::latest()?;
    let load = |kind: &str| -> Result<Vec<u8>, String> {
        let f = rel.file(kind).ok_or(format!("릴리스에 {kind} 이 없다"))?;
        let path = release::get(&rel, f)?;
        std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
    };
    let boot = load("boot")?;
    let (image, ver) = p::boot_uf2(&boot)?;
    let app = load("firmware")?;
    let tag = p::AppTag::parse(&app)?;
    let fonts = load("fonts")?;
    let crc = p::AssetHead::parse(&fonts)?.crc;
    let module = load("module")?;
    let mver = p::rf_image_version(&module)?;
    Ok(Files { boot: (boot, image, ver), app: (app, tag.version, tag.crc), fonts: (fonts, crc), module: (module, mver), rel })
}

/// 보드를 살펴본 것.
enum Seen {
    Found(Found),
    State(Result<State, String>),
}

#[derive(Clone, PartialEq)]
enum Mark {
    None,
    Run,
    Ok(String),
    Fail(String),
}

pub struct SetupDlg {
    files: Option<Files>,
    files_rx: Option<Receiver<Result<Files, String>>>,
    files_err: Option<String>,
    /// 살펴보는 스레드가 견줄 부트로더 이미지
    boot_ref: Arc<Mutex<Option<Vec<u8>>>>,
    /// 다시 읽으라고 (새로 켰을 때처럼)
    again: Arc<AtomicBool>,
    seen_rx: Receiver<Seen>,
    found: Found,
    state: Option<Result<State, String>>,
    /// 보드 · 파일이 갖춰지면 필요한 단계만 체크한다 (한 번)
    pick: bool,
    on: [bool; 6],
    mark: [Mark; 6],
    model: String,
    rev: String,
    serial: String,
    unlock: bool,
    locked: bool,
    rx: Option<Receiver<Out>>,
    done: Arc<Mutex<Option<Result<String, String>>>>,
    result: Option<Result<String, String>>,
    progress: (f32, String),
    log: Vec<String>,
    dev_x: f32,
    place: bool,
}

impl SetupDlg {
    pub fn new(ctx: &egui::Context) -> Self {
        let (boot_ref, again) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        let mut d = SetupDlg {
            files: None,
            files_rx: None,
            files_err: None,
            seen_rx: watch(ctx, boot_ref.clone(), again.clone()),
            boot_ref,
            again,
            found: Found::None,
            state: None,
            pick: true,
            on: [true; 6],
            mark: std::array::from_fn(|_| Mark::None),
            model: "1".into(),
            rev: "1".into(),
            serial: String::new(),
            unlock: false,
            locked: false,
            rx: None,
            done: Default::default(),
            result: None,
            progress: (0.0, String::new()),
            log: Vec::new(),
            dev_x: 0.0,
            place: true,
        };
        d.load(ctx);
        d
    }

    fn load(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.files_rx = Some(rx);
        self.files_err = None;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch());
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        if let Some(r) = self.files_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.files_rx = None;
            match r {
                Ok(f) => {
                    *self.boot_ref.lock().unwrap() = Some(f.boot.1.clone());
                    self.files = Some(f);
                    self.again.store(true, Ordering::Relaxed);
                    self.pick = true;
                }
                Err(e) => self.files_err = Some(e),
            }
        }
        while let Some(o) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match o {
                Out::Run(s) => self.mark[s as usize] = Mark::Run,
                Out::Step(s, Ok(t)) => {
                    self.mark[s as usize] = Mark::Ok(t);
                    self.on[s as usize] = false; // 멈춰도 다시 하면 남은 것부터
                }
                Out::Step(s, Err(e)) => self.mark[s as usize] = Mark::Fail(e),
                Out::Dev(Msg::Log(s)) => self.log.push(s),
                Out::Dev(Msg::Progress(f, s)) => self.progress = (f, s),
                Out::Dev(Msg::ModuleLocked) => self.locked = true,
                Out::Dev(_) => {}
            }
        }
        if self.rx.is_some() {
            if let Some(r) = self.done.lock().unwrap().take() {
                self.rx = None;
                self.result = Some(r);
                self.again.store(true, Ordering::Relaxed);
            }
        }
        while let Ok(s) = self.seen_rx.try_recv() {
            match s {
                Seen::Found(f) => {
                    // 다른 보드가 꽂혔으면 처음부터
                    if self.rx.is_none() && matches!((&f, &self.found), (Found::Port(a), Found::Port(b)) if a.serial != b.serial) || matches!(f, Found::None) && self.rx.is_none() {
                        self.pick = true;
                        self.result = None;
                        self.mark = std::array::from_fn(|_| Mark::None);
                        self.on = [true; 6];
                    }
                    self.found = f;
                    self.state = None;
                }
                Seen::State(r) => self.state = Some(r),
            }
        }
        if self.pick && self.rx.is_none() {
            self.pick_steps();
        }
    }

    /// 필요한 단계만 체크한다. 모르는 것은 켜 둔다 (같으면 쓰지 않는다).
    fn pick_steps(&mut self) {
        let Some(f) = &self.files else { return };
        match (&self.found, &self.state) {
            (Found::Drive(_), _) => self.on = [true; 6],
            (_, Some(Ok(s))) => {
                let v = &s.board.version;
                self.on = [
                    s.boot_same == Some(false),
                    !(v.img_type != 0 && v.version == f.app.1 && v.fw_crc == f.app.2),
                    s.board.asset_crc != Some(f.fonts.1),
                    s.info.as_ref().is_none_or(|i| i.hw_rev_src != 3),
                    s.board.module.as_ref().is_none_or(|m| m.state != p::RfInfo::READY || m.version != f.module.1),
                    true,
                ];
                if let Some(i) = s.info.as_ref().filter(|i| i.hw_rev_src == 3) {
                    (self.model, self.rev, self.serial) = (i.model_id.to_string(), i.hw_rev.to_string(), i.serial.clone());
                }
            }
            _ => return,
        }
        self.pick = false;
    }

    /// 공장 설정 칸 → 값 (틀리면 까닭).
    fn factory(&self) -> Result<Factory, String> {
        let model = self.model.trim().parse().map_err(|_| "모델 번호는 숫자로")?;
        let rev = self.rev.trim().parse().map_err(|_| "기판 판은 숫자로 (0 ~ 255)")?;
        let serial = self.serial.trim().to_string();
        p::factory_record(model, rev, &serial, 0)?;
        // 있는 기록을 보고도 체크했으면 바꾸려는 것이다
        let replace = matches!(&self.state, Some(Ok(s)) if s.info.as_ref().is_some_and(|i| i.hw_rev_src == 3));
        Ok(Factory { model, rev, serial, replace })
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some(f) = &self.files else { return };
        let on = |s: Step| self.on[s as usize];
        let plan = Plan {
            boot: on(Step::Boot).then(|| f.boot.0.clone()),
            app: on(Step::Firmware).then(|| f.app.0.clone()),
            fonts: on(Step::Fonts).then(|| f.fonts.0.clone()),
            factory: on(Step::Factory).then(|| self.factory().ok()).flatten(),
            module: on(Step::Module).then(|| f.module.0.clone()),
            unlock: self.unlock,
            parts: on(Step::Parts),
        };
        for s in Step::ALL {
            if self.on[s as usize] {
                self.mark[s as usize] = Mark::None;
            }
        }
        self.result = None;
        self.log.clear();
        self.progress = (0.0, String::new());
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let (done, ctx) = (self.done.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = setup::run(&plan, &|o| {
                let _ = tx.send(o);
                ctx.request_repaint();
            });
            *done.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    /// 창을 그린다. 닫으면 false.
    pub fn ui(&mut self, ctx: &egui::Context) -> bool {
        self.poll();
        let (mut open, mut close) = (true, false);
        let busy = self.rx.is_some();
        theme::window_centered(ctx, "New board setup", &mut open, [470.0, 380.0], self.place, [false, false], |ui| {
            ui.set_width(450.0);
            self.device_row(ui, busy);
            self.source_row(ui, busy);
            ui.add_space(8.0);
            self.table(ui, busy);
            if self.on[Step::Factory as usize] || self.mark[Step::Factory as usize] == Mark::Run {
                self.factory_row(ui, busy);
            }
            if self.locked {
                ui.add_space(4.0);
                ui.add_enabled(!busy, egui::Checkbox::new(&mut self.unlock, "Erase the whole wireless module first (protected)"))
                    .on_hover_text("보호가 걸린 모듈은 전체를 지워야 구울 수 있다. 모듈에 저장된 등록도 사라진다");
            }
            ui.add_space(10.0);
            let fac = if self.on[Step::Factory as usize] { self.factory().err() } else { None };
            let seen = matches!(self.found, Found::Drive(_) | Found::Port(_));
            let can = !busy && seen && self.files.is_some() && self.on.iter().any(|x| *x) && fac.is_none();
            ui.horizontal(|ui| {
                if ui.add_enabled(can, egui::Button::new("Start")).on_hover_text("체크한 단계를 위에서부터 차례로 한다").clicked() {
                    self.start(ctx);
                }
                if ui.add_enabled(!busy, egui::Button::new("Close")).clicked() {
                    close = true;
                }
            });
            ui.add_space(6.0);
            if busy {
                ui.add(egui::ProgressBar::new(self.progress.0).text(self.progress.1.clone()));
            }
            if let Some(e) = fac.filter(|_| !busy) {
                ui.label(theme::text(ui, e, Tone::Warn));
            }
            match &self.result {
                Some(Ok(s)) => ui.label(theme::text(ui, s, Tone::Ok)),
                Some(Err(e)) => ui.label(theme::text(ui, e, Tone::Err)),
                None => ui.label(""),
            };
            egui::CollapsingHeader::new(theme::text(ui, "DETAILS", Tone::Dim)).id_salt("setup_more").default_open(false).show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(160.0).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| {
                    for l in &self.log {
                        ui.label(theme::text(ui, l, Tone::Dim));
                    }
                });
            });
        });
        self.place = false;
        busy || (open && !close)
    }

    /// 줄 이름 뒤, 표의 ON DEVICE 칸에 맞춘다.
    fn row_head(&self, ui: &mut egui::Ui, name: &str) {
        let x = ui.label(theme::text(ui, name, Tone::Dim)).rect.right();
        ui.add_space((self.dev_x - x - ui.spacing().item_spacing.x).max(0.0));
    }

    fn device_row(&mut self, ui: &mut egui::Ui, busy: bool) {
        let mut hint = None;
        ui.horizontal(|ui| {
            self.row_head(ui, "DEVICE");
            let (on, tone, s) = match (&self.found, &self.state) {
                (Found::None, _) if busy => (false, Tone::Dim, "waiting…".into()),
                (Found::None, _) => {
                    hint = Some("USB 를 꽂는다. 빈 보드는 BOOT 를 누른 채 RESET 을 눌렀다 놓는다.");
                    (false, Tone::Dim, "not found".into())
                }
                (Found::Many, _) => {
                    hint = Some("RP2350 보드가 둘 넘게 보인다. 세팅할 것 하나만 꽂는다.");
                    (false, Tone::Err, "more than one board".into())
                }
                (Found::Drive(d), _) => (true, Tone::Ok, format!("[USB] RP2350 drive  {}", d.display())),
                (Found::Port(b), Some(Err(_))) => (true, Tone::Err, device::port_label(&b.data, "MONO42")),
                (Found::Port(b), _) => (true, Tone::Ok, device::port_label(&b.data, "MONO42")),
            };
            theme::dot(ui, on, tone);
            ui.label(s);
            if matches!(&self.found, Found::Port(b) if b.boot) {
                ui.label(theme::text(ui, "bootloader", Tone::Warn));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if side_button(ui, !busy, "Refresh").clicked() {
                    self.pick = true;
                    self.again.store(true, Ordering::Relaxed);
                }
            });
        });
        if let Some(Err(e)) = self.state.as_ref().filter(|_| !busy) {
            ui.label(theme::text(ui, e, Tone::Err));
        }
        if let Some(h) = hint {
            ui.label(theme::text(ui, h, Tone::Warn));
        }
    }

    fn source_row(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.horizontal(|ui| {
            self.row_head(ui, "SOURCE");
            ui.label("GitHub").on_hover_text("공개된 최신 릴리스 (chcbaram/mono42)");
            if let Some(f) = &self.files {
                ui.label(theme::text(ui, &f.rel.date, Tone::Dim)).on_hover_text(format!("릴리스 {}", f.rel.version));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let idle = self.files_rx.is_none();
                if side_button(ui, idle && !busy, if idle { "Reload" } else { "Loading…" }).clicked() {
                    self.load(ui.ctx());
                }
            });
        });
        if let Some(e) = &self.files_err {
            ui.label(theme::text(ui, e, Tone::Err));
        }
    }

    fn table(&mut self, ui: &mut egui::Ui, busy: bool) {
        let s = self.state.as_ref().and_then(|r| r.as_ref().ok());
        let f = self.files.as_ref();
        let dash = || "-".to_string();
        let b = s.map(|s| &s.board);
        let boot_ver = match (b, s.and_then(|s| s.boot_same), f) {
            (Some(b), _, _) if b.info.is_boot() => b.info.version.clone(),
            (_, Some(true), Some(f)) => f.boot.2.clone(),
            (_, Some(false), _) => "other".into(),
            _ => dash(),
        };
        // 공장 설정: 칸에는 일련번호 (없으면 모델 · 판), 가리키면 모두
        let rec = |m: &str, r: &str, s: &str| if s.is_empty() { format!("{m} · rev {r}") } else { s.to_string() };
        let tip = |m: &str, r: &str, s: &str| format!("model {m} · rev {r} · serial {}", if s.is_empty() { "-" } else { s });
        let fac = s.and_then(|s| s.info.as_ref()).filter(|i| i.hw_rev_src == 3);
        let fac_tip = [
            fac.map(|i| tip(&i.model_id.to_string(), &i.hw_rev.to_string(), &i.serial)).unwrap_or_default(),
            if self.on[Step::Factory as usize] { tip(self.model.trim(), self.rev.trim(), self.serial.trim()) } else { String::new() },
        ];
        let dev = [
            boot_ver,
            b.filter(|b| b.version.img_type != 0).map_or_else(dash, |b| b.version.version.clone()),
            b.and_then(|b| b.asset_crc).map_or_else(dash, |c| if c == 0 { "none".into() } else { format!("{c:08X}") }),
            s.and_then(|s| s.info.as_ref()).map_or_else(dash, |i| if i.hw_rev_src == 3 { rec(&i.model_id.to_string(), &i.hw_rev.to_string(), &i.serial) } else { "none".into() }),
            b.and_then(|b| b.module.as_ref()).map_or_else(dash, |m| if m.state == p::RfInfo::READY { m.version.clone() } else { "no answer".into() }),
            String::new(),
        ];
        let new = [
            f.map_or_else(dash, |f| f.boot.2.clone()),
            f.map_or_else(dash, |f| f.app.1.clone()),
            f.map_or_else(dash, |f| format!("{:08X}", f.fonts.1)),
            if self.on[Step::Factory as usize] { rec(self.model.trim(), self.rev.trim(), self.serial.trim()) } else { dash() },
            f.map_or_else(dash, |f| f.module.1.clone()),
            String::new(),
        ];
        let mut dev_x = self.dev_x;
        egui::Grid::new("setup_steps").num_columns(4).striped(true).spacing([16.0, 8.0]).show(ui, |ui| {
            theme::head(ui, "");
            dev_x = ui.cursor().left();
            for h in ["ON DEVICE", "NEW", ""] {
                theme::head(ui, h);
            }
            ui.end_row();
            for st in Step::ALL {
                let i = st as usize;
                ui.add_enabled(!busy, egui::Checkbox::new(&mut self.on[i], st.name()));
                for (k, t) in [&dev[i], &new[i]].into_iter().enumerate() {
                    if i == Step::Factory as usize && !fac_tip[k].is_empty() {
                        let short: String = if t.chars().count() > 11 { t.chars().take(10).chain(['…']).collect() } else { t.clone() };
                        ui.label(short).on_hover_text(&fac_tip[k]);
                    } else {
                        ui.label(t);
                    }
                }
                ui.horizontal(|ui| {
                    ui.set_min_width(ui.available_width()); // 줄 바탕이 창 끝까지
                    match &self.mark[i] {
                        Mark::None if dev[i] != "-" && !dev[i].is_empty() && i != Step::Factory as usize && f.is_some() => {
                            let same = dev[i] == new[i];
                            ui.label(theme::text(ui, if same { "same" } else { "update" }, if same { Tone::Dim } else { Tone::Warn }));
                        }
                        Mark::None => {}
                        Mark::Run => {
                            ui.label(theme::text(ui, "running…", Tone::Info));
                        }
                        Mark::Ok(t) => {
                            // 부트로더는 판을 돌려준다 — 표에는 짧게
                            ui.label(theme::text(ui, if i == 0 { "ok" } else { t }, Tone::Ok)).on_hover_text(t);
                        }
                        Mark::Fail(e) => {
                            ui.label(theme::text(ui, "failed", Tone::Err)).on_hover_text(e);
                        }
                    }
                });
                ui.end_row();
            }
        });
        if dev_x != self.dev_x {
            self.dev_x = dev_x;
            ui.ctx().request_repaint();
        }
    }

    fn factory_row(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.add_space(6.0);
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                let f = |ui: &mut egui::Ui, name: &str, v: &mut String, w: f32, tip: &str| {
                    ui.label(theme::text(ui, name, Tone::Dim));
                    ui.add(egui::TextEdit::singleline(v).desired_width(w)).on_hover_text(tip);
                };
                f(ui, "model", &mut self.model, 30.0, "모델 번호 (MONO42 = 1)");
                f(ui, "rev", &mut self.rev, 30.0, "기판 판 (V0.1 = 1)");
                f(ui, "serial", &mut self.serial, 180.0, "일련번호. 영문 · 숫자 · - _ . 으로 23 자까지, 비워도 된다");
            });
        });
    }
}

/// 보드가 꽂히고 빠지는 것을 지켜본다. 창이 닫히면 (받는 쪽이 없으면) 끝난다. 세팅하는 동안은 포트를 건드리지 않는다.
fn watch(ctx: &egui::Context, boot: Arc<Mutex<Option<Vec<u8>>>>, again: Arc<AtomicBool>) -> Receiver<Seen> {
    let (tx, rx) = channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let mut last: Option<Found> = None;
        loop {
            let now = setup::find();
            let force = again.load(Ordering::Relaxed);
            if last.as_ref() != Some(&now) {
                if tx.send(Seen::Found(now.clone())).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            let mut read = false;
            if let Found::Port(b) = &now {
                if force || last.as_ref() != Some(&now) {
                    if let Ok(_bus) = setup::BUS.try_lock() {
                        again.store(false, Ordering::Relaxed);
                        let img = boot.lock().unwrap().clone();
                        if tx.send(Seen::State(setup::read(&b.data, img.as_deref()))).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                        read = true;
                    }
                } else {
                    read = true;
                }
            } else {
                again.store(false, Ordering::Relaxed);
                read = true;
            }
            // 세팅 중이라 읽지 못했으면 다음에 다시
            last = read.then_some(now);
            std::thread::sleep(Duration::from_millis(700));
            // 닫힌 창을 알아채게 (바뀐 것이 없어도)
            if Arc::strong_count(&again) == 1 {
                return;
            }
        }
    });
    rx
}
