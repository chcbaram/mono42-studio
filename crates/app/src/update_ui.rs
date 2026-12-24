//! Device > Device update… 창: 펌웨어 묶음 · 글꼴 자산 · 무선 모듈 이미지를 골라 기기와 견주고 바뀐 것만 보낸다 (device.rs, docs/14-device-update.md).

use crate::device::{self, Board, Job, Msg};
use crate::release::{self, Release};
use crate::theme::{self, Tone};
use eframe::egui;
use mono42_proto as p;
use std::sync::mpsc::{channel, Receiver};

/// 파일 하나 (경로 · 읽은 내용 · 설명 또는 오류).
pub struct Pick {
    pub path: String,
    pub on: bool,
    loaded: String,
    data: Option<Vec<u8>>,
    desc: Result<String, String>,
    /// 판 (글꼴은 빈 글) · crc — 기기 것과 견주는 데
    key: Option<(String, u32)>,
    /// `desc` 가 오류일 때 표에 보일 짧은 글
    bad: &'static str,
}

/// 파일의 종류 (검사 방법).
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fw,
    Asset,
    Module,
}

impl Pick {
    fn new(path: String) -> Self {
        Pick { on: !path.is_empty(), path, loaded: String::from("\0"), data: None, desc: Ok(String::new()), key: None, bad: "" }
    }

    /// 경로가 바뀌었으면 다시 읽어 검사한다.
    fn refresh(&mut self, kind: Kind) {
        if self.loaded == self.path {
            return;
        }
        self.loaded = self.path.clone();
        self.data = None;
        self.key = None;
        if self.path.is_empty() {
            self.desc = Ok("not selected".into());
            return;
        }
        self.desc = match std::fs::read(&self.path) {
            Err(e) => {
                self.bad = "can't read";
                Err(e.to_string())
            }
            Ok(d) => {
                self.bad = match kind {
                    Kind::Fw => "not firmware",
                    Kind::Asset => "not fonts",
                    Kind::Module => "not nRF52840",
                };
                let r = match kind {
                    Kind::Asset => device::asset_desc(&d).map(|s| {
                        self.key = p::AssetHead::parse(&d).ok().map(|h| (String::new(), h.crc));
                        s
                    }),
                    Kind::Module => device::module_desc(&d).map(|s| {
                        self.key = Some((p::rf_image_version(&d).unwrap_or_default(), p::crc32(&d)));
                        s
                    }),
                    Kind::Fw => p::AppTag::parse(&d).map(|t| {
                        self.key = Some((t.version.clone(), t.crc));
                        format!("{} · {} KB · crc {:08X}", t.version, t.size / 1024, t.crc)
                    }),
                };
                if r.is_ok() {
                    self.data = Some(d);
                }
                r
            }
        };
    }

    fn ready(&self) -> Option<Vec<u8>> {
        if self.on {
            self.data.clone()
        } else {
            None
        }
    }
}

/// GitHub 최신 릴리스에서 받은 것.
struct Hub {
    fw: Pick,
    asset: Pick,
    module: Pick,
    rel: Option<Release>,
    rx: Option<Receiver<HubMsg>>,
    err: Option<String>,
    /// 받은 것과 기기 상태가 갖춰지면 바뀐 것만 체크한다 (한 번)
    pick: bool,
}

enum HubMsg {
    Release(Release),
    File(Kind, String),
    Done(Result<(), String>),
}

impl Hub {
    fn new() -> Self {
        let p = || Pick::new(String::new());
        Hub { fw: p(), asset: p(), module: p(), rel: None, rx: None, err: None, pick: false }
    }

