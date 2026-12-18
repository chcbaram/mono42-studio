//! Studio 안 터미널 패널 (아래 패널 TERMINAL 탭): 프로젝트 폴더에서 Claude Code 를 켠다.
//!
//! - PTY: `portable-pty` (macOS · Linux pty, Windows ConPTY). 프로그램은 `terminal::script` 와 같은 스크립트
//!   (claude 찾기 → 실행 → 끝나면 셸).
//! - 화면 해석: `vt100` (글자 격자 · 색 · 넓은 글자 · 스크롤 기록). 읽는 스레드가 출력을 넣고 화면을 깨운다.
//! - 그리기: egui 로 칸마다. 상자 선(─│╭╮…)은 글꼴 대신 선으로 그려 줄 사이가 끊기지 않게.
//! - 입력: 키 → 터미널 바이트, 붙여넣기(bracketed paste), **한글 IME** (조합 중 글자는 커서 자리에 밑줄로 보이고,
//!   확정되면 보낸다), 마우스 끌어 고르기 + 복사, 휠로 스크롤 기록.
//! - 프로그램이 묻는 것(커서 위치 · 장치 속성 · 배경색)에 답한다 — Claude Code 같은 TUI 가 기다린다.
//!
//! 자세한 것: `docs/08-terminal.md`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use portable_pty::{CommandBuilder, MasterPty, PtySize};

fn nz(v: u16) -> std::num::NonZeroU16 {
    std::num::NonZeroU16::new(v.max(1)).unwrap_or(std::num::NonZeroU16::MIN)
}

/// 스크롤 기록 줄 수.
const SCROLLBACK: usize = 5000;
pub const BG: Color32 = Color32::from_rgb(0x18, 0x18, 0x18);
const FG: Color32 = Color32::from_rgb(0xd4, 0xd4, 0xd4);
const SEL: Color32 = Color32::from_rgba_premultiplied(0x30, 0x50, 0x80, 0xa0);

/// ANSI 16색 (VS Code 터미널과 비슷하게).
const ANSI: [(u8, u8, u8); 16] = [
    (0x00, 0x00, 0x00),
    (0xcd, 0x31, 0x31),
    (0x0d, 0xbc, 0x79),
    (0xe5, 0xe5, 0x10),
    (0x24, 0x72, 0xc8),
    (0xbc, 0x3f, 0xbc),
    (0x11, 0xa8, 0xcd),
    (0xe5, 0xe5, 0xe5),
    (0x66, 0x66, 0x66),
    (0xf1, 0x4c, 0x4c),
    (0x23, 0xd1, 0x8b),
    (0xf5, 0xf5, 0x43),
    (0x3b, 0x8e, 0xea),
    (0xd6, 0x70, 0xd6),
    (0x29, 0xb8, 0xdb),
    (0xff, 0xff, 0xff),
];

pub fn idx_color(i: u8) -> Color32 {
    match i {
        0..=15 => {
            let (r, g, b) = ANSI[i as usize];
            Color32::from_rgb(r, g, b)
        }
        16..=231 => {
            let v = [0u8, 95, 135, 175, 215, 255];
            let i = i - 16;
            Color32::from_rgb(v[(i / 36) as usize], v[(i / 6 % 6) as usize], v[(i % 6) as usize])
        }
        _ => {
            let g = 8 + 10 * (i - 232);
            Color32::from_gray(g)
        }
    }
}

fn color(c: vt100::Color, default: Color32, bold: bool) -> Color32 {
    match c {
        vt100::Color::Default => default,
        vt100::Color::Idx(i) if bold && i < 8 => idx_color(i + 8),
        vt100::Color::Idx(i) => idx_color(i),
        vt100::Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
    }
}

/// 프로그램의 물음에 답할 것을 모은다 (읽는 스레드가 PTY 로 돌려보낸다).
#[derive(Default)]
pub struct Replies {
    pub out: Vec<u8>,
    pub title: String,
}

