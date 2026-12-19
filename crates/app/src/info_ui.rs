//! Device ▸ Device info…: 기기 모델 · 판 · 기능 · 부품 (펌웨어 66 DEV_INFO 178 B · DEV_HW).
//! 기능 (flags) 은 UI 를 켜고 끄는 근거 — 모델 이름 · 번호로 나누지 않는다. docs/14-device-update.md 「기기 정보」.

use eframe::egui;
use mono42_proto as p;

use crate::conn::{Conn, Status};
use crate::theme::{self, Tone};

/// 켜진 기능 이름 (flags)
pub fn features(i: &p::DevInfo) -> Vec<&'static str> {
    const F: [(u32, &str); 15] = [
        (p::DEV_FLAG_BOOTLOADER, "BOOT"),
        (p::DEV_FLAG_FW_UPDATE, "FW_UPDATE"),
        (p::DEV_FLAG_FILES, "FILES"),
        (p::DEV_FLAG_GAME, "GAME"),
        (p::DEV_FLAG_SD_READY, "SD"),
        (p::DEV_FLAG_GAME_RUNNING, "RUNNING"),
        (p::DEV_FLAG_CHARGING, "CHARGING"),
        (p::DEV_FLAG_HOST, "HOST"),
        (p::DEV_FLAG_INPUT, "INPUT"),
        (p::DEV_FLAG_MIRROR, "MIRROR"),
        (p::DEV_FLAG_FLASH_GAMES, "FLASH"),
        (p::DEV_FLAG_RAM_RUN, "RAM"),
        (p::DEV_FLAG_HW_INFO, "HW_INFO"),
        (p::DEV_FLAG_BLE, "BLE"),
        (p::DEV_FLAG_WIFI, "WIFI"),
    ];
    F.iter().filter(|(b, _)| i.has(*b)).map(|(_, n)| *n).collect()
}

pub struct InfoDlg {
    place: bool,
}

impl InfoDlg {
    pub fn new(conn: &Conn) -> Self {
        conn.refresh();
        InfoDlg { place: true }
    }

    /// 창을 그린다. 닫으면 false.
    pub fn ui(&mut self, ctx: &egui::Context, conn: &mut Conn) -> bool {
        let mut open = true;
        let (status, port, info, hw) = {
            let s = conn.lock();
            (s.status(), s.port.clone(), s.info.clone(), s.hw.clone())
        };
        let connected = status == Status::Connected;
        theme::window_centered(ctx, "Device info", &mut open, [560.0, 480.0], self.place, [true, false], |ui| {
            egui::Grid::new("devinfo_head").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                theme::field(ui, "device");
                ui.horizontal(|ui| {
                    match (&status, &info) {
                        (Status::Connected, Some(i)) => {
                            theme::dot(ui, true, Tone::Ok);
                            ui.label(format!("{} {}", i.model, i.version));
                            ui.label(theme::text(ui, &port, Tone::Dim));
                        }
                        (Status::Error(e), _) => {
                            theme::dot(ui, false, Tone::Err);
                            ui.label(theme::text(ui, e, Tone::Err));
                        }
                        _ => {
                            theme::dot(ui, false, Tone::Dim);
                            ui.label(theme::text(ui, if conn.enabled() { "looking…" } else { "not connected" }, Tone::Dim));
                        }
                    }
                    if !conn.enabled() {
                        if ui.button("Connect").clicked() {
                            conn.set_enabled(true);
                        }
                    } else if ui.add_enabled(connected, egui::Button::new("Refresh")).clicked() {
                        conn.refresh();
                    }
                });
                ui.end_row();
                let Some(i) = info.as_ref().filter(|_| connected) else { return };
                theme::field(ui, "model");
                ui.label(if i.model_id == 0 {
                    theme::text(ui, "unknown (firmware before 66)", Tone::Dim)
                } else {
                    theme::text(ui, format!("{} · id {}", i.model, i.model_id), Tone::Normal)
                });
                ui.end_row();
                theme::field(ui, "board rev");
                ui.label(if i.hw_rev == 0 {
                    theme::text(ui, "unknown", Tone::Dim)
                } else {
                    theme::text(ui, format!("{} (from {})", i.hw_rev, p::hw_rev_src_name(i.hw_rev_src)), Tone::Normal)
                });
                ui.end_row();
                theme::field(ui, "serial");
                ui.label(if i.serial.is_empty() {
                    theme::text(ui, "none (no factory record)", Tone::Dim)
                } else {
                    theme::text(ui, &i.serial, Tone::Normal)
                })
                .on_hover_text("공장 설정 (플래시 끝 4 KB) 에 생산 때 써 둔 일련번호 — 펌웨어 66 7절");
                ui.end_row();
                theme::field(ui, "chip uid");
                ui.label(i.uid_hex());
                ui.end_row();
                theme::field(ui, "runtime");
                ui.label(format!("{} · API {} · {}×{} · {} fps · Lua heap {} KB (SRAM {} KB)", i.runtime_rev, i.api, i.screen_w, i.screen_h, i.fps, i.lua_heap_kb, i.lua_sram_kb));
                ui.end_row();
                theme::field(ui, "features");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    for f in features(i) {
                        ui.label(theme::text(ui, f, Tone::Info));
                    }
                })
                .response
                .on_hover_text(format!("flags 0x{:08X} — Studio 는 이 기능 표시로만 메뉴 · 단추를 켜고 끈다", i.flags));
                ui.end_row();
            });
            let Some(i) = info.as_ref().filter(|_| connected) else { return };
            ui.add_space(10.0);
            theme::field(ui, "parts");
            match &hw {
                None if !i.has(p::DEV_FLAG_HW_INFO) => {
                    ui.label(theme::text(ui, "기기 펌웨어가 부품 목록 (DEV_HW, 펌웨어 66) 전이다", Tone::Dim));
                }
                None => {
                    ui.label(theme::text(ui, "reading…", Tone::Dim));
                }
                Some(h) => {
                    egui::Grid::new("devinfo_parts").num_columns(4).spacing([16.0, 4.0]).striped(true).show(ui, |ui| {
                        for t in ["PART", "CHIP", "STATE", ""] {
                            ui.label(theme::text(ui, t, Tone::Dim));
                        }
                        ui.end_row();
                        for pt in &h.parts {
                            ui.label(pt.kind_name());
                            ui.label(&pt.name).on_hover_text(format!("chip {} · rev {} · attr 0x{:08X}", pt.chip, pt.rev, pt.attr));
                            let tone = match pt.state {
                                p::HW_STATE_OK => Tone::Ok,
                                p::HW_STATE_FAIL => Tone::Err,
                                p::HW_STATE_UNKNOWN => Tone::Warn,
                                _ => Tone::Dim,
                            };
                            let tip = match pt.state {
                                p::HW_STATE_OK => "펌웨어가 확인함 (응답함)",
                                p::HW_STATE_FAIL => "있어야 하는데 응답 없음",
                                p::HW_STATE_UNKNOWN => "기판에 있지만 펌웨어가 아직 다루지 않음",
                                _ => "이 모델에 없음",
                            };
                            ui.label(theme::text(ui, pt.state_name(), tone)).on_hover_text(tip);
                            ui.label(theme::text(ui, pt.attr_text(), Tone::Dim));
                            ui.end_row();
                        }
                    });
                }
            }
        });
        self.place = false;
        open
    }
}