    /// 목록과 파일을 받는다 (스레드). 받아 둔 파일은 다시 받지 않는다.
    fn fetch(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        *self = Hub { rx: Some(rx), ..Hub::new() };
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let send = |m| {
                let _ = tx.send(m);
                ctx.request_repaint();
            };
            let run = || -> Result<(), String> {
                let r = release::latest()?;
                send(HubMsg::Release(r.clone()));
                for (k, kind) in [(Kind::Fw, "firmware"), (Kind::Asset, "fonts"), (Kind::Module, "module")] {
                    if let Some(f) = r.file(kind) {
                        send(HubMsg::File(k, release::get(&r, f)?.display().to_string()));
                    }
                }
                Ok(())
            };
            let r = run();
            send(HubMsg::Done(r));
        });
    }

    fn poll(&mut self) {
        while let Some(m) = self.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            match m {
                HubMsg::Release(r) => self.rel = Some(r),
                HubMsg::File(Kind::Fw, path) => self.fw.path = path,
                HubMsg::File(Kind::Asset, path) => self.asset.path = path,
                HubMsg::File(Kind::Module, path) => self.module.path = path,
                HubMsg::Done(r) => {
                    self.rx = None;
                    self.pick = r.is_ok();
                    self.err = r.err();
                }
            }
        }
        self.fw.refresh(Kind::Fw);
        self.asset.refresh(Kind::Asset);
        self.module.refresh(Kind::Module);
    }
}

/// 기기 것과 견준 결과.
#[derive(Clone, Copy, PartialEq)]
enum Diff {
    /// 기기 것을 모른다 (또는 보낼 것이 없다)
    Unknown,
    Same,
    Update,
    /// 기기 것이 더 새것이다
    Older,
}

fn diff_fw(b: Option<&Board>, new: &Pick) -> Diff {
    let (Some(b), Some((v, crc))) = (b, &new.key) else { return Diff::Unknown };
    if b.version.img_type != 0 && b.version.fw_crc == *crc && b.version.version == *v {
        Diff::Same
    } else if b.version.img_type != 0 && release::older(v, &b.version.version) {
        Diff::Older
    } else {
        Diff::Update
    }
}

fn diff_font(b: Option<&Board>, crc: Option<u32>) -> Diff {
    match (b.and_then(|b| b.asset_crc), crc) {
        (Some(a), Some(c)) if a == c => Diff::Same,
        (Some(_), Some(_)) => Diff::Update,
        _ => Diff::Unknown,
    }
}

/// 모듈은 내용을 읽을 수 없어 판만 본다.
fn diff_module(b: Option<&Board>, new: &Pick) -> Diff {
    let (Some(m), Some((v, _))) = (b.and_then(|b| b.module.as_ref()), &new.key) else { return Diff::Unknown };
    if m.state != p::RfInfo::READY {
        Diff::Update
    } else if m.version == *v {
        Diff::Same
    } else if release::older(v, &m.version) {
        Diff::Older
    } else {
        Diff::Update
    }
}

pub struct UpdateDlg {
    /// 보낼 것을 GitHub 릴리스에서 (false = 아래 파일들)
    pub github: bool,
    hub: Hub,
    pub fw: Pick,
    pub asset: Pick,
    /// 무선 모듈 (nRF52840) 이미지
    pub module: Pick,
    /// 모듈에 보호가 걸려 있었다 → 전체를 지우고 굽기를 고를 수 있게
    locked: bool,
    unlock: bool,
    /// 글꼴: 파일 (true) 또는 Studio 내장 글꼴로 만든 묶음 (false).
    pub asset_file: bool,
    /// 내장 글꼴 쪽: 보낼지 · 만든 묶음 (창을 열 때 한 번).
    builtin_on: bool,
    builtin: Result<Vec<u8>, String>,
    saved: Option<Result<String, String>>,
    full: bool,
    board: Option<Board>,
    rx: Option<Receiver<Msg>>,
    progress: (f32, String),
    log: Vec<String>,
    result: Option<Result<String, String>>,
    /// `result` 가 업데이트의 것 (false = 상태만 읽음)
    updated: bool,
    /// 표의 ON DEVICE 칸 왼쪽 (앞 프레임)
    dev_x: f32,
    place: bool,
}

