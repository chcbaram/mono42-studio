//! Device > Device update… 창: 펌웨어 묶음 · 글꼴 자산 · 무선 모듈 이미지를 골라 기기와 견주고 바뀐 것만 보낸다 (device.rs, docs/14-device-update.md).

use crate::device::{self, Board, Job, Msg};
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

pub struct UpdateDlg {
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
    pub fn new(fw: String, asset: String, asset_file: bool, module: String, ctx: &egui::Context) -> Self {
        let mut d = UpdateDlg {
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
        let job = Job { app: self.fw.ready(), asset: self.asset_ready(), module: self.module.ready(), unlock: self.unlock, full: self.full, check_only: false };
        let (tx, rx) = channel();
        self.log.clear();
        self.result = None;
        self.progress = (0.0, String::new());
        self.updated = true;
        device::update(job, tx, ctx.clone());
        self.rx = Some(rx);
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
        }
    }

    /// 창을 그린다. 닫으면 false.
    pub fn ui(&mut self, ctx: &egui::Context) -> bool {
        self.poll();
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
                    if ui.add_enabled(!busy, egui::Button::new("Refresh")).clicked() {
                        self.probe(ctx);
                    }
                });
            });
            ui.add_space(8.0);
            self.table(ui, busy);
            if self.locked {
                ui.add_space(4.0);
                ui.add_enabled(!busy, egui::Checkbox::new(&mut self.unlock, "Erase the whole module first (protected)"))
                    .on_hover_text("보호가 걸린 모듈은 전체를 지워야 구울 수 있다. 모듈에 저장된 등록도 사라진다");
            }
            ui.add_space(10.0);
            let can = !busy && self.board.is_some() && (self.fw.ready().is_some() || self.asset_ready().is_some() || self.module.ready().is_some());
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

    /// 무엇을 보낼지: 켜기 · 기기 것 → 새 것 · 같은가 · 파일 고르기.
    fn table(&mut self, ui: &mut egui::Ui, busy: bool) {
        let b = self.board.as_ref();
        let none = || "-".to_string();
        // 기기 쪽 (글, 견줄 값)
        let fw_dev = b.filter(|b| b.version.img_type != 0).map(|b| (b.version.version.clone(), b.version.fw_crc));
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
            check(ui, &mut self.fw.on, "Firmware", self.fw.data.is_some(), busy);
            ui.label(fw_dev.as_ref().map_or_else(none, |x| x.0.clone()));
            new_cell(ui, &self.fw, self.fw.key.as_ref().map(|k| k.0.clone()));
            state(ui, b.is_some(), self.fw.key.as_ref().map(|k| Some(k) == fw_dev.as_ref()));
            right(ui, |ui| browse(ui, &mut self.fw, busy));
            ui.end_row();

            // 글꼴
            let crc = if self.asset_file { self.asset.key.as_ref().map(|k| k.1) } else { builtin_crc };
            let on = if self.asset_file { &mut self.asset.on } else { &mut self.builtin_on };
            check(ui, on, "Fonts", crc.is_some(), busy);
            ui.label(font_dev.map_or_else(none, |c| if c == 0 { "none".into() } else { format!("{c:08X}") }));
            if self.asset_file {
                new_cell(ui, &self.asset, crc.map(|c| format!("{c:08X}")));
            } else {
                match &self.builtin {
                    Ok(d) => ui.label("Studio 내장").on_hover_text(format!("{}\n시뮬레이터와 같은 글꼴", device::asset_desc(d).unwrap_or_default())),
                    Err(e) => ui.label(theme::text(ui, e, Tone::Err)),
                };
            }
            state(ui, font_dev.is_some(), crc.map(|c| Some(c) == font_dev));
            right(ui, |ui| {
                if browse(ui, &mut self.asset, busy) {
                    self.asset_file = true;
                }
                if self.asset_file && ui.add_enabled(!busy, egui::Button::new("내장")).on_hover_text("Studio 에 든 글꼴로 되돌리기").clicked() {
                    self.asset_file = false;
                }
            });
            ui.end_row();

            // 무선 모듈
            check(ui, &mut self.module.on, "Wireless", self.module.data.is_some(), busy);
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
            new_cell(ui, &self.module, self.module.key.as_ref().map(|k| if k.0.is_empty() { "판 모름".into() } else { k.0.clone() }));
            state(ui, mod_dev.is_some(), self.module.key.as_ref().map(|k| Some(&k.0) == mod_ver.as_ref()));
            right(ui, |ui| browse(ui, &mut self.module, busy));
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

/// 기기 것과 같은가 (판 · crc 로. 실제로는 보낼 때 블록마다 견준다).
fn state(ui: &mut egui::Ui, known: bool, same: Option<bool>) {
    let (s, t) = match same {
        Some(true) if known => ("same", Tone::Dim),
        Some(false) if known => ("update", Tone::Warn),
        _ => ("", Tone::Dim),
    };
    ui.label(theme::text(ui, s, t));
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
