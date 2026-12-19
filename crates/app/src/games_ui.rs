//! Device ▸ Device games… 창: 기기 게임 목록 (내장 · SD) 과 넣기 · 업데이트 · 지우기 · 저장 관리 (conn.rs · devfiles.rs, docs/14-device-update.md).

use crate::conn::{Conn, JobOut, Status};
use crate::devfiles as f;
use crate::project::{Cart, Project};
use crate::theme::{self, Tone};
use eframe::egui;
use mono42_proto as p;

/// 보낼 수 있는 게임 하나 (지금 프로젝트 · 예제).
pub(crate) struct Source {
    pub cart: Cart,
    pub files: Vec<(String, Vec<u8>)>,
}

impl Source {
    pub fn from_files(files: Vec<(String, Vec<u8>)>) -> Option<Self> {
        let cart: Cart = serde_json::from_slice(&files.iter().find(|(r, _)| r == "cart.json")?.1).ok()?;
        let mut files: Vec<_> = files.into_iter().filter(|(r, _)| f::device_file(r)).collect();
        files.sort_by_key(|(r, _)| (r == "cart.json", r.clone()));
        Some(Source { cart, files })
    }
}

pub struct GamesDlg {
    place: bool,
    /// 지우기 확인 중인 게임 id 와 「저장 남김」
    /// 지우기 확인 창: (게임, Keep save)
    confirm: Option<(p::GameEntry, bool)>,
    peeked: bool,
}

impl GamesDlg {
    pub fn new(conn: &Conn) -> Self {
        conn.refresh();
        GamesDlg { place: true, confirm: None, peeked: false }
    }