impl UpdateDlg {
    pub fn new(fw: String, asset: String, asset_file: bool, module: String, github: bool, ctx: &egui::Context) -> Self {
        let mut d = UpdateDlg {
            github,
            hub: Hub::new(),
            fw: Pick::new(fw),
            asset: Pick::new(asset),
            module: Pick::new(module),
            locked: false,
            unlock: false,
            asset_file,
            builtin_on: true,
            builtin: device::builtin_asset(),
            saved: None,
            full: false,
            board: None,
            rx: None,
            progress: (0.0, String::new()),
            log: Vec::new(),
            result: None,
            updated: false,
            dev_x: 0.0,
            place: true,
        };
        d.probe(ctx);
        if github {
            d.hub.fetch(ctx);
        }
        d
    }

    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }

    fn probe(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        self.updated = false;
        device::probe(tx, ctx.clone());
        self.rx = Some(rx);
        self.result = None;
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (app, asset, module) = self.ready();
        let job = Job { app, asset, module, unlock: self.unlock, full: self.full, check_only: false };
        let (tx, rx) = channel();
        self.log.clear();
        self.result = None;
        self.progress = (0.0, String::new());
        self.updated = true;
        device::update(job, tx, ctx.clone());
        self.rx = Some(rx);
    }

    /// 보낼 것 (펌웨어 · 글꼴 · 모듈).
    fn ready(&self) -> (Option<Vec<u8>>, Option<Vec<u8>>, Option<Vec<u8>>) {
        if self.github {
            (self.hub.fw.ready(), self.hub.asset.ready(), self.hub.module.ready())
        } else {
            (self.fw.ready(), self.asset_ready(), self.module.ready())
        }
    }

    /// GitHub 것은 바뀐 것만 저절로 체크한다 (기기 것이 더 새것이면 두기).
    fn pick_changed(&mut self) {
        let Some(b) = self.board.as_ref().filter(|_| self.hub.pick) else { return };
        let h = &mut self.hub;
        h.pick = false;
        h.fw.on = diff_fw(Some(b), &h.fw) == Diff::Update;
        // 부트로더에서는 글꼴 · 모듈을 볼 수 없다: 글꼴은 보내면서 견주고, 모듈은 펌웨어를 올릴 때 같이
        h.asset.on = !matches!(diff_font(Some(b), h.asset.key.as_ref().map(|k| k.1)), Diff::Same);
        h.module.on = match diff_module(Some(b), &h.module) {
            Diff::Unknown => h.fw.on,
            d => d == Diff::Update,
        };
    }

    /// 보낼 글꼴 자산 (켜져 있고 읽을 수 있으면).
    fn asset_ready(&self) -> Option<Vec<u8>> {
        if self.asset_file {
            self.asset.ready()
        } else if self.builtin_on {
            self.builtin.as_ref().ok().cloned()
        } else {
            None
        }
    }

    /// 내장 글꼴 묶음을 파일로 (펌웨어 빌드의 asset.bin 과 같은 바이트).
    fn save_builtin(&mut self) {
        let Ok(b) = &self.builtin else { return };
        let fd = rfd::FileDialog::new().add_filter("bin", &["bin"]).set_file_name("asset.bin");
        if let Some(f) = fd.save_file() {
            self.saved = Some(std::fs::write(&f, b).map(|_| format!("saved {}", f.display())).map_err(|e| e.to_string()));
        }
    }

    fn poll(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        while let Ok(m) = rx.try_recv() {
            match m {
                Msg::Log(s) => self.log.push(s),
                Msg::Progress(f, s) => self.progress = (f, s),
                Msg::Board(b) => self.board = Some(b),
                Msg::ModuleLocked => self.locked = true,
                Msg::Done(r) => {
                    if let Err(e) = &r {
                        self.log.push(format!("오류: {e}"));
                    }
                    self.result = Some(r);
                    done = true;
                }
            }
        }
        if done {
            self.rx = None;
            // 끝난 것은 체크를 푼다
            self.hub.pick |= self.updated && self.hub.rel.is_some() && self.hub.err.is_none();
        }
    }

    /// 창을 그린다. 닫으면 false.
    pub fn ui(&mut self, ctx: &egui::Context) -> bool {
        self.poll();
        self.hub.poll();
        if !self.busy() {
            self.pick_changed();
        }
        self.fw.refresh(Kind::Fw);
        self.asset.refresh(Kind::Asset);
        self.module.refresh(Kind::Module);
        let mut open = true;
        let mut close = false;
        let busy = self.busy();
        theme::window_centered(ctx, "Device update", &mut open, [470.0, 300.0], self.place, [false, false], |ui| {
            ui.set_width(450.0); // 표 폭. 결과 · 기록은 여기서 줄을 바꾼다
            ui.horizontal(|ui| {
                // 글자는 표 왼쪽 끝, 기기는 표의 ON DEVICE 칸에 맞춘다
                let x = ui.label(theme::text(ui, "DEVICE", Tone::Dim)).rect.right();
                ui.add_space((self.dev_x - x - ui.spacing().item_spacing.x).max(0.0));
                match &self.board {
                    Some(b) => {
                        theme::dot(ui, true, Tone::Ok);
                        ui.label(device::port_label(&b.port, "MONO42"));
                        if b.info.is_boot() {
                            ui.label(theme::text(ui, "bootloader", Tone::Warn));
                        }
                    }
                    None => {
                        theme::dot(ui, false, Tone::Dim);
                        ui.label(theme::text(ui, if busy { "looking…" } else { "not found — USB 로 연결" }, Tone::Dim));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if side_button(ui, !busy, "Refresh").clicked() {
                        self.probe(ctx);
                    }
                });
            });
            self.source(ui, busy);
            ui.add_space(8.0);
            self.table(ui, busy);
            if self.locked {
                ui.add_space(4.0);
                ui.add_enabled(!busy, egui::Checkbox::new(&mut self.unlock, "Erase the whole module first (protected)"))
                    .on_hover_text("보호가 걸린 모듈은 전체를 지워야 구울 수 있다. 모듈에 저장된 등록도 사라진다");
            }
            ui.add_space(10.0);
            let any = {
                let (a, b, c) = self.ready();
                a.is_some() || b.is_some() || c.is_some()
            };
            let can = !busy && self.board.is_some() && any && !(self.github && self.hub.rx.is_some());
            ui.horizontal(|ui| {
                if ui.add_enabled(can, egui::Button::new("Update")).on_hover_text("체크한 것을 기기에 쓴다").clicked() {
                    self.start(ctx);
                }
                if ui.add_enabled(!busy, egui::Button::new("Close")).clicked() {
                    close = true;
                }
            });
            ui.add_space(6.0);
            if busy && self.progress.0 > 0.0 {
                ui.add(egui::ProgressBar::new(self.progress.0).text(self.progress.1.clone()));
            }
            match &self.result {
                // 상태만 읽은 것은 표에 이미 있다
                Some(Ok(s)) if self.updated => {
                    ui.label(theme::text(ui, s, Tone::Ok));
                }
                Some(Err(e)) => {
                    ui.label(theme::text(ui, e, Tone::Err));
                }
                _ => {}
            }
            egui::CollapsingHeader::new(theme::text(ui, "DETAILS", Tone::Dim)).id_salt("update_more").default_open(false).show(ui, |ui| self.details(ui, busy));
        });
        self.place = false;
        // 보내는 중에는 닫지 않는다 (끊기면 부트로더에 머물러 다시 보내야 한다)
        if busy {
            return true;
        }
        open && !close
    }

    /// 보낼 것을 어디서: GitHub 최신 릴리스 · 내 파일.
    fn source(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.horizontal(|ui| {
            let x = ui.label(theme::text(ui, "SOURCE", Tone::Dim)).rect.right();
            ui.add_space((self.dev_x - x - ui.spacing().item_spacing.x).max(0.0));
            ui.add_enabled_ui(!busy, |ui| {
                let hub = ui.radio_value(&mut self.github, true, "GitHub").on_hover_text("공개된 최신 릴리스 (chcbaram/mono42)");
                if hub.changed() && self.hub.rel.is_none() && self.hub.rx.is_none() {
                    self.hub.fetch(ui.ctx());
                }
                ui.radio_value(&mut self.github, false, "Files").on_hover_text("직접 고른 파일 (직접 빌드한 것 등)");
            });
            if !self.github {
                return;
            }
            if let Some(r) = &self.hub.rel {
                ui.label(theme::text(ui, &r.date, Tone::Dim)).on_hover_text(format!("릴리스 {}", r.version));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let idle = self.hub.rx.is_none();
                if side_button(ui, idle && !busy, if idle { "Reload" } else { "Loading…" }).on_hover_text("새 릴리스가 있는지 다시 보기").clicked() {
                    self.hub.fetch(ui.ctx());
                }
            });
        });
        if let Some(e) = self.hub.err.as_ref().filter(|_| self.github) {
            ui.label(theme::text(ui, e, Tone::Err));
        }
    }

    /// 무엇을 보낼지: 켜기 · 기기 것 → 새 것 · 같은가 · 파일 고르기.
    fn table(&mut self, ui: &mut egui::Ui, busy: bool) {
        let b = self.board.as_ref();
        let github = self.github;
        let from_file = github || self.asset_file;
        let (fw, asset, module) = if github {
            (&mut self.hub.fw, &mut self.hub.asset, &mut self.hub.module)
        } else {
            (&mut self.fw, &mut self.asset, &mut self.module)
        };
        let none = || "-".to_string();
        // 기기 쪽 (글, 견줄 값)
        let fw_dev = b.filter(|b| b.version.img_type != 0).map(|b| b.version.version.clone());
        let font_dev = b.and_then(|b| b.asset_crc);
        let mod_dev = b.and_then(|b| b.module.as_ref());
        let mod_ver = mod_dev.filter(|m| m.state == p::RfInfo::READY).map(|m| m.version.clone());
        let boot = b.is_some_and(|b| b.info.is_boot());
        let builtin_crc = self.builtin.as_ref().ok().and_then(|d| p::AssetHead::parse(d).ok()).map(|h| h.crc);

        let mut dev_x = self.dev_x;
        egui::Grid::new("dev_update").num_columns(5).striped(true).spacing([16.0, 8.0]).show(ui, |ui| {
            theme::head(ui, "");
            dev_x = ui.cursor().left();
            for h in ["ON DEVICE", "NEW", "", ""] {
                theme::head(ui, h);
            }
            ui.end_row();

            // 펌웨어
            check(ui, &mut fw.on, "Firmware", fw.data.is_some(), busy);
            ui.label(fw_dev.as_ref().map_or_else(none, |x| x.clone()));
            new_cell(ui, fw, fw.key.as_ref().map(|k| k.0.clone()));
            state(ui, diff_fw(b, fw));
            right(ui, |ui| !github && browse(ui, fw, busy));
            ui.end_row();

            // 글꼴
            let crc = if from_file { asset.key.as_ref().map(|k| k.1) } else { builtin_crc };
            let on = if from_file { &mut asset.on } else { &mut self.builtin_on };
            check(ui, on, "Fonts", crc.is_some(), busy);
            ui.label(font_dev.map_or_else(none, |c| if c == 0 { "none".into() } else { format!("{c:08X}") }));
            if from_file {
                new_cell(ui, asset, crc.map(|c| format!("{c:08X}")));
            } else {
                match &self.builtin {
                    Ok(d) => ui.label("Studio 내장").on_hover_text(format!("{}\n시뮬레이터와 같은 글꼴", device::asset_desc(d).unwrap_or_default())),
                    Err(e) => ui.label(theme::text(ui, e, Tone::Err)),
                };
            }
            state(ui, diff_font(b, crc));
            right(ui, |ui| {
                if github {
                    return;
                }
                if browse(ui, asset, busy) {
                    self.asset_file = true;
                }
                if self.asset_file && ui.add_enabled(!busy, egui::Button::new("내장")).on_hover_text("Studio 에 든 글꼴로 되돌리기").clicked() {
                    self.asset_file = false;
                }
            });
            ui.end_row();

            // 무선 모듈
            check(ui, &mut module.on, "Wireless", module.data.is_some(), busy);
            let r = ui.label(match (&mod_ver, mod_dev) {
                (Some(v), _) => v.clone(),
                (None, Some(_)) => "no answer".into(),
                _ => none(),
            });
            match mod_dev {
                Some(m) => r.on_hover_text(device::module_text(m)),
                None if boot => r.on_hover_text("부트로더에서는 볼 수 없다"),
                None => r.on_hover_text("펌웨어 V261224R12 부터"),
            };
            new_cell(ui, module, module.key.as_ref().map(|k| if k.0.is_empty() { "판 모름".into() } else { k.0.clone() }));
            state(ui, diff_module(b, module));
            right(ui, |ui| !github && browse(ui, module, busy));
            ui.end_row();
        });
        self.dev_x = dev_x;
    }

    /// 접어 둔 것: 선택 사항 · 파일 경로 · 기록.
    fn details(&mut self, ui: &mut egui::Ui, busy: bool) {
        ui.horizontal(|ui| {
            ui.add_enabled(!busy, egui::Checkbox::new(&mut self.full, "Write all blocks")).on_hover_text("펌웨어 · 글꼴을 견주지 않고 모두 쓴다");
            if ui.add_enabled(self.builtin.is_ok(), egui::Button::new("Save built-in fonts…")).on_hover_text("asset.bin 으로 (펌웨어 빌드와 같은 바이트)").clicked() {
                self.save_builtin();
            }
        });
        match &self.saved {
            Some(Ok(s)) => {
                ui.label(theme::text(ui, s, Tone::Ok));
            }
            Some(Err(e)) => {
                ui.label(theme::text(ui, e, Tone::Err));
            }
            None => {}
        }
        egui::ScrollArea::vertical().max_height(110.0).auto_shrink([false, true]).stick_to_bottom(true).show(ui, |ui| {
            for l in &self.log {
                ui.label(theme::text(ui, l, Tone::Dim));
            }
        });
    }
}