impl vt100::Callbacks for Replies {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        _i2: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        let p0 = params.first().and_then(|p| p.first()).copied().unwrap_or(0);
        match (i1, c, p0) {
            // 커서 위치 (DSR 6)
            (None, 'n', 6) => {
                let (r, col) = screen.cursor_position();
                self.out.extend_from_slice(format!("\x1b[{};{}R", r + 1, col + 1).as_bytes());
            }
            // 상태 (DSR 5): 정상
            (None, 'n', 5) => self.out.extend_from_slice(b"\x1b[0n"),
            // 장치 속성 (DA1): VT220 + ANSI 색
            (None, 'c', 0) => self.out.extend_from_slice(b"\x1b[?62;22c"),
            // DA2
            (Some(b'>'), 'c', 0) => self.out.extend_from_slice(b"\x1b[>1;10;0c"),
            _ => {}
        }
    }

    fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
        // 글자색 · 배경색 물음 (OSC 10 / 11 ;?) → 밝은 · 어두운 테마를 고르는 데 쓴다
        if params.len() >= 2 && params[1] == b"?" {
            let c = match params[0] {
                b"10" => FG,
                b"11" => BG,
                _ => return,
            };
            let h = |v: u8| format!("{v:02x}{v:02x}");
            let s =
                format!("\x1b]{};rgb:{}/{}/{}\x1b\\", String::from_utf8_lossy(params[0]), h(c.r()), h(c.g()), h(c.b()));
            self.out.extend_from_slice(s.as_bytes());
        }
    }

    fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
        self.title = String::from_utf8_lossy(title).into_owned();
    }
}

type Parser = vt100::Parser<Replies>;

struct Shared {
    parser: Parser,
    exited: bool,
}

pub struct Term {
    shared: Arc<Mutex<Shared>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    /// pty (Claude Code) 면 있음. 기기 CLI (시리얼) 면 None.
    master: Option<Box<dyn MasterPty + Send>>,
    child: Option<Box<dyn portable_pty::Child + Send + Sync>>,
    size: (u16, u16),
    pub dir: PathBuf,
    /// 조합 중인 한글 (IME preedit).
    preedit: String,
    /// 고른 범위 (줄, 칸) — 시작, 끝. 화면(스크롤 반영) 좌표.
    sel: Option<((u16, u16), (u16, u16))>,
    /// 파일을 끌고 터미널 위에 있음 (안내 표시).
    drop_hover: bool,
}

/// Claude Code 의 그림 붙여넣기 키 (code.claude.com interactive-mode: macOS · Linux Ctrl+V, Windows Alt+V).
const PASTE_IMAGE_KEY: &[u8] = if cfg!(windows) { b"\x1bv" } else { b"\x16" };

/// 붙여넣기 바이트: 줄바꿈은 CR, 프로그램이 원하면 bracketed paste 로 감싼다.
fn paste_bytes(t: &str, bracketed: bool) -> Vec<u8> {
    let t = t.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        [b"\x1b[200~".as_slice(), t.as_bytes(), b"\x1b[201~"].concat()
    } else {
        t.into_bytes()
    }
}