    /// 창을 그린다. 닫으면 false.
    pub fn ui(&mut self, ctx: &egui::Context, conn: &mut Conn, project: &Project) -> bool {
        let mut open = true;
        let mut close = false;
        // 받은 저장은 파일로 (프로젝트 폴더 · save.m42 를 먼저 보여 준다)
        let got = conn.lock().got_save.take();
        if let Some((id, data)) = got {
            let mut fd = rfd::FileDialog::new().set_file_name("save.m42");
            if project.cart.id == id {
                if let Some(d) = &project.dir {
                    fd = fd.set_directory(d);
                }
            }
            if let Some(path) = fd.save_file() {
                let r = std::fs::write(&path, &data).map(|_| format!("저장 {} B → {}", data.len(), path.display())).map_err(|e| e.to_string());
                conn.lock().last = Some(r);
            }
        }
        let (status, info, games, games_err, job, last, log) = {
            let s = conn.lock();
            (s.status(), s.info.clone(), s.games.clone(), s.games_err.clone(), s.job.clone(), s.last.clone(), s.log.clone())
        };
        // 그림 확인용: MONO42_GAMES_CONFIRM=<id> 면 목록에 나타날 때 한 번 지우기 확인 창을 연다
        if !self.peeked {
            if let Ok(want) = std::env::var("MONO42_GAMES_CONFIRM") {
                if let Some(g) = games.iter().find(|g| g.id == want) {
                    self.confirm = Some((g.clone(), false));
                    self.peeked = true;
                }
            }
        }
        let connected = status == Status::Connected;
        let files_ok = info.as_ref().is_some_and(|i| i.has(p::DEV_FLAG_FILES));
        let can = connected && files_ok && job.is_none();

        theme::window_centered(ctx, "Device games", &mut open, [720.0, 520.0], self.place, [true, false], |ui| {
            // 기기
            egui::Grid::new("devg_head").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                theme::field(ui, "device");
                ui.horizontal(|ui| {
                    match (&status, &info) {
                        (Status::Connected, Some(i)) => {
                            theme::dot(ui, true, Tone::Ok);
                            ui.label(format!("{} {}", i.model, i.version));
                            ui.label(theme::text(ui, conn.lock().port.clone(), Tone::Dim));
                        }
                        (Status::Error(e), _) => {
                            theme::dot(ui, false, Tone::Err);
                            ui.label(theme::text(ui, e, Tone::Err));
                        }
                        (st, _) => {
                            theme::dot(ui, false, Tone::Dim);
                            let s = match st {
                                Status::Off => "not connected",
                                Status::Paused => "paused — Device update window is open",
                                _ => "looking…",
                            };
                            ui.label(theme::text(ui, s, Tone::Dim));
                        }
                    }
                    if conn.enabled() {
                        if ui.add_enabled(job.is_none(), egui::Button::new("Disconnect")).on_hover_text("포트를 놓는다 (펌웨어 PC 도구를 쓸 때)").clicked() {
                            conn.set_enabled(false);
                        }
                        if ui.add_enabled(connected && job.is_none(), egui::Button::new("Refresh")).clicked() {
                            conn.refresh();
                        }
                    } else if ui.button("Connect").clicked() {
                        conn.set_enabled(true);
                    }
                });
                ui.end_row();
                if let Some(i) = &info {
                    theme::field(ui, "storage");
                    let sd = if i.has(p::DEV_FLAG_SD_READY) {
                        format!("SD {} free of {}", kb(i.sd_free_kb as u64), kb(i.sd_total_kb as u64))
                    } else {
                        "no SD card".into()
                    };
                    let bat = if i.battery == 0xFF { String::new() } else { format!(" · battery {}%{}", i.battery, if i.has(p::DEV_FLAG_CHARGING) { " (charging)" } else { "" }) };
                    ui.label(theme::text(ui, format!("{sd} · saves {} free{bat}", kb(i.lfs_free_kb as u64)), Tone::Dim));
                    ui.end_row();
                }
                // 넣기
                theme::field(ui, "install");
                ui.horizontal(|ui| {
                    // 파일은 누를 때만 읽는다 (큰 프로젝트를 매 프레임 읽지 않게)
                    let s = &project.cart;
                    match !s.id.is_empty() {
                        true => {
                            let on = games.iter().find(|g| g.id == s.id);
                            let label = match on {
                                Some(g) if g.builtin => format!("{} {} — built in (firmware)", s.id, s.version),
                                Some(g) => format!("{} {} — device has {}", s.id, s.version, g.version),
                                None => format!("{} {} — not on device", s.id, s.version),
                            };
                            ui.label(label);
                            let builtin = on.is_some_and(|g| g.builtin);
                            let btn = if on.is_some() { "Update" } else { "Install" };
                            let tip = "이 프로젝트를 SD /games/<id> 로 — 바뀐 파일만, cart.json 은 맨 끝";
                            if ui.add_enabled(can && !builtin, egui::Button::new(btn)).on_hover_text(tip).clicked() {
                                let dir = on.map(|g| g.dir.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| s.id.clone());
                                match Source::from_files(f::project_files(project)) {
                                    Some(src) => start_install(conn, &src, &dir),
                                    None => conn.lock().last = Some(Err("cart.json 을 읽지 못했다".into())),
                                }
                            }
                        }
                        false => {
                            ui.label(theme::text(ui, "this project has no cart.json", Tone::Dim));
                        }
                    }
                    ui.add_enabled_ui(can, |ui| {
                        ui.menu_button("Install example ▾", |ui| {
                            for t in crate::project::examples() {
                                let Some(s) = Source::from_files(t.files.clone()) else { continue };
                                let on = games.iter().find(|g| g.id == s.cart.id);
                                let note = match on {
                                    Some(g) if g.builtin => " (built in)".to_string(),
                                    Some(g) => format!(" (device {})", g.version),
                                    None => String::new(),
                                };
                                let b = egui::Button::new(format!("{} — {} {}{note}", s.cart.title, s.cart.id, s.cart.version));
                                if ui.add_enabled(!on.is_some_and(|g| g.builtin), b).clicked() {
                                    let dir = on.map(|g| g.dir.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| s.cart.id.clone());
                                    start_install(conn, &s, &dir);
                                    ui.close();
                                }
                            }
                        });
                    });
                });
                ui.end_row();
            });
            ui.add_space(6.0);

            // 목록
            if let Some(e) = &games_err {
                ui.label(theme::text(ui, e, Tone::Warn));
            }
            egui::ScrollArea::vertical().id_salt("devg_list").max_height(260.0).show(ui, |ui| {
                egui::Grid::new("devg_list").num_columns(7).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                    for h in ["", "ID", "TITLE", "VERSION", "SIZE", "SAVE", ""] {
                        theme::head(ui, h);
                    }
                    ui.end_row();
                    for g in &games {
                        // GB 롬 (펌웨어 56): version 이 GB · GBC, dir 은 롬 경로
                        let rom = matches!(g.version.as_str(), "GB" | "GBC");
                        let (w, t) = if g.builtin {
                            ("built-in", Tone::Dim)
                        } else if rom {
                            ("GB ROM", Tone::Warn)
                        } else if g.place == p::WHERE_FLASH {
                            ("FLASH", Tone::Ok)
                        } else {
                            ("SD", Tone::Info)
                        };
                        ui.label(theme::text(ui, w, t));
                        let id = if g.running { format!("▶ {}", g.id) } else { g.id.clone() };
                        ui.label(theme::text(ui, id, if g.running { Tone::Ok } else { Tone::Normal }));
                        ui.label(&g.title);
                        let newer = project.cart.id == g.id && !g.builtin && project.cart.version != g.version;
                        ui.label(theme::text(ui, &g.version, if newer { Tone::Warn } else { Tone::Normal }))
                            .on_hover_text(if newer { "Studio 프로젝트와 버전이 다르다" } else { "" });
                        ui.label(theme::text(ui, bytes(g.size as u64), Tone::Dim));
                        ui.label(theme::text(ui, if g.has_save { format!("{} B", g.save_size) } else { "—".into() }, Tone::Dim));
                        ui.horizontal(|ui| {
                            let free = can && !g.running;
                            if ui.add_enabled(can && g.has_save, egui::Button::new("Get save")).on_hover_text("저장을 PC 파일로 (save.m42)").clicked() {
                                let id = g.id.clone();
                                conn.job(
                                    format!("get save {id}"),
                                    Box::new(move |l, _| {
                                        let d = f::save_get(l, &id)?.ok_or("저장이 없다")?;
                                        Ok(JobOut { msg: format!("{} B 받음", d.len()), save: Some((id, d)), ..Default::default() })
                                    }),
                                );
                            }
                            if ui.add_enabled(free, egui::Button::new("Put save")).on_hover_text("PC 의 save.m42 (GB 롬은 .sav) 를 기기 저장으로 (32 KB 까지)").clicked() {
                                let mut fd = rfd::FileDialog::new().add_filter("save", &["m42"]);
                                if project.cart.id == g.id {
                                    if let Some(d) = &project.dir {
                                        fd = fd.set_directory(d);
                                    }
                                }
                                if let Some(path) = fd.pick_file() {
                                    match std::fs::read(&path) {
                                        Ok(d) => {
                                            let id = g.id.clone();
                                            conn.job(
                                                format!("put save {id}"),
                                                Box::new(move |l, _| f::save_put(l, &id, &d).map(|_| JobOut { msg: format!("{} B 보냄", d.len()), ..Default::default() })),
                                            );
                                        }
                                        Err(e) => conn.lock().last = Some(Err(e.to_string())),
                                    }
                                }
                            }
                            if ui.add_enabled(free && g.has_save, egui::Button::new("Delete save")).clicked() {
                                let id = g.id.clone();
                                conn.job(format!("delete save {id}"), Box::new(move |l, _| f::save_del(l, &id).map(|_| JobOut { msg: "지움".into(), ..Default::default() })));
                            }
                            if !g.builtin && ui.add_enabled(free, egui::Button::new("Delete")).on_hover_text(if rom {
                                "롬 파일과 .sav 를 지운다"
                            } else if g.place == p::WHERE_FLASH {
                                "플래시에서 이 게임을 지운다"
                            } else {
                                "SD 에서 이 게임을 지운다"
                            }).clicked() {
                                self.confirm = Some((g.clone(), false));
                            }
                        });
                        ui.end_row();
                    }
                });
            });
            ui.add_space(6.0);
            if let Some((name, x, now)) = &job {
                ui.add(egui::ProgressBar::new(*x).text(format!("{name}: {now}")));
            }
            match &last {
                Some(Ok(s)) => {
                    ui.label(theme::text(ui, s, Tone::Ok));
                }
                Some(Err(e)) => {
                    ui.label(theme::text(ui, e, Tone::Err));
                }
                None => {}
            }
            egui::CollapsingHeader::new(theme::text(ui, "DEVICE LOG", Tone::Dim)).id_salt("devg_log").default_open(false).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("devg_log_s").max_height(110.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in &log {
                        ui.label(theme::text(ui, l, Tone::Dim));
                    }
                });
            });
            ui.add_space(4.0);
            if ui.button("Close").clicked() {
                close = true;
            }
        });
        // 지우기 확인 (작은 모달)
        if let Some((g, keep)) = &mut self.confirm {
            let rom = g.version.starts_with("GB");
            let ans = theme::confirm(ctx, "Delete game", "Delete", |ui| {
                ui.label(format!("Delete \"{}\" from the device?", g.title));
                let at = if rom {
                    format!("GB ROM  {}", g.dir)
                } else if g.place == p::WHERE_FLASH {
                    format!("FLASH  /flash/games/{}", g.dir)
                } else {
                    format!("SD  /games/{}", g.dir)
                };
                ui.label(theme::text(ui, at, Tone::Dim));
                if g.has_save {
                    ui.add_space(6.0);
                    ui.checkbox(keep, format!("Keep save ({})", bytes(g.save_size as u64)));
                }
            });
            match ans {
                Some(true) => {
                    let (g, keep) = self.confirm.take().unwrap();
                    let keep = keep && g.has_save;
                    let id = g.id;
                    // 같은 id 가 여러 자리에 있을 수 있어 자리를 밝힌다 (펌웨어 64 전이면 빼고)
                    let place = conn.lock().info.as_ref().is_some_and(|i| i.has(p::DEV_FLAG_FLASH_GAMES)).then_some(g.place);
                    conn.job(format!("delete {id}"), Box::new(move |l, _| f::game_rm(l, &id, keep, place).map(|_| JobOut { msg: "지움".into(), ..Default::default() })));
                }
                Some(false) => self.confirm = None,
                None => {}
            }
        }
        self.place = false;
        open && !close
    }
}

