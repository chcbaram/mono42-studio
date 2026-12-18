//! Device > Device update… 창: 펌웨어 묶음 · 글꼴 자산을 골라 기기와 견주고 바뀐 것만 보낸다 (device.rs, docs/14-device-update.md).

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
}

impl Pick {
    fn new(path: String) -> Self {
        Pick { on: !path.is_empty(), path, loaded: String::from("\0"), data: None, desc: Ok(String::new()) }
    }

    /// 경로가 바뀌었으면 다시 읽어 검사한다.
    fn refresh(&mut self, asset: bool) {
        if self.loaded == self.path {
            return;
        }
        self.loaded = self.path.clone();
        self.data = None;
        if self.path.is_empty() {
            self.desc = Ok("not selected".into());
            return;
        }
        self.desc = match std::fs::read(&self.path) {
            Err(e) => Err(e.to_string()),
            Ok(d) => {
                let r = if asset {
                    device::asset_desc(&d)
                } else {
                    p::AppTag::parse(&d).map(|t| format!("{} · {} KB · crc {:08X}", t.version, t.size / 1024, t.crc))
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
    place: bool,
}

impl UpdateDlg {
    pub fn new(fw: String, asset: String, asset_file: bool, ctx: &egui::Context) -> Self {
        let mut d = UpdateDlg {
            fw: Pick::new(fw),
            asset: Pick::new(asset),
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
        device::probe(tx, ctx.clone());
        self.rx = Some(rx);
        self.result = None;
    }

    fn start(&mut self, ctx: &egui::Context, check_only: bool) {
        let job = Job { app: self.fw.ready(), asset: self.asset_ready(), full: self.full, check_only };
        let (tx, rx) = channel();
        self.log.clear();
        self.result = None;
        self.progress = (0.0, String::new());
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
        self.fw.refresh(false);
        self.asset.refresh(true);
        let mut open = true;
        let mut close = false;
        let busy = self.busy();
        theme::window_centered(ctx, "Device update", &mut open, [600.0, 500.0], self.place, [true, false], |ui| {
            ui.label(theme::text(ui, "USB 로 기기에 펌웨어 · 글꼴을 보낸다 — 64 KB 블록마다 견줘 바뀐 것만", Tone::Dim));
            ui.add_space(6.0);
            egui::Grid::new("dev_update").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                theme::field(ui, "device");
                ui.horizontal(|ui| {
                    match &self.board {
                        Some(b) => {
                            let mode = if b.info.is_boot() { "BOOT" } else { "APP" };
                            theme::dot(ui, true, Tone::Ok);
                            ui.label(format!("{} {} [{mode}]", b.info.name, b.info.version));
                        }
                        None => {
                            theme::dot(ui, false, Tone::Dim);
                            ui.label(theme::text(ui, if busy { "looking…" } else { "not found" }, Tone::Dim));
                        }
                    }
                    if ui.add_enabled(!busy, egui::Button::new("Refresh")).clicked() {
                        self.probe(ctx);
                    }
                });
                ui.end_row();
                if let Some(b) = &self.board {
                    theme::field(ui, "firmware");
                    let s = if b.version.img_type == 0 {
                        "none".to_string()
                    } else {
                        format!("{} · {} KB · crc {:08X}", b.version.version, b.version.fw_size / 1024, b.version.fw_crc)
                    };
                    ui.label(theme::text(ui, format!("{s}   ({})", b.port), Tone::Dim));
                    ui.end_row();
                }
                theme::field(ui, "send fw");
                pick_row(ui, &mut self.fw, busy);
                ui.end_row();
                theme::field(ui, "send fonts");
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(!busy, |ui| {
                            ui.radio_value(&mut self.asset_file, false, "Built-in fonts (Studio)");
                            ui.radio_value(&mut self.asset_file, true, "File");
                        });
                    });
                    if self.asset_file {
                        pick_row(ui, &mut self.asset, busy);
                    } else {
                        let mut save = false;
                        ui.horizontal(|ui| {
                            ui.add_enabled(!busy, egui::Checkbox::without_text(&mut self.builtin_on));
                            match &self.builtin {
                                Ok(b) => {
                                    let names: Vec<String> = p::asset_items(b).into_iter().map(|(n, _)| n).collect();
                                    ui.label(names.join(" · "));
                                    save = ui
                                        .add_enabled(!busy, egui::Button::new("Save as…"))
                                        .on_hover_text("만든 묶음을 asset.bin 으로 (펌웨어 빌드와 같은 바이트)")
                                        .clicked();
                                }
                                Err(e) => {
                                    ui.label(theme::text(ui, e, Tone::Err));
                                }
                            }
                        });
                        if let Ok(b) = &self.builtin {
                            ui.label(theme::text(ui, device::asset_desc(b).unwrap_or_default(), Tone::Dim));
                        }
                        match &self.saved {
                            Some(Ok(s)) => ui.label(theme::text(ui, s, Tone::Ok)),
                            Some(Err(e)) => ui.label(theme::text(ui, e, Tone::Err)),
                            None => ui.label(theme::text(ui, "runtime/fonts — 시뮬레이터와 같은 글꼴로 만든다", Tone::Dim)),
                        };
                        if save {
                            self.save_builtin();
                        }
                    }
                });
                ui.end_row();
                theme::field(ui, "options");
                ui.add_enabled(!busy, egui::Checkbox::new(&mut self.full, "Write all blocks (don't compare)"));
                ui.end_row();
            });
            ui.add_space(6.0);
            let can = !busy && (self.fw.ready().is_some() || self.asset_ready().is_some());
            ui.horizontal(|ui| {
                if ui.add_enabled(can, egui::Button::new("Check")).on_hover_text("기기와 견주기만 (쓰지 않는다)").clicked() {
                    self.start(ctx, true);
                }
                if ui.add_enabled(can, egui::Button::new("Update")).on_hover_text("바뀐 블록만 보내고 앱으로 다시 켠다").clicked() {
                    self.start(ctx, false);
                }
                if ui.add_enabled(!busy, egui::Button::new("Close")).clicked() {
                    close = true;
                }
            });
            ui.add_space(6.0);
            if busy || self.progress.0 > 0.0 {
                ui.add(egui::ProgressBar::new(self.progress.0).text(self.progress.1.clone()));
            }
            match &self.result {
                Some(Ok(s)) => {
                    ui.label(theme::text(ui, s, Tone::Ok));
                }
                Some(Err(e)) => {
                    ui.label(theme::text(ui, e, Tone::Err));
                }
                None => {}
            }
            egui::ScrollArea::vertical().max_height(110.0).stick_to_bottom(true).show(ui, |ui| {
                for l in &self.log {
                    ui.label(theme::text(ui, l, Tone::Dim));
                }
            });
        });
        self.place = false;
        // 보내는 중에는 닫지 않는다 (끊기면 부트로더에 머물러 다시 보내야 한다)
        if busy {
            return true;
        }
        open && !close
    }
}

/// 파일 한 줄: 켜기 · 경로 · Browse… 와 그 아래 설명 (또는 오류).
fn pick_row(ui: &mut egui::Ui, pick: &mut Pick, busy: bool) {
    ui.vertical(|ui| {
        ui.horizontal(|ui| {
            ui.add_enabled(!busy, egui::Checkbox::without_text(&mut pick.on));
            let w = (ui.available_width() - 90.0).max(120.0);
            ui.add_enabled(!busy, egui::TextEdit::singleline(&mut pick.path).desired_width(w));
            if ui.add_enabled(!busy, egui::Button::new("Browse…")).clicked() {
                let mut fd = rfd::FileDialog::new().add_filter("bin", &["bin"]);
                if let Some(d) = std::path::Path::new(&pick.path).parent().filter(|d| d.is_dir()) {
                    fd = fd.set_directory(d);
                }
                if let Some(f) = fd.pick_file() {
                    pick.path = f.display().to_string();
                    pick.on = true;
                }
            }
        });
        match &pick.desc {
            Ok(s) => ui.label(theme::text(ui, s, Tone::Dim)),
            Err(e) => ui.label(theme::text(ui, e, Tone::Err)),
        };
    });
}