/// 끌어 놓은 파일 경로를 셸에 넣는 꼴로. macOS · Linux: 터미널 앱처럼 특수 문자 앞에 `\`. Windows: 빈칸 등이 있으면 `"…"`.
fn quote_path(p: &Path) -> String {
    let s = p.display().to_string();
    if cfg!(windows) {
        return if s.contains([' ', '&', '(', ')', '^', ';', ',']) { format!("\"{s}\"") } else { s };
    }
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        let plain = c.is_alphanumeric() || "/._-+,:@%~=".contains(c) || !c.is_ascii();
        if !plain {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// 실행할 프로그램. `MONO42_TERM_CMD` 가 있으면 그것 (개발 · 시험용), 아니면 Claude Code 스크립트.
fn command(dir: &Path, prompt: Option<&str>) -> Result<CommandBuilder, String> {
    let mut cmd = if let Ok(c) = std::env::var("MONO42_TERM_CMD") {
        let mut b = CommandBuilder::new(if cfg!(windows) { "cmd" } else { "/bin/bash" });
        b.args(if cfg!(windows) { ["/c", c.as_str()] } else { ["-c", c.as_str()] });
        b
    } else {
        crate::terminal::pty_command(dir, prompt)?
    };
    cmd.cwd(dir);
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("TERM_PROGRAM", "MONO42-Studio");
    // Finder 에서 켠 앱은 LANG 이 없을 수 있다 → 한글이 깨지지 않게 UTF-8
    if std::env::var("LANG").map_or(true, |l| !l.to_uppercase().contains("UTF")) {
        cmd.env("LANG", "en_US.UTF-8");
    }
    Ok(cmd)
}

impl Term {
    pub fn spawn(dir: &Path, prompt: Option<&str>, ctx: egui::Context, rows: u16, cols: u16) -> Result<Self, String> {
        let pty = portable_pty::native_pty_system();
        let size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };
        let pair = pty.openpty(size).map_err(|e| format!("pty: {e}"))?;
        let child = pair.slave.spawn_command(command(dir, prompt)?).map_err(|e| format!("spawn: {e}"))?;
        drop(pair.slave);
        let reader = pair.master.try_clone_reader().map_err(|e| format!("pty reader: {e}"))?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> =
            Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| format!("pty writer: {e}"))?));
        let shared = Arc::new(Mutex::new(Shared {
            parser: vt100::Parser::new_with_callbacks(nz(rows), nz(cols), SCROLLBACK, Replies::default()),
            exited: false,
        }));
        start_reader(&shared, &writer, Box::new(reader), ctx, false)?;
        Ok(Self {
            shared,
            writer,
            master: Some(pair.master),
            child: Some(child),
            size: (rows, cols),
            dir: dir.to_path_buf(),
            preedit: String::new(),
            sel: None,
            drop_hover: false,
        })
    }

    /// 기기 CLI: 시리얼 포트 (MONO42 CDC 0) 를 터미널 화면에 붙인다. 포트가 사라지면 (리셋 · 뽑음) `exited`.
    pub fn open_serial(port: &str, ctx: egui::Context, rows: u16, cols: u16) -> Result<Self, String> {
        let sp = serialport::new(port, 115_200).timeout(std::time::Duration::from_millis(50)).open().map_err(|e| format!("{port}: {e}"))?;
        let reader = sp.try_clone().map_err(|e| format!("{port}: {e}"))?;
        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(Box::new(sp)));
        let shared = Arc::new(Mutex::new(Shared {
            parser: vt100::Parser::new_with_callbacks(nz(rows), nz(cols), SCROLLBACK, Replies::default()),
            exited: false,
        }));
        start_reader(&shared, &writer, Box::new(reader), ctx, true)?;
        Ok(Self {
            shared,
            writer,
            master: None,
            child: None,
            size: (rows, cols),
            dir: PathBuf::from(port),
            preedit: String::new(),
            sel: None,
            drop_hover: false,
        })
    }

    pub fn write(&self, bytes: &[u8]) {
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        let _ = w.write_all(bytes);
        let _ = w.flush();
    }

    /// 프로그램이 끝났나.
    pub fn exited(&mut self) -> bool {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).exited || self.child.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))))
    }

    pub fn title(&self) -> String {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).parser.callbacks().title.clone()
    }

    /// 지금 화면 글자 (시험용).
    #[cfg(test)]
    pub fn contents(&self) -> String {
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).parser.screen().contents()
    }

    fn resize(&mut self, rows: u16, cols: u16) {
        if (rows, cols) == self.size || rows == 0 || cols == 0 {
            return;
        }
        self.size = (rows, cols);
        if let Some(m) = &self.master {
            let _ = m.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
        }
        self.shared.lock().unwrap_or_else(|e| e.into_inner()).parser.screen_mut().set_size(nz(rows), nz(cols));
        self.sel = None;
    }

    /// 패널을 그리고 입력을 처리한다. `id` 로 키보드를 잡는다 (눌러서 잡고, 바깥을 누르면 놓는다).
    pub fn ui(&mut self, ui: &mut egui::Ui, id: egui::Id) {
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        let cw = ui.ctx().fonts_mut(|f| f.glyph_width(&font, 'M')).max(1.0);
        let chh = ui.ctx().fonts_mut(|f| f.row_height(&font)).ceil().max(1.0);
        let avail = ui.available_size();
        // 키보드 초점은 이 `id` 의 위젯이 프레임마다 있어야 유지된다 (egui: 초점 위젯이 안 보이면 초점을 푼다).
        // allocate_exact_size 의 자동 id 로는 request_focus(id) 가 다음 프레임에 풀려 글자가 들어가지 않았다.
        let (_, rect) = ui.allocate_space(avail);
        let resp = ui.interact(rect, id, egui::Sense::click_and_drag());
        let rect = Rect::from_min_size(crate::shell::snap(ui, rect.min), rect.size());
        let inner = rect.shrink(4.0);
        let rows = ((inner.height() / chh).floor() as u16).max(2);
        let cols = ((inner.width() / cw).floor() as u16).max(10);
        self.resize(rows, cols);

        // 키보드 잡기 · 놓기
        if resp.clicked() || resp.drag_started() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let focused = ui.memory(|m| m.has_focus(id));
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true },
                )
            });
            if ui.input(|i| i.pointer.any_pressed()) && !resp.hovered() {
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        }

        // 파일 끌어 놓기 → 경로를 입력 (macOS 터미널처럼 빈칸 등은 \ 로). Claude Code 는 그림 경로를 그림으로 붙인다
        let over = ui.input(|i| i.pointer.latest_pos()).is_none_or(|p| rect.contains(p));
        let dropped: Vec<PathBuf> = ui.input(|i| {
            i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect()
        });
        let mut drop_text = None;
        if over && !dropped.is_empty() {
            drop_text = Some(dropped.iter().map(|p| quote_path(p)).collect::<Vec<_>>().join(" ") + " ");
            ui.memory_mut(|m| m.request_focus(id));
        }
        self.drop_hover = over && ui.input(|i| !i.raw.hovered_files.is_empty());

        let cell_at = |p: Pos2| -> (u16, u16) {
            let c = ((p.x - inner.min.x) / cw).floor().clamp(0.0, (cols - 1) as f32) as u16;
            let r = ((p.y - inner.min.y) / chh).floor().clamp(0.0, (rows - 1) as f32) as u16;
            (r, c)
        };
        // 마우스로 고르기
        if resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() {
                let c = cell_at(p);
                self.sel = Some((c, c));
            }
        } else if resp.dragged() {
            if let (Some(p), Some((a, _))) = (resp.interact_pointer_pos(), self.sel) {
                self.sel = Some((a, cell_at(p)));
            }
        } else if resp.clicked() {
            self.sel = None;
        }

        let mut out: Vec<u8> = Vec::new();
        let mut copy = None;
        if let Some(t) = &drop_text {
            let paste_mode = self.shared.lock().unwrap_or_else(|e| e.into_inner()).parser.screen().bracketed_paste();
            out.extend(paste_bytes(t, paste_mode));
        }
        {
            let mut sh = self.shared.lock().unwrap_or_else(|e| e.into_inner());
            // 휠: 스크롤 기록
            if resp.hovered() {
                let dy = ui.input(|i| i.smooth_scroll_delta.y);
                if dy != 0.0 {
                    let cur = sh.parser.screen().scrollback() as i64;
                    let lines = (dy / chh).round() as i64;
                    let n = (cur + lines).max(0) as usize;
                    sh.parser.screen_mut().set_scrollback(n);
                }
            }
            if focused {
                let screen = sh.parser.screen();
                let (app_cursor, paste_mode) = (screen.application_cursor(), screen.bracketed_paste());
                let sel_text = self.sel.map(|(a, b)| {
                    let (s, e) = if a <= b { (a, b) } else { (b, a) };
                    screen.contents_between(s.0, s.1, e.0, e.1 + 1)
                });
                let events = ui.input(|i| i.events.clone());
                for ev in events {
                    match ev {
                        egui::Event::Text(t) => out.extend_from_slice(t.as_bytes()),
                        egui::Event::Ime(egui::ImeEvent::Preedit { text, .. }) => self.preedit = text,
                        egui::Event::Ime(egui::ImeEvent::Commit(t)) => {
                            self.preedit.clear();
                            out.extend_from_slice(t.as_bytes());
                        }
                        egui::Event::Paste(t) => out.extend(paste_bytes(&t, paste_mode)),
                        // 클립보드에 그림만 있을 때 (⌘V · Windows · Linux 의 Ctrl+V): 터미널로는 그림을 보낼 수 없으니
                        // Claude Code 의 "그림 붙여넣기" 키를 보낸다 → Claude Code 가 클립보드에서 직접 읽는다
                        egui::Event::PasteImage(_) => out.extend_from_slice(PASTE_IMAGE_KEY),
                        // ⌘C (macOS) · Ctrl+C (Windows · Linux 는 egui 가 Copy 로 준다): 고른 게 있으면 복사, 없으면 ^C
                        egui::Event::Copy => match &sel_text {
                            Some(t) if !t.is_empty() => copy = Some(t.clone()),
                            _ if !cfg!(target_os = "macos") => out.push(0x03),
                            _ => {}
                        },
                        egui::Event::Cut if !cfg!(target_os = "macos") => out.push(0x18),
                        egui::Event::Key { key, pressed: true, modifiers, .. } => {
                            if let Some(b) = key_bytes(key, modifiers, app_cursor) {
                                out.extend_from_slice(&b);
                            }
                        }
                        _ => {}
                    }
                }
                if !out.is_empty() {
                    // 입력하면 맨 아래로, 고르기는 풀기
                    sh.parser.screen_mut().set_scrollback(0);
                    self.sel = None;
                }
            }
        }
        if let Some(t) = copy {
            ui.ctx().copy_text(t);
        }
        if !out.is_empty() {
            self.write(&out);
        }

        self.paint(ui, rect, inner, &font, cw, chh, focused);
        if focused {
            // IME 를 켜고 후보 창이 커서 옆에 뜨게
            let (r, c) = self.shared.lock().unwrap_or_else(|e| e.into_inner()).parser.screen().cursor_position();
            let cur = Rect::from_min_size(inner.min + Vec2::new(c as f32 * cw, r as f32 * chh), Vec2::new(1.0, chh));
            ui.ctx().output_mut(|o| {
                o.ime = Some(egui::output::IMEOutput {
                    purpose: egui::IMEPurpose::Terminal,
                    rect,
                    cursor_rect: cur,
                    should_interrupt_composition: false,
                })
            });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(&self, ui: &egui::Ui, rect: Rect, inner: Rect, font: &egui::FontId, cw: f32, chh: f32, focused: bool) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, BG);
        let sh = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        let screen = sh.parser.screen();
        let (rows, cols) = screen.size();
        let (rows, cols) = (rows.get(), cols.get());
        let at = |r: u16, c: u16| inner.min + Vec2::new(c as f32 * cw, r as f32 * chh);
        let sel = self.sel.map(|(a, b)| if a <= b { (a, b) } else { (b, a) });
        let in_sel = |r: u16, c: u16| sel.is_some_and(|(s, e)| (r, c) >= s && (r, c) <= e);

        for r in 0..rows {
            // 바탕 · 고르기
            for c in 0..cols {
                let Some(cell) = screen.cell(r, c) else { continue };
                let (fg, bg) = cell_colors(cell);
                let w = if cell.is_wide() { 2.0 } else { 1.0 };
                if bg != BG {
                    painter.rect_filled(Rect::from_min_size(at(r, c), Vec2::new(cw * w, chh)), 0.0, bg);
                }
                if in_sel(r, c) {
                    painter.rect_filled(Rect::from_min_size(at(r, c), Vec2::new(cw * w, chh)), 0.0, SEL);
                }
                let _ = fg;
            }
            // 글자: 같은 색 좁은 글자는 이어서 한 번에, 넓은 글자(한글)는 두 칸 자리에 하나씩
            let mut run = String::new();
            let mut run_at = 0u16;
            let mut run_col = FG;
            let flush = |run: &mut String, run_at: u16, col: Color32| {
                if !run.trim().is_empty() {
                    painter.text(at(r, run_at), egui::Align2::LEFT_TOP, run.as_str(), font.clone(), col);
                }
                run.clear();
            };
            for c in 0..cols {
                let Some(cell) = screen.cell(r, c) else { continue };
                if cell.is_wide_continuation() {
                    continue;
                }
                let (fg, _) = cell_colors(cell);
                let s = cell.contents();
                let ch = s.chars().next().unwrap_or(' ');
                if let Some(lines) = box_lines(ch) {
                    flush(&mut run, run_at, run_col);
                    draw_box(&painter, Rect::from_min_size(at(r, c), Vec2::new(cw, chh)), lines, fg);
                    run_at = c + 1;
                    continue;
                }
                if cell.is_wide() {
                    flush(&mut run, run_at, run_col);
                    painter.text(at(r, c) + Vec2::new(cw, 0.0), egui::Align2::CENTER_TOP, s, font.clone(), fg);
                    run_at = c + 2;
                    continue;
                }
                if fg != run_col || run.is_empty() {
                    flush(&mut run, run_at, run_col);
                    run_at = c;
                    run_col = fg;
                }
                run.push_str(if s.is_empty() { " " } else { s });
                if cell.underline() {
                    let p = at(r, c) + Vec2::new(0.0, chh - 1.5);
                    painter.hline(p.x..=p.x + cw, p.y, Stroke::new(1.0, fg));
                }
            }
            flush(&mut run, run_at, run_col);
        }

        // 커서 · 조합 중 글자
        if screen.scrollback() == 0 && !screen.hide_cursor() {
            let (r, c) = screen.cursor_position();
            let p = at(r, c);
            if !self.preedit.is_empty() {
                let g = painter.layout_no_wrap(self.preedit.clone(), font.clone(), FG);
                let w = g.size().x.max(cw);
                painter.rect_filled(Rect::from_min_size(p, Vec2::new(w, chh)), 0.0, BG);
                painter.galley(p, g, FG);
                painter.hline(p.x..=p.x + w, p.y + chh - 1.5, Stroke::new(1.5, FG));
            } else if focused {
                painter.rect_filled(Rect::from_min_size(p, Vec2::new(cw, chh)), 0.0, FG.gamma_multiply(0.7));
                if let Some(cell) = screen.cell(r, c) {
                    let s = cell.contents();
                    if !s.is_empty() {
                        painter.text(p, egui::Align2::LEFT_TOP, s, font.clone(), BG);
                    }
                }
            } else {
                painter.rect_stroke(
                    Rect::from_min_size(p, Vec2::new(cw, chh)).shrink(0.5),
                    0.0,
                    Stroke::new(1.0, FG.gamma_multiply(0.6)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if screen.scrollback() > 0 {
            let t = format!("↑ {} 줄 위 (휠로 내리기)", screen.scrollback());
            painter.text(
                rect.right_top() + Vec2::new(-8.0, 4.0),
                egui::Align2::RIGHT_TOP,
                t,
                font.clone(),
                idx_color(11),
            );
        }
        if self.drop_hover {
            // 파일을 끌고 있음: 테두리 · 안내
            let accent = idx_color(12);
            painter.rect_filled(rect, 0.0, BG.gamma_multiply(0.6));
            painter.rect_stroke(rect.shrink(2.0), 4.0, Stroke::new(2.0, accent), egui::StrokeKind::Inside);
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "놓으면 파일 경로를 입력 (그림이면 Claude Code 가 그림으로 붙인다)",
                font.clone(),
                accent,
            );
        }
    }
}

/// 읽는 스레드: 받은 바이트를 화면 (vt100) 에 넣고, 터미널이 보낼 답 (커서 위치 등) 은 바로 쓴다.
/// 시리얼은 기다리다 시간이 다 되면 TimedOut 을 주므로 그것은 끝이 아니다.
/// `lf_cr`: 줄바꿈 (LF) 만 오면 줄 앞으로도 (기기 CLI 는 "\n" 만 보낸다 — 터미널 앱의 "LF 에 CR 붙이기")
fn start_reader(
    shared: &Arc<Mutex<Shared>>,
    writer: &Arc<Mutex<Box<dyn Write + Send>>>,
    mut reader: Box<dyn Read + Send>,
    ctx: egui::Context,
    lf_cr: bool,
) -> Result<(), String> {
    let (sh, wr) = (shared.clone(), writer.clone());
    std::thread::Builder::new()
        .name("term-reader".into())
        .spawn(move || {
            let mut buf = [0u8; 16 * 1024];
            let mut last_cr = false;
            loop {
                let n = match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => n,
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => continue,
                    Err(_) => break,
                };
                let fixed;
                let bytes = if lf_cr && buf[..n].contains(&b'\n') {
                    let mut v = Vec::with_capacity(n + 16);
                    let mut prev = last_cr;
                    for &b in &buf[..n] {
                        if b == b'\n' && !prev {
                            v.push(b'\r');
                        }
                        prev = b == b'\r';
                        v.push(b);
                    }
                    fixed = v;
                    &fixed[..]
                } else {
                    &buf[..n]
                };
                last_cr = buf[n - 1] == b'\r';
                let reply = {
                    let mut s = sh.lock().unwrap_or_else(|e| e.into_inner());
                    s.parser.process(bytes);
                    std::mem::take(&mut s.parser.callbacks_mut().out)
                };
                if !reply.is_empty() {
                    let _ = wr.lock().unwrap_or_else(|e| e.into_inner()).write_all(&reply);
                }
                ctx.request_repaint();
            }
            sh.lock().unwrap_or_else(|e| e.into_inner()).exited = true;
            ctx.request_repaint();
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

impl Drop for Term {
    fn drop(&mut self) {
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}

fn cell_colors(cell: &vt100::Cell) -> (Color32, Color32) {
    let mut fg = color(cell.fgcolor(), FG, cell.bold());
    let mut bg = color(cell.bgcolor(), BG, false);
    if cell.inverse() {
        std::mem::swap(&mut fg, &mut bg);
    }
    if cell.dim() {
        fg = fg.gamma_multiply(0.6);
    }
    (fg, bg)
}

/// 상자 선 글자 → (왼, 오른, 위, 아래) 선. 둥근 모서리(╭╮╰╯)도 모서리로.
fn box_lines(c: char) -> Option<[bool; 4]> {
    Some(match c {
        '─' | '━' | '═' => [true, true, false, false],
        '│' | '┃' | '║' => [false, false, true, true],
        '┌' | '╭' | '╔' => [false, true, false, true],
        '┐' | '╮' | '╗' => [true, false, false, true],
        '└' | '╰' | '╚' => [false, true, true, false],
        '┘' | '╯' | '╝' => [true, false, true, false],
        '├' => [false, true, true, true],
        '┤' => [true, false, true, true],
        '┬' => [true, true, false, true],
        '┴' => [true, true, true, false],
        '┼' => [true, true, true, true],
        _ => return None,
    })
}

fn draw_box(p: &egui::Painter, r: Rect, [l, rt, u, d]: [bool; 4], col: Color32) {
    let s = Stroke::new(1.0, col);
    let c = Pos2::new((r.center().x).floor() + 0.5, (r.center().y).floor() + 0.5);
    if l {
        p.line_segment([Pos2::new(r.min.x, c.y), c], s);
    }
    if rt {
        p.line_segment([c, Pos2::new(r.max.x, c.y)], s);
    }
    if u {
        p.line_segment([Pos2::new(c.x, r.min.y), c], s);
    }
    if d {
        p.line_segment([c, Pos2::new(c.x, r.max.y)], s);
    }
}

/// 키 → 터미널 바이트 (xterm). 글자 키는 Event::Text 로 오므로 여기는 특수 키 · Ctrl 조합만.
pub fn key_bytes(key: egui::Key, m: egui::Modifiers, app_cursor: bool) -> Option<Vec<u8>> {
    use egui::Key::*;
    let arrow = |c: u8| -> Vec<u8> {
        if m.shift || m.alt || m.ctrl {
            // 수정 키가 있으면 CSI 1;n X
            let n = 1 + (m.shift as u8) + 2 * (m.alt as u8) + 4 * (m.ctrl as u8);
            format!("\x1b[1;{n}{}", c as char).into_bytes()
        } else if app_cursor {
            vec![0x1b, b'O', c]
        } else {
            vec![0x1b, b'[', c]
        }
    };
    // Ctrl + 글자 (macOS 의 ⌘ 는 아님): 제어 문자
    if m.ctrl && !m.command_only() {
        let name = key.name();
        if name.len() == 1 {
            let b = name.as_bytes()[0].to_ascii_uppercase();
            if b.is_ascii_uppercase() {
                return Some(vec![b - b'A' + 1]);
            }
        }
    }
    Some(match key {
        // Shift / Option + Enter: 줄바꿈 넣기 (Claude Code 는 ESC CR 을 줄바꿈으로 받는다)
        Enter if m.shift || m.alt => b"\x1b\r".to_vec(),
        Enter => b"\r".to_vec(),
        Backspace if m.alt => b"\x1b\x7f".to_vec(),
        Backspace => vec![0x7f],
        Tab if m.shift => b"\x1b[Z".to_vec(),
        Tab => b"\t".to_vec(),
        Escape => vec![0x1b],
        ArrowUp => arrow(b'A'),
        ArrowDown => arrow(b'B'),
        ArrowRight => arrow(b'C'),
        ArrowLeft => arrow(b'D'),
        Home => b"\x1b[H".to_vec(),
        End => b"\x1b[F".to_vec(),
        PageUp => b"\x1b[5~".to_vec(),
        PageDown => b"\x1b[6~".to_vec(),
        Delete => b"\x1b[3~".to_vec(),
        Insert => b"\x1b[2~".to_vec(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paste_and_paths() {
        assert_eq!(paste_bytes("a\nb", false), b"a\rb");
        assert_eq!(paste_bytes("a", true), b"\x1b[200~a\x1b[201~");
        if cfg!(unix) {
            assert_eq!(quote_path(Path::new("/tmp/My Shot (1).png")), "/tmp/My\\ Shot\\ \\(1\\).png");
            assert_eq!(quote_path(Path::new("/Users/me/스크린샷 1.png")), "/Users/me/스크린샷\\ 1.png");
            assert_eq!(quote_path(Path::new("/a/it's&x.png")), "/a/it\\'s\\&x.png");
            assert_eq!(quote_path(Path::new("/a/b-c_d.e+f@g.png")), "/a/b-c_d.e+f@g.png");
        }
        assert_eq!(PASTE_IMAGE_KEY, if cfg!(windows) { b"\x1bv".as_slice() } else { b"\x16".as_slice() });
    }

    #[test]
    fn keys() {
        let none = egui::Modifiers::NONE;
        assert_eq!(key_bytes(egui::Key::Enter, none, false).unwrap(), b"\r");
        assert_eq!(key_bytes(egui::Key::ArrowUp, none, false).unwrap(), b"\x1b[A");
        assert_eq!(key_bytes(egui::Key::ArrowUp, none, true).unwrap(), b"\x1bOA");
        assert_eq!(key_bytes(egui::Key::ArrowLeft, egui::Modifiers::SHIFT, false).unwrap(), b"\x1b[1;2D");
        assert_eq!(key_bytes(egui::Key::C, egui::Modifiers::CTRL, false).unwrap(), vec![3]);
        assert_eq!(key_bytes(egui::Key::Tab, egui::Modifiers::SHIFT, false).unwrap(), b"\x1b[Z");
        assert!(key_bytes(egui::Key::A, none, false).is_none(), "글자는 Text 이벤트로");
    }

    #[test]
    fn answers_queries() {
        let mut p: Parser = vt100::Parser::new_with_callbacks(nz(10), nz(20), 0, Replies::default());
        p.process("ab\x1b[6n\x1b[c\x1b]11;?\x07".as_bytes());
        let out = String::from_utf8(p.callbacks().out.clone()).unwrap();
        assert!(out.starts_with("\x1b[1;3R"), "{out:?}");
        assert!(out.contains("\x1b[?62;22c"));
        assert!(out.contains("\x1b]11;rgb:1818/1818/1818"));
    }

    #[test]
    fn colors() {
        assert_eq!(idx_color(196), Color32::from_rgb(255, 0, 0));
        assert_eq!(idx_color(232), Color32::from_gray(8));
        assert_eq!(color(vt100::Color::Idx(1), FG, true), idx_color(9));
    }

    /// 실제 PTY: 한글 · 색을 찍는 프로그램을 돌려 화면 격자에 한글이 두 칸으로 들어오는지, 입력이 가는지.
    #[cfg(unix)]
    #[test]
    fn pty_hangul_and_input() {
        let dir = std::env::temp_dir();
        // SAFETY 아님: 시험 하나에서만 바꾸는 환경 변수 (이 시험만 MONO42_TERM_CMD 를 쓴다)
        unsafe {
            std::env::set_var(
                "MONO42_TERM_CMD",
                "printf '\\033[31m한글\\033[0m ok\\n'; read x; echo \"got:$x\"; sleep 1",
            )
        };
        let mut t = Term::spawn(&dir, None, egui::Context::default(), 10, 40).unwrap();
        unsafe { std::env::remove_var("MONO42_TERM_CMD") };
        let wait = |t: &Term, s: &str| {
            for _ in 0..100 {
                if t.contents().contains(s) {
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            false
        };
        assert!(wait(&t, "한글 ok"), "{}", t.contents());
        {
            let sh = t.shared.lock().unwrap();
            let c = sh.parser.screen().cell(0, 0).unwrap();
            assert!(c.is_wide() && c.contents() == "한");
            assert_eq!(c.fgcolor(), vt100::Color::Idx(1));
        }
        t.write("안녕\r".as_bytes());
        assert!(wait(&t, "got:안녕"), "{}", t.contents());
        for _ in 0..100 {
            if t.exited() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        assert!(t.exited());
    }
}
