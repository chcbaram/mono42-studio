//! STUDIO 화면 뼈대: 메뉴 막대 · 상태 줄 · 3단 (PROJECT/ASSETS/CHECK | EDITOR + CONSOLE | SIMULATOR + STATS).
//! 설계: `docs/00-handoff.md` 5.1절.

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use mono42_runtime_sys as rt;

use crate::shell::{self, Buttons};
use crate::sim::Sim;
use crate::theme::{self, Tone};

const KEY_THEME: &str = "theme";
const KEY_FONT: &str = "font_px";
const KEY_RLCD: &str = "rlcd_view";
const KEY_FRAME: &str = "device_frame";

/// 시뮬레이터 화면 색: RLCD 반사광 보기 (종이 같은 회녹색) / 순수 흑백.
pub(crate) const RLCD_WHITE: Color32 = Color32::from_rgb(0xB8, 0xBC, 0xA8);
pub(crate) const RLCD_BLACK: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x2A);

/// 처음 열 때 편집기에 넣는 예시 게임. 지금 되는 API 를 고루 쓴다 (`runtime/src/m42_lua.c` 머리말).
const SAMPLE_MAIN: &str = include_str!("../assets/sample/main.lua");

pub struct App {
    palette: theme::Palette,
    font_px: f32,
    rlcd_view: bool,
    /// 시뮬레이터에 본체 모양을 두른다 (View > Device frame). 자리가 모자라면 화면만.
    device_frame: bool,
    /// 키보드로 누른 버튼 · 본체를 마우스로 누른 버튼.
    keys: Buttons,
    mouse: Buttons,
    show_left: bool,
    show_right: bool,
    show_console: bool,
    editor: String,
    sim: Sim,
    sim_tex: Option<TextureHandle>,
    about: bool,
    shot: Option<crate::dev::Shot>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let get = |k: &str| cc.storage.and_then(|s| s.get_string(k));
        let palette = theme::by_name(&get(KEY_THEME).unwrap_or_default());
        let font_px = get(KEY_FONT).and_then(|s| s.parse().ok()).unwrap_or(14.0);
        let rlcd_view = get(KEY_RLCD).is_none_or(|s| s == "1");
        let device_frame = get(KEY_FRAME).is_none_or(|s| s == "1");
        theme::apply(&cc.egui_ctx, &palette, font_px);
        Self {
            palette,
            font_px,
            rlcd_view,
            device_frame,
            keys: Buttons::default(),
            mouse: Buttons::default(),
            show_left: true,
            show_right: true,
            show_console: true,
            editor: SAMPLE_MAIN.to_string(),
            sim: {
                let mut sim = Sim::new();
                sim.load(SAMPLE_MAIN, "main.lua");
                sim
            },
            sim_tex: None,
            about: false,
            shot: crate::dev::Shot::from_env(),
        }
    }

    fn restyle(&self, ctx: &egui::Context) {
        theme::apply(ctx, &self.palette, self.font_px);
    }

    /// 편집기 내용을 불러 처음부터 돌린다 (F5). 편집기에서 키보드를 놓아 방향키가 게임으로 가게 한다.
    fn run(&mut self, ctx: &egui::Context) {
        self.sim.load(&self.editor.clone(), "main.lua");
        ctx.memory_mut(|m| m.surrender_focus(editor_id()));
    }

    fn sim_image(&self) -> ColorImage {
        let (on, off) = if self.rlcd_view { (RLCD_BLACK, RLCD_WHITE) } else { (Color32::BLACK, Color32::WHITE) };
        let fb = self.sim.vm().framebuffer();
        let mut px = Vec::with_capacity(rt::SCREEN_W * rt::SCREEN_H);
        for y in 0..rt::SCREEN_H {
            for x in 0..rt::SCREEN_W {
                let b = fb[y * rt::FB_STRIDE + x / 8] & (0x80 >> (x % 8));
                px.push(if b != 0 { on } else { off });
            }
        }
        ColorImage::new([rt::SCREEN_W, rt::SCREEN_H], px)
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let mut restyle = false;
        let config = egui::containers::menu::MenuConfig::new().style(theme::menu_style);
        egui::MenuBar::new().style(theme::menu_bar_style).config(config).ui(ui, |ui| {
            theme::menu_top(ui, "File", false, false, |ui, m| {
                let _ = ui.button(m.item("New project…"));
                let _ = ui.button(m.item("Open project…"));
                let _ = ui.button(m.item("Save"));
                theme::menu_sep(ui);
                if ui.button(m.item("Quit")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            theme::menu_top(ui, "Project", false, false, |ui, m| {
                let _ = ui.button(m.item("Check assets"));
                let _ = ui.button(m.item("Open design.md"));
            });
            theme::menu_top(ui, "Run", false, false, |ui, m| {
                if ui.button(m.item("Run (reload)        F5")).clicked() {
                    self.run(ui.ctx());
                }
                let label = if self.sim.paused { "Resume              F8" } else { "Pause               F8" };
                if ui.button(m.item(label)).clicked() {
                    self.sim.paused = !self.sim.paused;
                }
                if ui.button(m.item("Step frame          F10")).clicked() {
                    self.sim.paused = true;
                    self.sim.frame(self.keys | self.mouse);
                }
                theme::menu_sep(ui);
                if ui.button(m.item("Clear console")).clicked() {
                    self.sim.clear_log();
                }
            });
            theme::menu_top(ui, "Device", false, false, |ui, m| {
                let _ = ui.button(m.item("Connect…"));
                let _ = ui.button(m.item("Push && run"));
                let _ = ui.button(m.item("Screenshot"));
            });
            theme::menu_top(ui, "AI", false, false, |ui, m| {
                let _ = ui.button(m.item("MCP server settings…"));
                ui.add_enabled(false, egui::Button::new(m.item("Chat (API key) — TODO")));
            });
            theme::menu_top(ui, "View", true, false, |ui, m| {
                m.check(ui, &mut self.show_left, "Project panel");
                m.check(ui, &mut self.show_console, "Console");
                m.check(ui, &mut self.show_right, "Simulator");
                m.check(ui, &mut self.rlcd_view, "RLCD look");
                m.check(ui, &mut self.device_frame, "Device frame");
                theme::menu_sep(ui);
                m.sub(ui, "Theme", true, |ui, m| {
                    for p in theme::ALL {
                        let mut cur = self.palette.name;
                        if m.radio(ui, &mut cur, p.name, p.name).clicked() {
                            self.palette = p;
                            restyle = true;
                        }
                    }
                });
                m.sub(ui, "Font size", true, |ui, m| {
                    for px in theme::FONT_SIZES {
                        let mut cur = self.font_px;
                        if m.radio(ui, &mut cur, px, &format!("{px}")).clicked() {
                            self.font_px = px;
                            restyle = true;
                        }
                    }
                });
            });
            theme::menu_top(ui, "Help", false, false, |ui, m| {
                if ui.button(m.item("About MONO42 Studio")).clicked() {
                    self.about = true;
                }
            });
        });
        if restyle {
            self.restyle(ui.ctx());
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            theme::dot(ui, false, Tone::Dim);
            ui.label(theme::text(ui, "DEVICE none", Tone::Dim));
            theme::sep(ui);
            ui.label(theme::text(ui, "SD --", Tone::Dim));
            theme::sep(ui);
            let (s, t) = if self.sim.error.is_some() {
                ("SIM error".to_string(), Tone::Err)
            } else if self.sim.running() {
                (format!("SIM {} fps", self.sim.fps), Tone::Ok)
            } else {
                ("SIM paused".to_string(), Tone::Warn)
            };
            ui.label(theme::text(ui, s, t));
            theme::sep(ui);
            ui.label(theme::text(ui, format!("LUA {} KB", self.sim.vm().heap_used().div_ceil(1024)), Tone::Normal));
            theme::sep(ui);
            theme::dot(ui, false, Tone::Dim);
            ui.label(theme::text(ui, "MCP off", Tone::Dim));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::text(ui, "F5 run  F8 pause  F10 step  ⌘S save  F6 push", Tone::Dim));
            });
        });
    }

    fn left_panel(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Project");
        theme::inset(ui, |ui| {
            ui.label(theme::text(ui, "(no project)", Tone::Dim));
            ui.label("main.lua");
            ui.label("cart.json");
            ui.label("design.md");
        });
        ui.add_space(8.0);
        theme::section(ui, "Assets");
        theme::inset(ui, |ui| {
            ui.label(theme::text(ui, "sprites · tiles · portraits", Tone::Dim));
        });
        ui.add_space(8.0);
        theme::section(ui, "Check");
        theme::inset(ui, |ui| {
            ui.label(theme::text(ui, "검사 전", Tone::Dim));
        });
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Simulator");
        ui.add_space(4.0);
        let img = self.sim_image();
        match &mut self.sim_tex {
            Some(t) => t.set(img, TextureOptions::NEAREST),
            None => self.sim_tex = Some(ui.ctx().load_texture("sim", img, TextureOptions::NEAREST)),
        }
        if let Some(t) = self.sim_tex.as_ref().map(|t| t.id()) {
            // 정수 배율 (실제 픽셀 기준, 1비트 픽셀이 뭉개지지 않게). 본체를 두르면 1배도 안 들어갈 때만 화면만.
            let avail = ui.available_width();
            let ppp = ui.ctx().pixels_per_point();
            // 실제 픽셀 배율. 1pt 보다 작게는 줄이지 않는다 (Retina 에서 1배 = 반 크기라 너무 작다).
            let fit = |w: f32| ((avail * ppp) / w).floor().min(3.0 * ppp.ceil());
            let frame = self.device_frame && fit(shell::BODY_W) >= ppp.ceil();
            ui.vertical_centered(|ui| {
                if frame {
                    let px = fit(shell::BODY_W).max(ppp.ceil()) / ppp;
                    self.mouse = shell::show(ui, t, px, self.keys, egui::Vec2::ZERO);
                } else {
                    self.mouse = Buttons::default();
                    let px = fit(rt::SCREEN_W as f32).max(ppp.ceil()) / ppp;
                    ui.image((t, egui::vec2(rt::SCREEN_W as f32, rt::SCREEN_H as f32) * px));
                }
            });
        }
        if let Some(e) = &self.sim.error {
            // 첫 줄만 (전체는 콘솔에)
            ui.add_space(4.0);
            theme::inset(ui, |ui| ui.label(theme::text(ui, e.lines().next().unwrap_or_default(), Tone::Err)));
        }
        ui.add_space(8.0);
        theme::section(ui, "Stats");
        egui::Grid::new("stats").num_columns(2).show(ui, |ui| {
            theme::field(ui, "frame");
            ui.label(format!("{}", self.sim.vm().frames()));
            ui.end_row();
            theme::field(ui, "api");
            ui.label(format!("v{}", rt::api_version()));
            ui.end_row();
            theme::field(ui, "buttons");
            let held = self.keys | self.mouse;
            let names: Vec<&str> =
                shell::BTN_ALL.iter().zip(shell::BTN_NAMES).filter(|(b, _)| held.get(**b)).map(|(_, n)| n).collect();
            ui.label(if names.is_empty() {
                theme::text(ui, "--", Tone::Dim)
            } else {
                theme::text(ui, names.join(" "), Tone::Info)
            });
            ui.end_row();
            let vm = self.sim.vm();
            theme::field(ui, "lua heap");
            let kb = |b: usize| b as f32 / 1024.0;
            ui.label(format!(
                "{:>5.1} / {:.0} KB  (peak {:>5.1})",
                kb(vm.heap_used()),
                kb(vm.heap_limit()),
                kb(vm.heap_peak())
            ));
            ui.end_row();
            theme::field(ui, "lua ops");
            // 1000 단위로 센다 (runtime m42_lua.c 의 hook)
            // 최근 1초 평균 · 최대, 자리 폭 고정 (값이 프레임마다 바뀌어도 글자가 좌우로 떨리지 않게)
            let k = |v: u32| if v < 1000 { "<1k".to_string() } else { format!("{}k", v / 1000) };
            ui.label(match self.sim.ops_stats() {
                Some((avg, max)) => format!("avg {:>4}  max {:>4}", k(avg), k(max)),
                None => "--".to_string(),
            });
            ui.end_row();
        });
    }

    fn center(&mut self, ui: &mut egui::Ui) {
        if self.show_console {
            egui::Panel::bottom("console").resizable(true).default_size(160.0).frame(theme::panel_frame(ui)).show(
                ui,
                |ui| {
                    theme::section(ui, "Console");
                    egui::ScrollArea::both().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                        theme::inset(ui, |ui| {
                            for l in &self.sim.log {
                                let t = if l.err { Tone::Err } else { Tone::Normal };
                                ui.label(theme::text(ui, &l.text, t));
                            }
                        });
                    });
                },
            );
        }
        let dirty = self.sim.loaded_src.as_deref() != Some(self.editor.as_str());
        let title = if dirty { "Editor — main.lua  * (F5 to run)" } else { "Editor — main.lua" };
        theme::section(ui, title);
        egui::ScrollArea::both().show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.editor)
                    .id(editor_id())
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(30),
            );
        });
    }
}