pub(crate) fn start_install(conn: &Conn, s: &Source, dir: &str) {
    let files = s.files.clone();
    let dir = format!("/games/{dir}");
    let id = s.cart.id.clone();
    conn.job(
        format!("install {id}"),
        Box::new(move |l, prog| {
            let t0 = std::time::Instant::now();
            let r = f::install(l, &dir, &files, prog)?;
            Ok(JobOut {
                msg: format!(
                    "{dir}: 보냄 {} ({}), 같음 {}, 지움 {} — {:.1} s",
                    r.sent,
                    bytes(r.bytes as u64),
                    r.same,
                    r.removed,
                    t0.elapsed().as_secs_f32()
                ),
                ..Default::default()
            })
        }),
    );
}

/// 바이트 → "740 B" · "12 KB" · "3.4 MB".
fn bytes(b: u64) -> String {
    if b < 1024 {
        format!("{b} B")
    } else {
        kb(b / 1024)
    }
}

/// KB → "12 KB" · "3.4 MB" · "29.7 GB".
fn kb(k: u64) -> String {
    if k >= 1024 * 1024 {
        format!("{:.1} GB", k as f64 / 1024.0 / 1024.0)
    } else if k >= 1024 {
        format!("{:.1} MB", k as f64 / 1024.0)
    } else {
        format!("{k} KB")
    }
}