/// 마지막 칸: 창 끝까지 채우고 단추를 오른쪽 끝에 (표 끝 = 창 끝).
fn right<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_min_width(ui.available_width());
        add(ui)
    })
    .inner
}

/// 켜기 칸. 보낼 것이 없으면 (파일을 안 골랐거나 틀림) 흐리게.
fn check(ui: &mut egui::Ui, on: &mut bool, name: &str, has: bool, busy: bool) {
    let mut off = false;
    ui.add_enabled(has && !busy, egui::Checkbox::new(if has { on } else { &mut off }, name));
}

/// 고른 파일의 판. 가리키면 경로 · 크기 · crc, 틀린 파일이면 까닭.
fn new_cell(ui: &mut egui::Ui, pick: &Pick, text: Option<String>) {
    match (&pick.desc, text) {
        (Err(e), _) => ui.label(theme::text(ui, pick.bad, Tone::Err)).on_hover_text(format!("{}\n{e}", pick.path)),
        (Ok(d), Some(t)) => ui.label(t).on_hover_text(format!("{}\n{d}", pick.path)),
        _ => ui.label(theme::text(ui, "-", Tone::Dim)),
    };
}

/// DEVICE · SOURCE 줄 오른쪽 단추 (글자가 달라도 같은 폭).
pub fn side_button(ui: &mut egui::Ui, on: bool, s: &str) -> egui::Response {
    ui.add_enabled(on, egui::Button::new(s).min_size(egui::vec2(76.0, 0.0)))
}

/// 기기 것과 같은가 (판 · crc 로. 실제로는 보낼 때 블록마다 견준다).
fn state(ui: &mut egui::Ui, d: Diff) {
    let (s, t) = match d {
        Diff::Unknown => ("", Tone::Dim),
        Diff::Same => ("same", Tone::Dim),
        Diff::Update => ("update", Tone::Warn),
        Diff::Older => ("older", Tone::Dim),
    };
    let r = ui.label(theme::text(ui, s, t));
    if d == Diff::Older {
        r.on_hover_text("기기 것이 더 새것이다 — 체크하면 옛 판으로 되돌린다");
    }
}

/// 파일 고르기. 골랐으면 true.
fn browse(ui: &mut egui::Ui, pick: &mut Pick, busy: bool) -> bool {
    if !ui.add_enabled(!busy, egui::Button::new("File…")).clicked() {
        return false;
    }
    let mut fd = rfd::FileDialog::new().add_filter("bin", &["bin"]);
    if let Some(d) = std::path::Path::new(&pick.path).parent().filter(|d| d.is_dir()) {
        fd = fd.set_directory(d);
    }
    let Some(f) = fd.pick_file() else { return false };
    pick.path = f.display().to_string();
    pick.on = true;
    true
}