fn editor_id() -> egui::Id {
    egui::Id::unique("editor")
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(KEY_THEME, self.palette.name.to_string());
        storage.set_string(KEY_FONT, self.font_px.to_string());
        storage.set_string(KEY_RLCD, if self.rlcd_view { "1" } else { "0" }.to_string());
        storage.set_string(KEY_FRAME, if self.device_frame { "1" } else { "0" }.to_string());
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(s) = &mut self.shot {
            s.tick(ctx);
        }
        let (f5, f8, f10) =
            ctx.input(|i| (i.key_pressed(egui::Key::F5), i.key_pressed(egui::Key::F8), i.key_pressed(egui::Key::F10)));
        if f5 {
            self.run(ctx);
        }
        if f8 {
            self.sim.paused = !self.sim.paused;
        }
        self.keys = shell::keyboard(ctx) | self.shot.as_ref().map_or(Buttons::default(), |s| s.hold);
        if f10 {
            self.sim.paused = true;
            self.sim.frame(self.keys | self.mouse);
        }
        self.sim.tick(self.keys | self.mouse, std::time::Instant::now());
        if self.sim.running() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1) / self.sim.fps);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame = theme::panel_frame(ui);
        let bar = theme::bar_frame(ui);
        let central = theme::central_frame(ui);
        egui::Panel::top("menu").frame(bar).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::bottom("status").frame(bar).show(ui, |ui| self.status_bar(ui));
        if self.show_left {
            egui::Panel::left("left")
                .resizable(true)
                .default_size(220.0)
                .frame(frame)
                .show(ui, |ui| self.left_panel(ui));
        }
        if self.show_right {
            // 최소 폭: LCD 픽셀 하나가 1pt 이상 (Retina 에서 실제 2배) 으로 들어가게. 패널 안쪽 여백 · 스크롤바 몫 30.
            let min_w = if self.device_frame { shell::BODY_W } else { rt::SCREEN_W as f32 } + 30.0;
            egui::Panel::right("right")
                .resizable(true)
                .default_size(min_w)
                .min_size(min_w)
                .frame(frame)
                .show(ui, |ui| self.right_panel(ui));
        }
        egui::CentralPanel::default().frame(central).show(ui, |ui| self.center(ui));

        let ctx = ui.ctx().clone();
        let mut about = self.about;
        theme::dialog(&ctx, "About MONO42 Studio", &mut about, "Close", |ui| {
            ui.label(concat!("MONO42 Studio v", env!("CARGO_PKG_VERSION")));
            ui.label(theme::text(ui, "RP2350B · 400×300 1-bit RLCD", Tone::Dim));
            ui.label("Made by BARAM");
            ui.add_space(4.0);
            let url = env!("CARGO_PKG_REPOSITORY");
            ui.hyperlink_to(url.trim_start_matches("https://"), url);
        });
        self.about = about;
    }
}
