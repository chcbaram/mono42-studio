//! STUDIO 화면 뼈대: 메뉴 막대 · 상태 줄 · 3단 (PROJECT/ASSETS/CHECK | EDITOR + CONSOLE | SIMULATOR + STATS).
//! 설계: `docs/00-handoff.md` 5.1절.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use mono42_runtime_sys as rt;

use crate::project::{self, Project, Template, TemplateInfo};
use crate::shell::{self, Buttons};
use crate::sim::Sim;
use crate::theme::{self, Tone};

const KEY_THEME: &str = "theme";
const KEY_FONT: &str = "font_px";
const KEY_RLCD: &str = "rlcd_view";
const KEY_FRAME: &str = "device_frame";
const KEY_FW_BIN: &str = "device_fw_bin";
const KEY_ASSET_BIN: &str = "device_asset_bin";
const KEY_RF_BIN: &str = "device_rf_bin";
const KEY_UPDATE_SRC: &str = "device_update_src";
/// 글꼴 자산을 파일에서 (true) 또는 Studio 내장 글꼴로 만들어 (false, 기본).
const KEY_ASSET_FILE: &str = "device_asset_file";
/// 기기 연결 (CDC 1 을 열어 두고 PING) 을 켜 두었나.
const KEY_DEVICE_CONNECT: &str = "device_connect";
const KEY_DEVICE_TARGET: &str = "device_target";
const KEY_SOUND: &str = "sound";
const KEY_PROJECT: &str = "project_dir";
const KEY_ROOT: &str = "projects_root";
const KEY_TERM: &str = "terminal_app";
const KEY_TERM_POS: &str = "terminal_pos";
const KEY_GAMEPAD: &str = "gamepad";
const KEY_DEV_PACE: &str = "device_speed";
const KEY_OVERLAY: &str = "perf_overlay";
const KEY_DEV_PROFILE: &str = "device_profile";
/// 프로젝트 폴더를 훑어 바뀐 파일을 찾는 간격.
const WATCH_EVERY: Duration = Duration::from_millis(500);
/// 편집기에서 여는 파일 (글자 파일).
const TEXT_EXT: &[&str] = &[".lua", ".json", ".md", ".txt"];

/// 시뮬레이터 화면 색: RLCD 반사광 보기 (종이 같은 회녹색) / 순수 흑백.
pub(crate) const RLCD_WHITE: Color32 = Color32::from_rgb(0xB8, 0xBC, 0xA8);
pub(crate) const RLCD_BLACK: Color32 = Color32::from_rgb(0x2A, 0x2E, 0x2A);

/// File > New project 창.
struct NewDlg {
    title: String,
    folder: String,
    /// 폴더 이름을 손으로 고쳤으면 제목을 따라 바꾸지 않는다.
    folder_edited: bool,
    parent: PathBuf,
    templates: Vec<Template>,
    pick: usize,
    err: Option<String>,
    place: bool,
}

/// 편집기 찾기 · 바꾸기 막대 (⌘F · ⌘⌥F).
struct FindBar {
    q: crate::find::Query,
    with: String,
    /// 바꾸기 줄을 보이나.
    replace: bool,
    /// 지금 찾은 곳은 이 글자 번호에서 시작하거나 그 뒤의 첫 곳. 다음 · 이전 · 바꾸기가 옮긴다.
    at: usize,
    /// 다음 그리기 때 찾기 칸에 키보드 (글 전체 고르기).
    focus: bool,
    /// 다음 그리기 때 지금 찾은 곳을 편집기에서 고르고 보이게.
    reveal: bool,
    /// 다음 · 이전 (⌘G · F3), 그리기 때 처리.
    nav: i32,
    /// 모두 바꾸기 결과 (찾을 글을 고치면 지움).
    msg: Option<String>,
}

/// Project > Game info 창 (cart.json 의 제목 · 제작자 · 판 · fps).
struct InfoDlg {
    title: String,
    author: String,
    version: String,
    fps: u32,
    builtin: bool,
    err: Option<String>,
    place: bool,
}

/// File > Save as template 창.
struct TplDlg {
    info: TemplateInfo,
    err: Option<String>,
    place: bool,
}

pub struct App {
    palette: theme::Palette,
    font_px: f32,
    rlcd_view: bool,
    /// 시뮬레이터에 본체 모양을 두른다 (View > Device frame). 자리가 모자라면 화면만.
    device_frame: bool,
    /// 시뮬레이터 소리 켬 (Run > Sound, 저장).
    sound_on: bool,
    /// 시뮬레이터 화면 위 성능 오버레이 (View > Perf overlay, 저장).
    perf_overlay: bool,
    audio: crate::audio::Audio,
    /// 키보드로 누른 버튼 · 본체를 마우스로 누른 버튼.
    keys: Buttons,
    mouse: Buttons,
    /// 게임패드 (Xbox 패드 등). 누른 버튼은 `keys` 에 합친다.
    pads: crate::gamepad::Pads,
    /// 마우스로 LCD 화면을 누르고 있는 자리 (화면 픽셀) = 터치.
    touch: Option<(i32, i32)>,
    /// 기울기 (g, STATS 의 패드로 정함). 놓은 판 = (0, 0).
    tilt: (f32, f32),
    /// date() 시각 = PC 현지 시각 + 이 차이 (초, STATS 의 CLOCK 으로 바꿈). 앱을 다시 켜면 0.
    clock_off: i64,
    /// CLOCK 값을 눌러 고치는 중인 글.
    clock_edit: Option<String>,
    /// 오른쪽 패널에서 시뮬레이터가 쓸 폭 (스크롤 막대 몫을 늘 뺀 값). 스크롤 막대가 생기고 없어질 때마다
    /// 폭이 바뀌면, 경계 크기에서 본체 ↔ 화면만이 프레임마다 번갈아 겹쳐 보였다.
    right_w: f32,
    show_left: bool,
    show_right: bool,
    show_console: bool,
    project: Project,
    /// 편집기에 연 파일 (프로젝트 안 상대 경로) · 내용 · 마지막으로 저장(또는 읽은) 내용.
    open_file: String,
    /// 편집기에서 보여 줄 줄 (0부터, 다음 그리기 때 그 줄로 스크롤하고 지운다).
    goto_line: Option<usize>,
    find: Option<FindBar>,
    /// 프로젝트 저장 파일(save.m42) 크기 (STATS). 없으면 None.
    save_bytes: Option<usize>,
    editor: String,
    saved: String,
    watch: project::Snapshot,
    watch_at: Instant,
    /// 새 프로젝트를 만들 기본 위치 (마지막으로 쓴 곳).
    projects_root: PathBuf,
    new_dlg: Option<NewDlg>,
    tpl_dlg: Option<TplDlg>,
    info_dlg: Option<InfoDlg>,
    /// Device > Device update… 창과 마지막에 고른 파일 (펌웨어 묶음 · 글꼴 자산).
    update_dlg: Option<crate::update_ui::UpdateDlg>,
    setup_dlg: Option<crate::setup_ui::SetupDlg>,
    fw_bin: String,
    asset_bin: String,
    rf_bin: String,
    /// 업데이트 창: GitHub 릴리스에서 (true) · 고른 파일 (false)
    update_github: bool,
    asset_file: bool,
    /// 기기 연결 (conn.rs) 과 Device games 창.
    conn: crate::conn::Conn,
    games_dlg: Option<crate::games_ui::GamesDlg>,
    devinfo_dlg: Option<crate::info_ui::InfoDlg>,
    conn_paused: bool,
    /// 저장할 연결 설정 (캡처 실행 `MONO42_DIALOG` 이 바꾼 것은 남기지 않는다)
    connect_pref: bool,
    device_do_done: bool,
    /// 도구 줄 Touch · Tilt: 시뮬레이터의 터치 · TILT 패드를 기기로 (원격 입력)
    remote_touch: bool,
    remote_tilt: bool,
    /// 화면 미러: 시뮬레이터 패널에 기기 화면 (기기가 바뀐 줄을 보낸다, 펌웨어 V261219R17)
    mirror: bool,
    /// 받은 기기 화면 (미러 켬 · 연결일 때만) · 그 번호 · 받는 fps
    mirror_fb: Option<Vec<u8>>,
    mirror_seq: u64,
    mirror_fps: f32,
    /// 기기로 보내는 중 (진행 창): 시작 · 대상 · id · 확정 (플래시에 쓰기) 시작
    push_view: Option<PushView>,
    /// 보내기가 실패한 까닭 (알림 창)
    push_alert: Option<String>,
    /// 도구 줄 TARGET: 게임을 넣을 곳 (RAM · SD · FLASH, 저장)
    device_target: crate::devfiles::Target,
    /// 프로젝트 파일 크기 (TARGET 검사용, 2 초마다 다시 읽음): (읽은 때, 프로젝트 폴더, (경로, 크기))
    dev_sizes: Option<(std::time::Instant, Option<std::path::PathBuf>, Vec<(String, u64)>)>,
    /// 컨트롤러 모드: 기기 버튼 · 터치 · 기울기로 시뮬레이터를 (기기에서는 GRAB)
    controller: bool,
    /// 받은 기기 입력 (컨트롤러 모드 · 연결일 때만)
    dev_input: Option<mono42_proto::Input>,
    sim: Sim,
    /// 두 번째 창이 붙기를 기다리는 중 (poll_net)
    net_wait: Option<(crate::net::Start, std::sync::mpsc::Receiver<Result<crate::net::Wire, String>>)>,
    sim_tex: Option<TextureHandle>,
    about: bool,
    mcp_dlg: bool,
    /// Ask Claude Code 창: 첫 요청 글 (None = 닫힘).
    ask: Option<String>,
    /// macOS 터미널 앱 (terminal::MAC_APPS).
    term_app: String,
    /// Studio 안 터미널 (아래 패널 TERMINAL 탭) 과 그 탭을 보고 있는지.
    term: Option<crate::term::Term>,
    bottom_term: bool,
    /// 아래 패널 DEVICE CLI 탭 (기기 USB CDC 0 = CLI 를 터미널 화면에) 과 그 탭을 보고 있는지.
    dev_cli: Option<crate::term::Term>,
    bottom_dev: bool,
    dev_cli_err: Option<String>,
    /// 끊긴 뒤 (기기 리셋 · 업데이트) 다시 붙어 보는 때.
    dev_cli_retry: Instant,
    /// 터미널 자리: 오른쪽 끝 패널 (VS Code 의 Claude Code 처럼) / 아래 패널 탭. View > Terminal position.
    term_right: bool,
    /// 오른쪽 터미널 패널을 보이나.
    show_term_right: bool,
    /// Studio 창 ↔ MCP 프로세스 연결 (studio_* 도구). 열지 못하면 None.
    link: Option<(crate::link::Link, std::sync::mpsc::Receiver<crate::link::Req>)>,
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
        let sound_on = get(KEY_SOUND).is_none_or(|s| s == "1");
        theme::apply(&cc.egui_ctx, &palette, font_px);
        let projects_root = get(KEY_ROOT).map(PathBuf::from).unwrap_or_else(default_root);
        // 지난번 프로젝트, 없으면 메모리 예시 (모으기 틀)
        // MONO42_PROJECT=DIR 이면 그 프로젝트 (개발 · 캡처용)
        let last = std::env::var("MONO42_PROJECT").ok().or_else(|| get(KEY_PROJECT));
        let (project, open_err) = match last.filter(|s| !s.is_empty()) {
            Some(d) => match Project::open(std::path::Path::new(&d)) {
                Ok(p) => (p, None),
                Err(e) => (scratch(), Some(e)),
            },
            None => (scratch(), None),
        };
        let mut app = Self {
            palette,
            font_px,
            rlcd_view,
            device_frame,
            sound_on,
            perf_overlay: get(KEY_OVERLAY).is_some_and(|s| s == "1"),
            audio: crate::audio::Audio::new(),
            keys: Buttons::default(),
            mouse: Buttons::default(),
            pads: crate::gamepad::Pads::new(get(KEY_GAMEPAD).as_deref()),
            touch: None,
            tilt: (0.0, 0.0),
            clock_off: 0,
            clock_edit: None,
            right_w: 0.0,
            show_left: true,
            show_right: true,
            show_console: true,
            project,
            open_file: String::new(),
            goto_line: None,
            find: None,
            save_bytes: None,
            editor: String::new(),
            saved: String::new(),
            watch: project::Snapshot::new(),
            watch_at: Instant::now(),
            projects_root,
            new_dlg: None,
            tpl_dlg: None,
            info_dlg: None,
            update_dlg: None,
            setup_dlg: None,
            fw_bin: get(KEY_FW_BIN).unwrap_or_default(),
            asset_bin: get(KEY_ASSET_BIN).unwrap_or_default(),
            rf_bin: get(KEY_RF_BIN).unwrap_or_default(),
            // 처음에는 GitHub. 전부터 파일을 골라 쓰던 사람은 그대로 파일
            update_github: get(KEY_UPDATE_SRC).map_or_else(|| get(KEY_FW_BIN).is_none_or(|v| v.is_empty()), |v| v == "github"),
            asset_file: get(KEY_ASSET_FILE).is_some_and(|v| v == "1"),
            conn: crate::conn::Conn::new(&cc.egui_ctx, get(KEY_DEVICE_CONNECT).is_some_and(|v| v == "1")),
            games_dlg: None,
            devinfo_dlg: None,
            conn_paused: false,
            connect_pref: get(KEY_DEVICE_CONNECT).is_some_and(|v| v == "1"),
            device_do_done: false,
            remote_touch: false,
            remote_tilt: false,
            controller: false,
            dev_input: None,
            mirror: std::env::var("MONO42_MIRROR").is_ok(),
            mirror_fb: None,
            mirror_seq: 0,
            mirror_fps: 0.0,
            push_view: None,
            push_alert: None,
            device_target: get(KEY_DEVICE_TARGET).as_deref().and_then(crate::devfiles::Target::parse).unwrap_or(crate::devfiles::Target::Sd),
            dev_sizes: None,
            sim: Sim::new(),
            net_wait: None,
            sim_tex: None,
            about: false,
            mcp_dlg: false,
            ask: None,
            term: None,
            bottom_term: false,
            dev_cli: None,
            bottom_dev: false,
            dev_cli_err: None,
            dev_cli_retry: Instant::now(),
            // MONO42_TERM_POS=bottom|right 는 개발 · 캡처용
            term_right: std::env::var("MONO42_TERM_POS")
                .ok()
                .or_else(|| get(KEY_TERM_POS))
                .is_none_or(|s| s == "right"),
            show_term_right: false,
            term_app: get(KEY_TERM).unwrap_or_else(|| crate::terminal::MAC_APPS[0].to_string()),
            link: crate::link::link_file().and_then(|f| {
                let ctx = cc.egui_ctx.clone();
                crate::link::Link::start(&f, move || ctx.request_repaint()).ok()
            }),
            shot: crate::dev::Shot::from_env(),
        };
        app.sim.pace = get(KEY_DEV_PACE).is_some_and(|s| s == "1");
        if let Some(p) = get(KEY_DEV_PROFILE).and_then(|s| crate::devspeed::profile(&s)) {
            app.sim.profile = p;
        }
        app.after_open(&cc.egui_ctx);
        // 개발 · 캡처용: MONO42_TERM_START=1 이면 터미널을 바로 켠다
        if std::env::var_os("MONO42_TERM_START").is_some() {
            app.start_term(&cc.egui_ctx, None);
        }
        // 개발 · 캡처용: MONO42_DIALOG=info 면 Game info 창을 바로 연다
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("info") {
            app.info_dialog();
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("cli") {
            app.bottom_dev = true;
            app.show_console = true;
            app.connect_dev_cli(&cc.egui_ctx);
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("devbar") {
            app.conn.set_enabled(true);
            // MONO42_BLE=1 이면 처음 찾은 BLE 기기로
            if std::env::var_os("MONO42_BLE").is_some() {
                app.conn.select(Some(crate::ble::PREFIX.into()));
            }
        }
        // 시험용: MONO42_REMOTE_TILT=x,y (g) — 원격 기울기를 켜고 그 값으로
        if let Some((x, y)) = std::env::var("MONO42_REMOTE_TILT").ok().and_then(|v| {
            let (a, b) = v.split_once(',')?;
            Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))
        }) {
            app.remote_tilt = true;
            app.tilt = (x, y);
        }
        // 시험용: MONO42_TARGET=sd|flash|ram — 이번 실행의 TARGET (저장하지 않음)
        if let Some(t) = std::env::var("MONO42_TARGET").ok().and_then(|v| crate::devfiles::Target::parse(&v.to_ascii_uppercase())) {
            app.device_target = t;
        }
        // 시험용: MONO42_CONTROLLER=1 — 컨트롤러 모드로 시작
        if std::env::var("MONO42_CONTROLLER").is_ok() {
            app.controller = true;
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("devinfo") {
            app.conn.set_enabled(true);
            app.devinfo_dlg = Some(crate::info_ui::InfoDlg::new(&app.conn));
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("games") {
            app.conn.set_enabled(true);
            app.games_dlg = Some(crate::games_ui::GamesDlg::new(&app.conn));
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("setup") {
            app.setup_dlg = Some(crate::setup_ui::SetupDlg::new(&cc.egui_ctx));
        }
        if std::env::var("MONO42_DIALOG").as_deref() == Ok("update") {
            // MONO42_FW_BIN · MONO42_ASSET_BIN 으로 파일을 미리 채운다 (캡처용)
            if let Ok(f) = std::env::var("MONO42_FW_BIN") {
                app.fw_bin = f;
            }
            if let Ok(f) = std::env::var("MONO42_ASSET_BIN") {
                app.asset_bin = f;
                app.asset_file = true;
            }
            if let Ok(f) = std::env::var("MONO42_UPDATE_SRC") {
                app.update_github = f == "github";
            }
            if let Ok(f) = std::env::var("MONO42_RF_BIN") {
                app.rf_bin = f;
            }
            app.update_dlg = Some(crate::update_ui::UpdateDlg::new(app.fw_bin.clone(), app.asset_bin.clone(), app.asset_file, app.rf_bin.clone(), app.update_github, &cc.egui_ctx));
        }
        if let Some(e) = open_err {
            app.sim.note(format!("지난 프로젝트를 열지 못함: {e}"), true);
        }
        app
    }

    /// 프로젝트를 바꾼 뒤: 첫 파일을 편집기에, 감시 시작, 실행.
    fn after_open(&mut self, ctx: &egui::Context) {
        let entry = self.project.cart.entry.clone();
        let first = if self.project.read(&entry).is_some() { entry } else { project::DESIGN_MD.to_string() };
        self.load_editor(&first);
        self.watch = self.project.snapshot();
        self.sim.clear_log();
        if let Some(d) = &self.project.dir {
            self.sim.note(format!("── project {} ──", d.display()), false);
        }
        self.run(ctx);
    }

    fn set_project(&mut self, p: Project, ctx: &egui::Context) {
        self.save_current();
        let pending = self.sim.flush_save();
        self.write_save(pending);
        self.project = p;
        self.after_open(ctx);
    }

    fn load_editor(&mut self, rel: &str) {
        self.open_file = rel.to_string();
        self.editor = self.project.read_string(rel).unwrap_or_default();
        self.saved = self.editor.clone();
    }

    fn dirty(&self) -> bool {
        self.editor != self.saved
    }

    /// 편집기 내용을 파일로. 저장했으면 true. 감시 상태도 맞춰서 자기 저장을 "바깥 변경" 으로 보지 않게.
    fn save_current(&mut self) -> bool {
        if !self.dirty() || self.open_file.is_empty() {
            return false;
        }
        match self.project.write(&self.open_file, self.editor.as_bytes()) {
            Ok(()) => {
                self.saved = self.editor.clone();
                self.watch = self.project.snapshot();
                if self.open_file == project::CART {
                    if let Err(e) = self.project.reload_cart() {
                        self.sim.note(e, true);
                    }
                }
                true
            }
            Err(e) => {
                self.sim.note(format!("저장 실패 {}: {e}", self.open_file), true);
                false
            }
        }
    }

    /// 다른 파일을 편집기로 (고친 것이 있으면 먼저 저장).
    /// 오류 위치로: 그 파일을 편집기에 열고 (지금 파일은 저장) 커서를 그 줄 앞에, 그 줄이 보이게.
    fn goto_source(&mut self, ctx: &egui::Context, file: &str, line: usize) {
        if self.project.read_string(file).is_none() {
            self.sim.note(format!("{file} 을 프로젝트에서 찾지 못함"), true);
            return;
        }
        self.open_in_editor(file);
        let line0 = line.saturating_sub(1);
        // 그 줄 첫 글자의 글자 번호 (줄이 모자라면 끝)
        let idx = self
            .editor
            .split_inclusive('\n')
            .take(line0)
            .map(|l| l.chars().count())
            .sum::<usize>()
            .min(self.editor.chars().count());
        let mut st = egui::TextEdit::load_state(ctx, editor_id()).unwrap_or_default();
        let c = egui::text::CCursor::new(idx);
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(c)));
        st.store(ctx, editor_id());
        ctx.memory_mut(|m| m.request_focus(editor_id()));
        self.goto_line = Some(line0);
    }

    /// 찾기 막대 열기 (⌘F, 바꾸기면 ⌘⌥F · Ctrl+H). 편집기에서 한 줄을 골라 두었으면 그 글을 찾는다.
    fn open_find(&mut self, ctx: &egui::Context, replace: bool) {
        let range = egui::TextEdit::load_state(ctx, editor_id()).and_then(|s| s.cursor.char_range());
        let (a, b) = range.map_or((0, 0), |r| {
            let (p, s): (usize, usize) = (r.primary.index.into(), r.secondary.index.into());
            (p.min(s), p.max(s))
        });
        let sel: String = self.editor.chars().skip(a).take(b - a).collect();
        let f = self.find.get_or_insert_with(|| FindBar {
            q: Default::default(),
            with: String::new(),
            replace,
            at: 0,
            focus: true,
            reveal: false,
            nav: 0,
            msg: None,
        });
        if let Some(t) = crate::find::seed(&sel) {
            f.q.text = t;
            f.msg = None;
        }
        f.replace = replace;
        f.at = a;
        f.focus = true;
        f.reveal = true;
    }

    /// 찾기 단축키. 터미널이 키보드를 잡고 있으면 건드리지 않는다 (Ctrl+F · Ctrl+H · Esc 는 터미널 프로그램 몫).
    fn find_keys(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.has_focus(term_id())) {
            return;
        }
        use egui::{Key, Modifiers as M};
        let (rep, find) = ctx.input_mut(|i| {
            // ⌘⌥F 를 먼저 (⌘F 확인은 덧붙은 Option 을 가리지 않는다). macOS 에서 ⌘H 는 "숨기기" 라 Ctrl+H 는 Windows · Linux 만.
            let rep = i.consume_key(M::COMMAND | M::ALT, Key::F)
                || (!cfg!(target_os = "macos") && i.consume_key(M::COMMAND, Key::H));
            (rep, !rep && i.consume_key(M::COMMAND, Key::F))
        });
        if rep || find {
            self.open_find(ctx, rep);
            return;
        }
        if self.find.is_none() {
            return;
        }
        let (prev, next, esc) = ctx.input_mut(|i| {
            let prev = i.consume_key(M::COMMAND | M::SHIFT, Key::G) || i.consume_key(M::SHIFT, Key::F3);
            let next = !prev && (i.consume_key(M::COMMAND, Key::G) || i.consume_key(M::NONE, Key::F3));
            (prev, next, i.key_pressed(Key::Escape))
        });
        if esc {
            self.close_find(ctx);
        } else if let Some(f) = &mut self.find {
            f.nav = if prev {
                -1
            } else if next {
                1
            } else {
                f.nav
            };
        }
    }

    /// 찾기 막대 닫기: 편집기가 키보드를 다시 잡는다 (지금 찾은 곳이 골라진 채로).
    fn close_find(&mut self, ctx: &egui::Context) {
        self.find = None;
        ctx.memory_mut(|m| m.request_focus(editor_id()));
    }

    /// 찾기 막대를 그리고 처리한다. 편집기에 칠할 찾은 곳들(글자 번호)과 지금 것의 번호를 준다.
    fn find_bar(&mut self, ui: &mut egui::Ui) -> Option<(Vec<std::ops::Range<usize>>, Option<usize>)> {
        use crate::find;
        let f = self.find.as_mut()?;
        let qid = egui::Id::unique("find_query");
        let rid = egui::Id::unique("find_replace");
        // Enter = 다음, Shift+Enter = 이전 (한 줄 입력 칸이 Enter 로 키보드를 놓기 전에 가로챈다)
        let (q_focus, r_focus) = ui.memory(|m| (m.has_focus(qid), m.has_focus(rid)));
        let (prev_key, next_key) = if q_focus || r_focus {
            ui.input_mut(|i| {
                let p = i.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter);
                (p, !p && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
            })
        } else {
            (false, false)
        };
        if f.focus {
            let mut st = egui::TextEdit::load_state(ui.ctx(), qid).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&f.q.text)));
            st.store(ui.ctx(), qid);
            ui.memory_mut(|m| m.request_focus(qid));
            f.focus = false;
        }
        let mut close = false;
        let mut nav = std::mem::take(&mut f.nav);
        let (mut one, mut all) = (false, false);
        let hits = find::to_chars(&self.editor, &find::find_all(&self.editor, &f.q));
        let cur = find::first_from(&hits, f.at);
        let mut changed = false;
        theme::inset(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                let arrow = if f.replace { "⌄" } else { "›" };
                if ui.small_button(arrow).on_hover_text("바꾸기 (⌘⌥F · Ctrl+H)").clicked() {
                    f.replace = !f.replace;
                }
                let r =
                    ui.add(egui::TextEdit::singleline(&mut f.q.text).id(qid).hint_text("Find").desired_width(220.0));
                changed |= r.changed();
                changed |= ui.toggle_value(&mut f.q.case, "Aa").on_hover_text("대 · 소문자 가리기").changed();
                changed |= ui.toggle_value(&mut f.q.word, "ab").on_hover_text("낱말 전체만").changed();
                let count = match (&f.msg, cur) {
                    (Some(m), _) => m.clone(),
                    (None, Some(i)) => format!("{} / {}", i + 1, hits.len()),
                    (None, None) if f.q.text.is_empty() => String::new(),
                    (None, None) => "No results".into(),
                };
                ui.label(theme::text(
                    ui,
                    count,
                    if f.msg.is_none() && cur.is_none() && !f.q.text.is_empty() { Tone::Err } else { Tone::Dim },
                ));
                if ui.small_button("↑").on_hover_text("이전 (Shift+Enter · ⇧⌘G · Shift+F3)").clicked() {
                    nav = -1;
                }
                if ui.small_button("↓").on_hover_text("다음 (Enter · ⌘G · F3)").clicked() {
                    nav = 1;
                }
                if ui.small_button("×").on_hover_text("닫기 (Esc)").clicked() {
                    close = true;
                }
            });
            if f.replace {
                ui.horizontal(|ui| {
                    let w = ui.spacing().interact_size.y;
                    ui.add_space(w);
                    ui.add(egui::TextEdit::singleline(&mut f.with).id(rid).hint_text("Replace").desired_width(220.0));
                    one = ui
                        .add_enabled(cur.is_some(), egui::Button::new("Replace").small())
                        .on_hover_text("지금 것 바꾸기 (Enter)")
                        .clicked();
                    all = ui
                        .add_enabled(cur.is_some(), egui::Button::new("All").small())
                        .on_hover_text("모두 바꾸기")
                        .clicked();
                });
            }
        });
        if q_focus {
            nav = if prev_key {
                -1
            } else if next_key {
                1
            } else {
                nav
            };
        }
        if r_focus && next_key {
            one = true;
        }
        if changed {
            f.msg = None;
            f.reveal = true;
        }
        let mut hits = hits;
        let mut cur = cur;
        if let (Some(i), true) = (cur, nav != 0) {
            let n = hits.len();
            let j = if nav > 0 { (i + 1) % n } else { (i + n - 1) % n };
            f.at = hits[j].start;
            cur = Some(j);
            f.reveal = true;
            f.msg = None;
        }
        if let (Some(i), true) = (cur, one) {
            // 지금 것을 바꾸고 다음으로
            let b = find::find_all(&self.editor, &f.q)[i].clone();
            self.editor.replace_range(b, &f.with);
            f.at = hits[i].start + f.with.chars().count();
            f.reveal = true;
            f.msg = None;
        } else if all {
            let (t, n) = find::replace_all(&self.editor, &f.q, &f.with);
            self.editor = t;
            f.msg = Some(format!("{n} replaced"));
            f.reveal = false;
        }
        if one || all {
            hits = find::to_chars(&self.editor, &find::find_all(&self.editor, &f.q));
            cur = find::first_from(&hits, f.at);
        }
        if f.reveal {
            // 편집기 커서를 찾은 곳에 (고른 채로). 스크롤은 편집기를 그린 뒤 (center).
            if let Some(i) = cur {
                let mut st = egui::TextEdit::load_state(ui.ctx(), editor_id()).unwrap_or_default();
                let r = &hits[i];
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(r.start),
                    egui::text::CCursor::new(r.end),
                )));
                st.store(ui.ctx(), editor_id());
            }
        }
        if close {
            self.close_find(ui.ctx());
            return None;
        }
        Some((hits, cur))
    }

    /// 기록 한 줄: 소스 위치(`main.lua:12`)가 있으면 누를 수 있게 (밑줄 · 손 모양). 누르면 그 위치.
    fn log_line(ui: &mut egui::Ui, text: &str, tone: Tone) -> Option<(String, usize)> {
        let Some(loc) = crate::highlight::lua_location(text) else {
            ui.label(theme::text(ui, text, tone));
            return None;
        };
        let r = ui
            .add(egui::Label::new(theme::text(ui, text, tone)).sense(egui::Sense::click()))
            .on_hover_text(format!("{} {}줄로 가기", loc.0, loc.1));
        if r.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            let y = r.rect.bottom() - 1.0;
            ui.painter().hline(r.rect.x_range(), y, egui::Stroke::new(1.0, ui.visuals().text_color()));
        }
        r.clicked().then_some(loc)
    }

    fn open_in_editor(&mut self, rel: &str) {
        if rel == self.open_file {
            return;
        }
        if self.save_current() {
            self.sim.note(format!("저장: {}", self.open_file), false);
        }
        self.load_editor(rel);
    }

    /// 바깥(Claude Code · 다른 편집기)에서 바뀐 파일을 찾는다. 편집기에 연 파일이면 다시 읽고 (고친 게 없을 때),
    /// Lua · cart.json 이 바뀌었으면 다시 실행.
    fn poll_watch(&mut self, ctx: &egui::Context) {
        if self.project.dir.is_none() || self.watch_at.elapsed() < WATCH_EVERY {
            return;
        }
        self.watch_at = Instant::now();
        let snap = self.project.snapshot();
        if snap == self.watch {
            return;
        }
        let changed: Vec<String> = snap
            .iter()
            .filter(|(k, v)| self.watch.get(*k) != Some(*v))
            .map(|(k, _)| k.clone())
            .chain(self.watch.keys().filter(|k| !snap.contains_key(*k)).cloned())
            .collect();
        self.watch = snap;
        if changed.contains(&self.open_file) {
            if self.dirty() {
                self.sim.note(
                    format!("{} 이 바깥에서 바뀜 — 편집기에 고친 것이 있어 다시 읽지 않음", self.open_file),
                    true,
                );
            } else {
                let f = self.open_file.clone();
                self.load_editor(&f);
            }
        }
        if changed.iter().any(|c| c == project::CART) {
            if let Err(e) = self.project.reload_cart() {
                self.sim.note(e, true);
            }
        }
        if changed.iter().any(|c| c.ends_with(".lua") || c == project::CART) {
            self.sim.note(format!("↻ 바뀜: {}", changed.join(", ")), false);
            self.run(ctx);
        }
        ctx.request_repaint();
    }

    fn restyle(&self, ctx: &egui::Context) {
        theme::apply(ctx, &self.palette, self.font_px);
    }

    /// 프로젝트를 불러 처음부터 돌린다 (F5). 편집기의 저장 안 한 내용도 넣는다.
    /// 편집기에서 키보드를 놓아 방향키가 게임으로 가게 한다.
    fn run(&mut self, ctx: &egui::Context) {
        let pending = self.sim.flush_save();
        self.write_save(pending);
        let (f, e) = (self.open_file.clone(), self.editor.clone());
        crate::cli::load_project(&mut self.sim, &self.project, Some((&f, &e)), true);
        self.save_bytes = self.project.read(rt::SAVE_FILE).map(|d| d.len());
        ctx.memory_mut(|m| m.surrender_focus(editor_id()));
    }

    /// 게임의 2인용 (docs/15-net.md): `net.start` 를 부르면 두 번째 창을 띄워 잇고, 끝나면 1인용으로 다시 불러온다.
    fn poll_net(&mut self, ctx: &egui::Context) {
        if let Some((mode, data)) = self.sim.net_want.take() {
            if self.net_wait.is_none() && self.sim.net.is_none() {
                let (f, e) = (self.open_file.clone(), self.editor.clone());
                let start =
                    crate::net::Start::new(&self.project, Some((&f, &e)), mode, data, 1, crate::net::Lag::default());
                let (tx, rx) = std::sync::mpsc::channel();
                let (s, wake) = (start.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(crate::net::spawn(&s, &[], false));
                    wake.request_repaint();
                });
                self.sim.note("net: opening player 2 window", false);
                self.net_wait = Some((start, rx));
            }
        }
        if let Some((start, rx)) = &self.net_wait {
            if let Ok(r) = rx.try_recv() {
                match r {
                    Ok(wire) => {
                        let pending = self.sim.flush_save();
                        start.host(&mut self.sim, wire);
                        self.sim.note("net: player 2 joined", false);
                        self.net_wait = None;
                        self.write_save(pending);
                    }
                    Err(e) => {
                        self.sim.note(format!("net: {e}"), true);
                        self.net_wait = None;
                    }
                }
            }
        }
        if let Some((mode, _)) = self.sim.net_ended.take() {
            if mode == rt::NET_INPUT && self.sim.error.is_none() {
                self.run(ctx);
            }
        }
    }

    /// 게임이 쓴 저장을 프로젝트의 `save.m42` 로. 자기가 쓴 것을 "바깥 변경" 으로 보지 않게 감시 상태도 맞춘다.
    fn write_save(&mut self, data: Option<Vec<u8>>) {
        let Some(data) = data else { return };
        let rel = rt::SAVE_FILE;
        if let Err(e) = self.project.write(rel, &data) {
            self.sim.note(format!("{rel} 저장 실패: {e}"), true);
            return;
        }
        self.save_bytes = Some(data.len());
        if let Some(v) = self.project.snapshot().get(rel) {
            self.watch.insert(rel.to_string(), *v);
        }
        // 편집기에 열어 두었으면 새 내용으로 (고치던 중이면 그대로 두고 알림)
        if self.open_file == rel {
            if self.dirty() {
                self.sim.note(format!("{rel}: 게임이 새로 저장함 (편집기 내용은 저장 안 됨)"), true);
            } else {
                self.editor = String::from_utf8_lossy(&data).into_owned();
                self.saved = self.editor.clone();
            }
        }
    }

    /// Run > Clear save data: 저장 파일을 지우고 처음부터 (새 게임).
    fn clear_save(&mut self, ctx: &egui::Context) {
        let _ = self.sim.flush_save(); // 미뤄 둔 저장은 버린다
        let rel = rt::SAVE_FILE;
        if let Err(e) = self.project.remove(rel) {
            self.sim.note(format!("{rel} 지우기 실패: {e}"), true);
            return;
        }
        self.watch.remove(rel);
        self.save_bytes = None;
        if self.open_file == rel {
            self.editor.clear();
            self.saved.clear();
        }
        self.sim.note(format!("{rel} 지움 — 새 게임"), false);
        let (f, e) = (self.open_file.clone(), self.editor.clone());
        crate::cli::load_project(&mut self.sim, &self.project, Some((&f, &e)), true);
        ctx.memory_mut(|m| m.surrender_focus(editor_id()));
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new().set_directory(&self.projects_root).pick_folder() else { return };
        match Project::open(&dir) {
            Ok(p) => {
                if let Some(parent) = dir.parent() {
                    self.projects_root = parent.to_path_buf();
                }
                self.set_project(p, ctx);
            }
            Err(e) => self.sim.note(format!("열기 실패 (cart.json 이 있는 폴더를 고른다): {e}"), true),
        }
    }

    /// 폴더가 있는 프로젝트인가. 메모리 프로젝트면 Save copy as 를 띄우고, 복사했으면 true.
    fn ensure_dir(&mut self, ctx: &egui::Context) -> bool {
        if self.project.dir.is_none() {
            self.sim.note("메모리 프로젝트라 Claude Code 를 켤 폴더가 없다 — 먼저 폴더로 복사한다", false);
            self.copy_dialog(ctx);
        }
        self.project.dir.is_some()
    }

    /// File > Save copy as: 새 폴더 이름을 받아 지금 파일을 복사하고 그 폴더를 연다.
    fn copy_dialog(&mut self, ctx: &egui::Context) {
        let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.projects_root)
            .set_file_name(&self.project.cart.id)
            .set_title("Save copy as (new folder)")
            .save_file()
        else {
            return;
        };
        self.save_current();
        let pending = self.sim.flush_save();
        self.write_save(pending);
        match self.project.copy_to(&dir) {
            Ok(p) => {
                if let Some(parent) = dir.parent() {
                    self.projects_root = parent.to_path_buf();
                }
                self.set_project(p, ctx);
                self.sim.note(format!("{} 에 복사해 열었다", dir.display()), false);
            }
            Err(e) => self.sim.note(format!("복사 실패: {e}"), true),
        }
    }

    /// File > Export game: 지금 게임을 `.m42game` (zip) 한 파일로. 고치던 글은 먼저 저장해 담는다.
    fn export_dialog(&mut self) {
        let Some(out) = rfd::FileDialog::new()
            .set_directory(&self.projects_root)
            .set_file_name(crate::gamefile::default_name(&self.project))
            .add_filter("MONO42 game", &[crate::gamefile::EXT])
            .set_title("Export game")
            .save_file()
        else {
            return;
        };
        self.save_current();
        let out = if out.extension().is_some_and(|e| e == crate::gamefile::EXT) { out } else { out.with_extension(crate::gamefile::EXT) };
        match crate::gamefile::export(&self.project, &out, false) {
            Ok((n, bytes)) => {
                let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                self.sim.note(format!("내보냄: {} — 파일 {n} 개, {} KB → {} KB", out.display(), bytes.div_ceil(1024), size.div_ceil(1024)), false);
            }
            Err(e) => self.sim.note(format!("내보내기 실패: {e}"), true),
        }
    }

    /// File > Import game: `.m42game` 을 고르고, 풀 부모 폴더를 고르면 그 아래 id 폴더로 풀어 연다.
    fn import_dialog(&mut self, ctx: &egui::Context) {
        let Some(file) = rfd::FileDialog::new()
            .set_directory(&self.projects_root)
            .add_filter("MONO42 game", &[crate::gamefile::EXT, "zip"])
            .set_title("Import game")
            .pick_file()
        else {
            return;
        };
        // 먼저 읽어 보고 (틀린 파일이면 폴더를 묻기 전에 알림)
        if let Err(e) = crate::gamefile::read_files(&file) {
            self.sim.note(format!("가져오기 실패: {e}"), true);
            return;
        }
        let Some(parent) = rfd::FileDialog::new().set_directory(&self.projects_root).set_title("Import into folder").pick_folder() else {
            return;
        };
        match crate::gamefile::import(&file, &parent).and_then(|dir| Project::open(&dir).map(|p| (dir, p))) {
            Ok((dir, p)) => {
                self.projects_root = parent;
                self.set_project(p, ctx);
                self.sim.note(format!("가져옴: {}", dir.display()), false);
            }
            Err(e) => self.sim.note(format!("가져오기 실패: {e}"), true),
        }
    }

    fn new_dialog(&mut self) {
        let templates = project::all_templates();
        // 기본: 지금 프로젝트의 틀 (같은 흐름으로 하나 더), 없으면 첫 번째
        let pick = templates.iter().position(|t| t.info.name == self.project.cart.template).unwrap_or(0);
        self.new_dlg = Some(NewDlg {
            title: String::new(),
            folder: String::new(),
            folder_edited: false,
            parent: self.projects_root.clone(),
            templates,
            pick,
            err: None,
            place: true,
        });
    }

    fn new_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.new_dlg.take() else { return };
        let mut open = true;
        let mut create = false;
        let mut cancel = false;
        theme::window_centered(ctx, "New project", &mut open, [560.0, 440.0], d.place, [true, false], |ui| {
            egui::Grid::new("new_project").num_columns(2).show(ui, |ui| {
                theme::field(ui, "title");
                if ui.add(egui::TextEdit::singleline(&mut d.title).hint_text("예: 별 줍는 로봇")).changed()
                    && !d.folder_edited
                {
                    d.folder = project::slug(&d.title);
                }
                ui.end_row();
                theme::field(ui, "folder");
                if ui.add(egui::TextEdit::singleline(&mut d.folder).hint_text("영문 이름 (robo-star)")).changed() {
                    d.folder_edited = true;
                }
                ui.end_row();
                theme::field(ui, "location");
                ui.horizontal(|ui| {
                    ui.label(theme::text(ui, d.parent.display().to_string(), Tone::Dim));
                    if ui.button("Choose…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().set_directory(&d.parent).pick_folder() {
                            d.parent = p;
                        }
                    }
                });
                ui.end_row();
            });
            ui.add_space(8.0);
            theme::head(ui, "틀 (TEMPLATE)");
            for (i, t) in d.templates.iter().enumerate() {
                let mark = if t.dir.is_some() { "  · 내 틀" } else { "" };
                let r = ui.selectable_label(d.pick == i, format!("{}  ({}){mark}", t.info.title, t.info.name));
                if r.clicked() {
                    d.pick = i;
                }
                if !t.info.description.is_empty() {
                    ui.indent(("tpl", i), |ui| ui.label(theme::text(ui, &t.info.description, Tone::Dim)));
                }
            }
            if let Some(e) = &d.err {
                ui.add_space(6.0);
                ui.label(theme::text(ui, e, Tone::Err));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let ok = !d.title.trim().is_empty() && !d.folder.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new("Create")).clicked() {
                    create = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        d.place = false;
        open &= !cancel;
        if create {
            let dir = d.parent.join(d.folder.trim());
            match d
                .templates
                .get(d.pick)
                .ok_or("no template".to_string())
                .and_then(|t| Project::create(&dir, t, d.title.trim()))
            {
                Ok(p) => {
                    self.projects_root = d.parent.clone();
                    self.set_project(p, ctx);
                    return;
                }
                Err(e) => d.err = Some(e),
            }
        }
        if open {
            self.new_dlg = Some(d);
        }
    }

    fn mcp_dialog_ui(&mut self, ctx: &egui::Context) {
        let mut open = self.mcp_dlg;
        let mut write = false;
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        theme::dialog(ctx, "MCP server", &mut open, "Close", |ui| {
            ui.label("Claude Code 가 MONO42 도구(sim_run · sim_explore · api_reference · template_list · project_new)를 쓰게 한다.");
            ui.label(theme::text(ui, "서버는 Claude Code 가 켠다 (stdio): Studio 창이 꺼져 있어도 된다.", Tone::Dim));
            ui.add_space(8.0);
            theme::head(ui, "이 프로젝트");
            match &self.project.dir {
                Some(d) if self.project.has_mcp_json() => {
                    ui.label(theme::text(ui, format!("✓ {}", d.join(project::MCP_JSON).display()), Tone::Ok));
                    ui.label(theme::text(ui, "이 폴더에서 claude 를 켜면 붙는다 (처음에 쓸지 묻는다).", Tone::Dim));
                }
                Some(_) => {
                    ui.label(theme::text(ui, ".mcp.json 없음", Tone::Warn));
                    if ui.button("Write .mcp.json").clicked() {
                        write = true;
                    }
                }
                None => {
                    ui.label(theme::text(
                        ui,
                        "메모리 예시 — File > New project 로 폴더를 만들면 같이 생긴다.",
                        Tone::Dim,
                    ));
                }
            }
            ui.add_space(8.0);
            theme::head(ui, "모든 폴더에서 (사용자 범위)");
            let cmd = format!("claude mcp add --scope user mono42 -- \"{exe}\" mcp");
            ui.label(theme::text(ui, &cmd, Tone::Info));
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(cmd.clone());
            }
            if std::env::var_os("ANTHROPIC_API_KEY").is_some() {
                ui.add_space(8.0);
                ui.label(theme::text(
                    ui,
                    "주의: ANTHROPIC_API_KEY 가 설정돼 있다. Claude Code 가 구독 대신 API 로 과금될 수 있다.",
                    Tone::Warn,
                ));
            }
        });
        self.mcp_dlg = open;
        if write {
            match self.project.write_claude_files() {
                Ok(()) => self.sim.note("CLAUDE.md · .mcp.json 을 다시 씀", false),
                Err(e) => self.sim.note(format!(".mcp.json: {e}"), true),
            }
        }
    }

    /// MCP 프로세스가 보낸 요청 (studio_* 도구)을 처리한다.
    fn poll_link(&mut self, ctx: &egui::Context) {
        let reqs: Vec<crate::link::Req> = match &self.link {
            Some((_, rx)) => rx.try_iter().collect(),
            None => return,
        };
        for r in reqs {
            let v = self.handle_link(&r.cmd, &r.args, ctx).unwrap_or_else(|e| serde_json::json!({ "error": e }));
            let _ = r.reply.send(v);
        }
    }

    fn link_status(&self) -> serde_json::Value {
        let vm = self.sim.vm();
        let state = if self.sim.error.is_some() {
            "error"
        } else if self.sim.running() {
            "running"
        } else if self.sim.paused {
            "paused"
        } else {
            "stopped"
        };
        serde_json::json!({
            "project": {
                "dir": self.project.dir.as_ref().map(|d| d.display().to_string()),
                "title": self.project.cart.title,
                "template": self.project.cart.template,
                "entry": self.project.cart.entry,
            },
            "editor": { "file": self.open_file, "unsaved": self.dirty() },
            "sim": {
                "state": state,
                "frame": vm.frames(),
                "fps": self.sim.fps,
                "error": self.sim.error,
                "heap_used": vm.heap_used(),
                "heap_peak": vm.heap_peak(),
                "ops_last": vm.instr(),
            },
        })
    }

    fn handle_link(
        &mut self,
        cmd: &str,
        args: &serde_json::Value,
        ctx: &egui::Context,
    ) -> Result<serde_json::Value, String> {
        use serde_json::{json, Value};
        let uint = |k: &str, d: u64, max: u64| args.get(k).and_then(Value::as_u64).unwrap_or(d).min(max);
        let png =
            |sim: &Sim, scale: u64| mono42_mcp::base64(&crate::cli::encode_png(sim.vm().framebuffer(), scale as usize));
        match cmd {
            "status" => Ok(self.link_status()),
            "screen" => {
                Ok(json!({ "frame": self.sim.vm().frames(), "png": png(&self.sim, uint("scale", 2, 3).max(1)) }))
            }
            "console" => {
                let n = uint("lines", 50, 500) as usize;
                let skip = self.sim.log.len().saturating_sub(n);
                let lines: Vec<&str> = self.sim.log.iter().skip(skip).map(|l| l.text.as_str()).collect();
                Ok(json!({ "lines": lines }))
            }
            "press" => {
                // 창의 게임을 그 자리에서 이어서 n 프레임 돌린다 (실시간이 아니라 바로). 프레임 번호는 지금부터 0.
                let press = crate::cli::parse_press(args.get("press").and_then(Value::as_str).unwrap_or(""))?;
                let n = uint("frames", 30, 900) as u32;
                if self.sim.net.is_some() {
                    return Err("2인용으로 이어져 있다 — 시험은 `run DIR --link` 로".into());
                }
                if !self.sim.vm().running() {
                    return Err(format!("시뮬레이터가 멈춰 있다: {}", self.sim.error.clone().unwrap_or_default()));
                }
                let before = self.sim.pushed;
                let mut ran = 0;
                while ran < n && self.sim.error.is_none() {
                    press.step(&mut self.sim, ran);
                    ran += 1;
                }
                self.sim.set_touch(self.touch); // 다시 창의 마우스 · 패드로
                self.sim.set_tilt(self.tilt.0, self.tilt.1);
                let new = (self.sim.pushed - before) as usize;
                let lines: Vec<&str> =
                    self.sim.log.iter().skip(self.sim.log.len().saturating_sub(new)).map(|l| l.text.as_str()).collect();
                ctx.request_repaint();
                Ok(json!({
                    "ran": ran,
                    "frame": self.sim.vm().frames(),
                    "log": lines,
                    "error": self.sim.error,
                    "png": png(&self.sim, uint("scale", 2, 3).max(1)),
                }))
            }
            "open" => {
                let dir = args.get("dir").and_then(Value::as_str).ok_or("dir 이 필요")?;
                let p = Project::open(std::path::Path::new(dir))?;
                self.set_project(p, ctx);
                Ok(self.link_status())
            }
            "reload" => {
                self.run(ctx);
                Ok(self.link_status())
            }
            _ => Err(format!("unknown cmd {cmd}")),
        }
    }

    /// 터미널 창에서 이 프로젝트의 Claude Code 를 켠다. `.mcp.json` 이 없으면 먼저 쓴다 (예전에 만든 프로젝트).
    fn open_terminal(&mut self, prompt: Option<&str>) {
        let Some(dir) = self.project.dir.clone() else {
            self.sim.note("메모리 예시는 폴더가 없다 — File > New project 로 먼저 만든다", true);
            return;
        };
        self.save_current();
        if !self.project.has_mcp_json() {
            if let Err(e) = self.project.write_claude_files() {
                self.sim.note(format!(".mcp.json: {e}"), true);
            }
        }
        match crate::terminal::open_claude(&dir, prompt, &self.term_app) {
            Ok(()) => self.sim.note(format!("터미널에서 Claude Code 를 켬: {}", dir.display()), false),
            Err(e) => self.sim.note(format!("터미널을 열지 못함: {e}"), true),
        }
    }

    /// Studio 안 터미널에서 Claude Code 를 켠다 (있던 것은 끝낸다).
    fn start_term(&mut self, ctx: &egui::Context, prompt: Option<&str>) {
        let Some(dir) = self.project.dir.clone() else {
            self.sim.note("메모리 예시는 폴더가 없다 — File > New project 로 먼저 만든다", true);
            return;
        };
        self.save_current();
        if !self.project.has_mcp_json() {
            if let Err(e) = self.project.write_claude_files() {
                self.sim.note(format!(".mcp.json: {e}"), true);
            }
        }
        self.term = None;
        match crate::term::Term::spawn(&dir, prompt, ctx.clone(), 24, 80) {
            Ok(t) => {
                self.term = Some(t);
                if self.term_right {
                    self.show_term_right = true;
                } else {
                    self.show_console = true;
                    self.bottom_term = true;
                }
                ctx.memory_mut(|m| m.request_focus(term_id()));
            }
            Err(e) => self.sim.note(format!("터미널을 켜지 못함: {e}"), true),
        }
    }

    /// 아래 패널 머리: 다른 패널과 같은 구역 제목 막대 안에 CONSOLE | TERMINAL | DEVICE CLI 탭
    /// (터미널이 오른쪽에 있으면 CONSOLE | DEVICE CLI). 탭마다 오른쪽에 켜기 · 끄기.
    fn bottom_tabs(&mut self, ui: &mut egui::Ui) {
        let bar = theme::section(ui, "");
        let mut start = false;
        let mut connect = false;
        let tabs: &[(u8, &str)] =
            if self.term_right { &[(0, "CONSOLE"), (2, "DEVICE CLI")] } else { &[(0, "CONSOLE"), (1, "TERMINAL"), (2, "DEVICE CLI")] };
        let cur = if self.bottom_dev { 2 } else if self.bottom_term { 1 } else { 0 };
        in_bar(ui, bar, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            for &(k, name) in tabs {
                let on = cur == k;
                let t = theme::text(ui, name, if on { Tone::Head } else { Tone::Dim });
                if ui.add(egui::Button::new(t).frame(on).selected(on)).clicked() {
                    self.bottom_term = k == 1;
                    self.bottom_dev = k == 2;
                }
            }
        });
        if self.bottom_dev {
            in_bar(ui, bar, egui::Layout::right_to_left(egui::Align::Center), |ui| connect = self.dev_cli_controls(ui));
        } else if self.bottom_term {
            in_bar(ui, bar, egui::Layout::right_to_left(egui::Align::Center), |ui| start = self.term_controls(ui));
        }
        if start {
            self.start_term(ui.ctx(), None);
        }
        if connect {
            self.connect_dev_cli(ui.ctx());
        }
    }

    /// DEVICE CLI 머리 오른쪽: Disconnect · Connect / Reconnect · 상태 · 포트. 붙기를 눌렀으면 true.
    /// 끊겼으면 (기기 리셋 · 업데이트로 포트가 사라짐) 1 초마다 다시 붙어 본다.
    fn dev_cli_controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut connect = false;
        let exited = self.dev_cli.as_mut().is_some_and(|t| t.exited());
        if exited && self.dev_cli_retry.elapsed() > Duration::from_secs(1) {
            self.dev_cli_retry = Instant::now();
            if crate::device::find_cli_port().is_some() {
                connect = true;
            }
            ui.ctx().request_repaint_after(Duration::from_secs(1));
        }
        if self.dev_cli.is_some() && ui.button("Disconnect").clicked() {
            self.dev_cli = None;
        }
        let l = if self.dev_cli.is_some() { "Reconnect" } else { "Connect" };
        if ui.button(l).clicked() {
            connect = true;
        }
        if let Some(t) = &self.dev_cli {
            let (st, tone) = if exited { ("끊김 — 기다리는 중", Tone::Warn) } else { ("● 연결됨", Tone::Ok) };
            ui.add(egui::Label::new(theme::text(ui, st, tone)).selectable(false));
            ui.add(egui::Label::new(theme::text(ui, t.dir.display().to_string(), Tone::Dim)).truncate().selectable(false));
        } else if let Some(e) = &self.dev_cli_err {
            ui.add(egui::Label::new(theme::text(ui, e, Tone::Err)).truncate().selectable(false));
        }
        connect
    }

    fn connect_dev_cli(&mut self, ctx: &egui::Context) {
        self.dev_cli = None;
        let Some(port) = crate::device::find_cli_port() else {
            self.dev_cli_err = Some("기기를 찾지 못했다 (USB CAFE:4D42 / 4D43)".into());
            return;
        };
        match crate::term::Term::open_serial(&port, ctx.clone(), 24, 80) {
            Ok(t) => {
                self.dev_cli = Some(t);
                self.dev_cli_err = None;
                ctx.memory_mut(|m| m.request_focus(dev_cli_id()));
                // 프롬프트가 보이게 빈 줄 하나 (MONO42_CLI_SEND = 붙자마자 보낼 명령, 캡처용)
                if let Some(t) = &self.dev_cli {
                    t.write(b"\r");
                    if let Ok(c) = std::env::var("MONO42_CLI_SEND") {
                        t.write(format!("{c}\r").as_bytes());
                    }
                }
            }
            Err(e) => self.dev_cli_err = Some(format!("{e} — 다른 프로그램 (baram-term 등) 이 쥐고 있으면 놓는다")),
        }
    }

    fn dev_cli_body(&mut self, ui: &mut egui::Ui) {
        match &mut self.dev_cli {
            Some(t) => t.ui(ui, dev_cli_id()),
            None => {
                theme::inset(ui, |ui| {
                    let msg = "Connect 를 누르면 기기 CLI (USB CDC 0) 에 붙는다. 터미널을 눌러 키보드를 잡는다. \
                               업데이트 (CDC 1) 와는 다른 포트라 같이 써도 된다. baram-term 이 이 포트를 쥐고 있으면 먼저 놓는다.";
                    ui.add(egui::Label::new(theme::text(ui, msg, Tone::Dim)).wrap());
                });
            }
        }
    }

    /// 터미널 머리 오른쪽 (오른쪽에서 왼쪽으로): Stop · Start / Restart · 상태 · 폴더. 켜기를 눌렀으면 true.
    fn term_controls(&mut self, ui: &mut egui::Ui) -> bool {
        let mut start = false;
        let exited = self.term.as_mut().is_some_and(|t| t.exited());
        let has_dir = self.project.dir.is_some();
        if self.term.is_some() && !exited && ui.button("Stop").clicked() {
            self.term = None;
        }
        let l = if self.term.is_some() { "Restart" } else { "Start Claude Code" };
        if ui.add_enabled(has_dir, egui::Button::new(l)).clicked() {
            start = true;
        }
        if let Some(t) = &self.term {
            let (st, tone) = if exited { ("끝남", Tone::Warn) } else { ("● 실행 중", Tone::Ok) };
            ui.add(egui::Label::new(theme::text(ui, st, tone)).selectable(false));
            let name = t.dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let title = t.title();
            let s = if title.is_empty() { name } else { format!("{name} — {title}") };
            ui.add(egui::Label::new(theme::text(ui, s, Tone::Dim)).truncate().selectable(false));
        }
        start
    }

    /// 터미널 본문 (아래 탭 · 오른쪽 패널 같이).
    fn term_body(&mut self, ui: &mut egui::Ui) {
        match &mut self.term {
            Some(t) => t.ui(ui, term_id()),
            None => {
                theme::inset(ui, |ui| {
                    let msg = if self.project.dir.is_some() {
                        "Start Claude Code 를 누르면 이 프로젝트 폴더에서 Claude Code 가 켜진다. 터미널을 눌러 키보드를 잡는다 (한글 입력 됨)."
                    } else {
                        "메모리 예시는 폴더가 없다 — File > New project 로 먼저 만든다."
                    };
                    ui.add(egui::Label::new(theme::text(ui, msg, Tone::Dim)).wrap());
                });
            }
        }
    }

    /// 오른쪽 끝 터미널 패널 (View > Terminal position > Right). 제목 막대는 다른 패널과 같은 구역 제목.
    fn term_right_panel(&mut self, ui: &mut egui::Ui) {
        let bar = theme::section(ui, "Terminal");
        let mut start = false;
        in_bar(ui, bar, egui::Layout::right_to_left(egui::Align::Center), |ui| start = self.term_controls(ui));
        ui.add_space(4.0);
        self.term_body(ui);
        if start {
            self.start_term(ui.ctx(), None);
        }
    }

    fn ask_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.ask.take() else { return };
        let mut open = true;
        let mut go = false;
        let mut go_studio = false;
        let mut cancel = false;
        theme::window_centered(ctx, "Ask Claude Code", &mut open, [560.0, 360.0], false, [true, false], |ui| {
            ui.label(theme::text(
                ui,
                "만들고 싶은 게임을 적는다 (장르 · 스토리 · 캐릭터 · 규칙). Claude Code 가 이 프로젝트 폴더에서 켜지고 이 글을 첫 요청으로 받는다 (Studio 안 터미널 또는 터미널 창).",
                Tone::Dim,
            ));
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::multiline(&mut text)
                    .hint_text("예: 우주 고양이가 생선을 모으는 게임. 주인공 이름은 나비, 생선 15개를 모으면 엔딩. 말투는 반말.")
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ok = !text.trim().is_empty();
                if ui.add_enabled(ok, egui::Button::new("Open in Studio")).clicked() {
                    go_studio = true;
                }
                if ui.add_enabled(ok, egui::Button::new("Open in terminal window")).clicked() {
                    go = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if go {
            self.open_terminal(Some(&text));
            return;
        }
        if go_studio {
            self.start_term(ctx, Some(&text));
            return;
        }
        if open && !cancel {
            self.ask = Some(text);
        }
    }

    fn info_dialog(&mut self) {
        let c = &self.project.cart;
        self.info_dlg = Some(InfoDlg {
            title: c.title.clone(),
            author: c.author.clone(),
            version: c.version.clone(),
            fps: c.fps,
            builtin: c.builtin,
            err: None,
            place: true,
        });
    }

    fn info_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.info_dlg.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        let cover = match (self.project.cart.cover.as_str(), self.project.cover_problem()) {
            ("", _) => ("none — the device captures the game screen".to_string(), Tone::Dim),
            (c, None) => (format!("{c} (200×150)"), Tone::Dim),
            (_, Some(e)) => (e, Tone::Err),
        };
        theme::window_centered(ctx, "Game info", &mut open, [460.0, 290.0], d.place, [true, false], |ui| {
            ui.label(theme::text(ui, "cart.json — 기기 런처에 보이는 정보", Tone::Dim));
            ui.add_space(6.0);
            egui::Grid::new("game_info").num_columns(2).show(ui, |ui| {
                theme::field(ui, "title");
                ui.text_edit_singleline(&mut d.title);
                ui.end_row();
                theme::field(ui, "author");
                ui.text_edit_singleline(&mut d.author);
                ui.end_row();
                theme::field(ui, "version");
                ui.text_edit_singleline(&mut d.version);
                ui.end_row();
                theme::field(ui, "fps");
                ui.add(egui::DragValue::new(&mut d.fps).range(1..=60));
                ui.end_row();
                theme::field(ui, "cover");
                ui.label(theme::text(ui, &cover.0, cover.1)).on_hover_text("cover.pbm — tools/png2cover.py (docs/13-cover.md)");
                ui.end_row();
                theme::field(ui, "builtin");
                ui.checkbox(&mut d.builtin, "Include in default firmware").on_hover_text(
                    "켜면 펌웨어 빌드가 이 게임을 기본 내장 (tools/builtin-games.py). 끄면 원하는 사람만 받아서 기기에 올린다",
                );
                ui.end_row();
            });
            if let Some(e) = &d.err {
                ui.label(theme::text(ui, e, Tone::Err));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        d.place = false;
        open &= !cancel;
        if save {
            self.save_current();
            match self.project.update_cart(&d.title, &d.author, &d.version, d.fps, d.builtin) {
                Ok(()) => {
                    self.watch = self.project.snapshot();
                    if self.open_file == project::CART {
                        self.load_editor(project::CART);
                    }
                    self.sim.note(format!("게임 정보 저장: {} · {}", self.project.cart.title, self.project.cart.author), false);
                    self.run(ctx);
                    return;
                }
                Err(e) => d.err = Some(e),
            }
        }
        if open {
            self.info_dlg = Some(d);
        }
    }

    fn template_dialog(&mut self) {
        let c = &self.project.cart;
        self.tpl_dlg = Some(TplDlg {
            info: TemplateInfo {
                name: project::slug(&c.id),
                title: c.title.clone(),
                description: format!("{} 에서 만든 틀", c.title),
            },
            err: None,
            place: true,
        });
    }

    fn template_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tpl_dlg.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        theme::window_centered(ctx, "Save as template", &mut open, [520.0, 300.0], d.place, [true, false], |ui| {
            ui.label(theme::text(
                ui,
                "지금 프로젝트의 파일을 틀로 저장한다. New project 에서 골라 같은 흐름으로 새 게임을 만든다.",
                Tone::Dim,
            ));
            ui.add_space(6.0);
            egui::Grid::new("save_template").num_columns(2).show(ui, |ui| {
                theme::field(ui, "name");
                ui.text_edit_singleline(&mut d.info.name);
                ui.end_row();
                theme::field(ui, "title");
                ui.text_edit_singleline(&mut d.info.title);
                ui.end_row();
                theme::field(ui, "about");
                ui.add(egui::TextEdit::multiline(&mut d.info.description).desired_rows(2));
                ui.end_row();
            });
            if let Some(e) = &d.err {
                ui.label(theme::text(ui, e, Tone::Err));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        d.place = false;
        open &= !cancel;
        if save {
            self.save_current();
            match self.project.save_as_template(&d.info) {
                Ok(dir) => {
                    self.sim.note(format!("틀 저장: {} ({})", d.info.name, dir.display()), false);
                    return;
                }
                Err(e) => d.err = Some(e),
            }
        }
        if open {
            self.tpl_dlg = Some(d);
        }
    }

    /// 미러로 받은 기기 화면 (한 줄 50 B, MSB 왼쪽, 1 = 검정).
    fn mirror_image(&self, fb: &[u8]) -> ColorImage {
        let (on, off) = if self.rlcd_view { (RLCD_BLACK, RLCD_WHITE) } else { (Color32::BLACK, Color32::WHITE) };
        let row = rt::SCREEN_W / 8;
        let mut px = Vec::with_capacity(rt::SCREEN_W * rt::SCREEN_H);
        for y in 0..rt::SCREEN_H {
            for x in 0..rt::SCREEN_W {
                let b = fb.get(y * row + x / 8).copied().unwrap_or(0) & (0x80 >> (x % 8));
                px.push(if b != 0 { on } else { off });
            }
        }
        ColorImage::new([rt::SCREEN_W, rt::SCREEN_H], px)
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
                if ui.button(m.item("New project…")).clicked() {
                    self.new_dialog();
                }
                if ui.button(m.item("Open project…")).clicked() {
                    self.open_dialog(ui.ctx());
                }
                if ui.button(m.item("Save                ⌘S")).clicked() {
                    self.save_and_run(ui.ctx());
                }
                if ui
                    .button(m.item("Save copy as…"))
                    .on_hover_text("지금 프로젝트를 새 폴더로 복사해 연다 (예제를 고쳐 남길 때)")
                    .clicked()
                {
                    self.copy_dialog(ui.ctx());
                }
                theme::menu_sep(ui);
                if ui
                    .button(m.item("Export game…"))
                    .on_hover_text("지금 게임을 압축 파일 하나 (.m42game) 로 — 다른 사람에게 주거나 옮길 때 (CLAUDE.md · 플레이 기록은 뺌)")
                    .clicked()
                {
                    self.export_dialog();
                }
                if ui
                    .button(m.item("Import game…"))
                    .on_hover_text(".m42game 을 골라 폴더로 풀고 연다")
                    .clicked()
                {
                    self.import_dialog(ui.ctx());
                }
                theme::menu_sep(ui);
                m.sub(ui, "Examples", false, |ui, m| {
                    // 누르면 메모리 프로젝트로 바로 연다 (폴더 없음 — 남기려면 Save copy as)
                    let mut open = None;
                    for t in project::examples() {
                        if ui.button(m.item(&t.info.title)).on_hover_text(&t.info.description).clicked() {
                            open = Some(Project::example(&t));
                        }
                    }
                    theme::menu_sep(ui);
                    for t in project::builtin_templates() {
                        let label = format!("{}  (template)", t.info.title);
                        if ui.button(m.item(&label)).on_hover_text(&t.info.description).clicked() {
                            open = Some(Project::scratch(&t));
                        }
                    }
                    if let Some(p) = open {
                        let title = p.cart.title.clone();
                        self.set_project(p, ui.ctx());
                        self.sim.note(format!("예제 {title} (메모리) — 남기려면 File > Save copy as"), false);
                        ui.close();
                    }
                });
                theme::menu_sep(ui);
                if ui.button(m.item("Save as template…")).clicked() {
                    self.template_dialog();
                }
                theme::menu_sep(ui);
                if ui.button(m.item("Quit")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            theme::menu_top(ui, "Edit", false, false, |ui, m| {
                let rep = if cfg!(target_os = "macos") { "⌘⌥F" } else { "Ctrl+H" };
                if ui.button(m.item("Find                ⌘F")).clicked() {
                    self.open_find(ui.ctx(), false);
                }
                if ui.button(m.item(&format!("Replace             {rep}"))).clicked() {
                    self.open_find(ui.ctx(), true);
                }
            });
            theme::menu_top(ui, "Project", false, false, |ui, m| {
                if ui.button(m.item("Game info…")).on_hover_text("제목 · 제작자 · 판 · fps (cart.json)").clicked() {
                    self.info_dialog();
                }
                if ui.button(m.item("Open design.md")).clicked() {
                    self.open_in_editor(project::DESIGN_MD);
                }
                let _ = ui.button(m.item("Check assets"));
            });
            theme::menu_top(ui, "Run", true, false, |ui, m| {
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
                let has_save = self.project.read(rt::SAVE_FILE).is_some();
                if ui
                    .add_enabled(has_save, egui::Button::new(m.item("Clear save data")))
                    .on_hover_text("save.m42 를 지우고 새 게임으로")
                    .clicked()
                {
                    self.clear_save(ui.ctx());
                }
                theme::menu_sep(ui);
                let sound = if self.audio.device.is_some() { "Sound" } else { "Sound (no audio device)" };
                m.check(ui, &mut self.sound_on, sound); // 끄면 다음 프레임에 쌓인 소리도 버린다
                if ui.button(m.item("Gamepad…")).clicked() {
                    self.pads.show_window();
                }
                theme::menu_sep(ui);
                m.check(ui, &mut self.sim.pace, "Device speed")
                    .on_hover_text("프레임마다 기기 시간을 어림해 (Lua 명령 + 그리기) 그만큼 늦게 돈다 — 기기에서 끊기는지 보기");
                m.sub(ui, "Device profile", true, |ui, m| {
                    for p in crate::devspeed::PROFILES {
                        let mut cur = self.sim.profile.name;
                        if m.radio(ui, &mut cur, p.name, p.name).on_hover_text(p.hint).clicked() {
                            self.sim.profile = p;
                        }
                    }
                });
                if ui.button(m.item("Clear console")).clicked() {
                    self.sim.clear_log();
                }
            });
            theme::menu_top(ui, "Device", false, false, |ui, m| {
                if ui.button(m.item("Device update…")).clicked() && self.update_dlg.is_none() && self.setup_dlg.is_none() {
                    self.update_dlg = Some(crate::update_ui::UpdateDlg::new(self.fw_bin.clone(), self.asset_bin.clone(), self.asset_file, self.rf_bin.clone(), self.update_github, ui.ctx()));
                }
                if ui
                    .button(m.item("New board setup…"))
                    .on_hover_text("빈 보드에 부트로더부터 차례로 넣고 점검한다. 부트로더만 업데이트할 때도")
                    .clicked()
                    && self.setup_dlg.is_none()
                    && self.update_dlg.as_ref().is_none_or(|d| !d.busy())
                {
                    self.update_dlg = None; // 같은 포트를 쓴다
                    self.setup_dlg = Some(crate::setup_ui::SetupDlg::new(ui.ctx()));
                }
                if ui.button(m.item("Device games…")).clicked() && self.games_dlg.is_none() {
                    if !self.conn.enabled() {
                        self.conn.set_enabled(true);
                    }
                    self.games_dlg = Some(crate::games_ui::GamesDlg::new(&self.conn));
                }
                if ui.button(m.item("Device info…")).on_hover_text("모델 · 판 · 기능 · 부품 (펌웨어 66)").clicked() && self.devinfo_dlg.is_none() {
                    if !self.conn.enabled() {
                        self.conn.set_enabled(true);
                    }
                    self.devinfo_dlg = Some(crate::info_ui::InfoDlg::new(&self.conn));
                }
                theme::menu_sep(ui);
                let on = self.conn.enabled();
                if ui.button(m.item(if on { "Disconnect" } else { "Connect" }))
                    .on_hover_text("기기 USB (CDC 1) 를 열어 두고 1 초마다 PING — 런처에 Studio 아이콘. 펌웨어 PC 도구를 쓸 때는 Disconnect")
                    .clicked()
                {
                    self.conn.set_enabled(!on);
                }
                let _ = ui.button(m.item("Push && run"));
                let _ = ui.button(m.item("Screenshot"));
            });
            theme::menu_top(ui, "AI", false, false, |ui, m| {
                // Claude Code 켜기 (자주 쓰는 순서). Claude Code 는 폴더에서 일하므로, 메모리 프로젝트 (예제 · 처음 예시) 면
                // 먼저 Save copy as 로 폴더에 복사하고 이어서 켠다 (꺼 두면 왜 안 되는지 모른다)
                let tip = if self.project.dir.is_some() { "" } else { "메모리 프로젝트 — 먼저 폴더로 복사한다 (Save copy as)" };
                let item = |ui: &mut egui::Ui, label: &str| {
                    let r = ui.button(m.item(label));
                    if tip.is_empty() { r } else { r.on_hover_text(tip) }
                };
                if item(ui, "Claude Code in Studio").clicked() && self.ensure_dir(ui.ctx()) {
                    self.start_term(ui.ctx(), None);
                }
                if item(ui, "Ask Claude Code…").clicked() && self.ensure_dir(ui.ctx()) {
                    self.ask = Some(String::new());
                }
                if item(ui, "Open in terminal window").clicked() && self.ensure_dir(ui.ctx()) {
                    self.open_terminal(None);
                }
                let has_dir = self.project.dir.is_some();
                if let Some(d) = self.project.dir.clone() {
                    if ui.button(m.item("Copy command")).clicked() {
                        ui.ctx().copy_text(format!("cd \"{}\" && claude", d.display()));
                        self.sim.note("복사함: 터미널에 붙여 넣으면 이 프로젝트에서 Claude Code 가 열린다", false);
                    }
                }
                theme::menu_sep(ui);
                if ui.add_enabled(has_dir, egui::Button::new(m.item("Update CLAUDE.md · .mcp.json"))).clicked() {
                    match self.project.write_claude_files() {
                        Ok(()) => self.sim.note("CLAUDE.md · .mcp.json 을 다시 씀", false),
                        Err(e) => self.sim.note(format!("CLAUDE.md: {e}"), true),
                    }
                }
                if ui.button(m.item("MCP server settings…")).clicked() {
                    self.mcp_dlg = true;
                }
                if cfg!(target_os = "macos") {
                    m.sub(ui, "Terminal app", true, |ui, m| {
                        for app in crate::terminal::MAC_APPS {
                            let mut cur = self.term_app.clone();
                            if m.radio(ui, &mut cur, app.to_string(), app).clicked() {
                                self.term_app = app.to_string();
                            }
                        }
                    });
                }
                ui.add_enabled(false, egui::Button::new(m.item("Chat (API key) — TODO")));
            });
            theme::menu_top(ui, "View", true, false, |ui, m| {
                m.check(ui, &mut self.show_left, "Project panel");
                m.check(ui, &mut self.show_console, "Console");
                m.check(ui, &mut self.show_right, "Simulator");
                if self.term_right {
                    m.check(ui, &mut self.show_term_right, "Terminal");
                }
                m.sub(ui, "Terminal position", true, |ui, m| {
                    let mut cur = self.term_right;
                    if m.radio(ui, &mut cur, true, "Right (VS Code 처럼)").clicked() {
                        self.term_right = true;
                        self.show_term_right = self.show_term_right || self.term.is_some() || self.bottom_term;
                        self.bottom_term = false;
                    }
                    if m.radio(ui, &mut cur, false, "Bottom (Console 옆 탭)").clicked() {
                        self.term_right = false;
                        if self.show_term_right || self.term.is_some() {
                            self.show_console = true;
                            self.bottom_term = true;
                        }
                        self.show_term_right = false;
                    }
                });
                m.check(ui, &mut self.rlcd_view, "RLCD look");
                m.check(ui, &mut self.device_frame, "Device frame");
                m.check(ui, &mut self.perf_overlay, "Perf overlay")
                    .on_hover_text("시뮬레이터 화면에 FPS · Lua 명령 수 · 기기 CPU 부하를 겹쳐 보인다");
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

    /// 도구 줄: DEVICE 고르기 · Connect / Disconnect · Scan │ Run · Stop · Push · Shot (docs/14-device-update.md).
    /// 버튼은 글자가 바뀌어도 폭이 그대로 (`fixed_button`).
    fn device_bar(&mut self, ui: &mut egui::Ui) {
        use crate::conn::Status;
        let (near, ble_err, want_ble) = {
            let s = self.conn.lock();
            (s.ble.clone(), s.ble_err.clone(), s.want.as_deref().is_some_and(crate::ble::is_ble))
        };
        let (status, info, boards, port, job, last, games, store) = {
            let s = self.conn.lock();
            (s.status(), s.info.clone(), s.boards.clone(), s.port.clone(), s.job.clone(), s.last.clone(), s.games.clone(), s.store.clone())
        };
        let connected = status == Status::Connected;
        let idle = job.is_none();
        let game_ok = connected && info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_GAME));
        let files_ok = connected && info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_FILES));
        let label = crate::device::port_label;
        ui.horizontal(|ui| {
            theme::field(ui, "device");
            // 연결 표시: 붙었으면 녹색 원, 아니면 흐린 빈 원
            {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                let c = rect.center();
                if connected {
                    ui.painter().circle_filled(c, 4.5, theme::tone(ui, Tone::Ok));
                } else {
                    ui.painter().circle_stroke(c, 4.0, egui::Stroke::new(1.0, theme::tone(ui, Tone::Dim)));
                }
                r.on_hover_text(if connected { "connected" } else { "not connected" });
            }
            let sel = match (&status, &info) {
                // BLE 는 MAC 끝 네 자리만 (방 화면의 이름과 같다) — 다 쓰면 칸을 넘친다
                (Status::Connected, Some(i)) => match crate::ble::mac(&port) {
                    Some(m) => format!("[BLE] {} {}  {:02X}{:02X}", i.model, i.version, m[4], m[5]),
                    None => label(&port, &format!("{} {}", i.model, i.version)),
                },
                (Status::Looking, _) if want_ble => "[BLE] looking…".to_string(),
                (Status::Looking, _) => "looking…".to_string(),
                (Status::Paused, _) => "paused (Device update)".to_string(),
                (Status::Error(e), _) => e.clone(),
                _ => "not connected".to_string(),
            };
            let mut cb = egui::ComboBox::from_id_salt("devsel").width(320.0).selected_text(sel);
            if matches!(status, Status::Error(_)) {
                cb = cb.wrap_mode(egui::TextWrapMode::Truncate);
            }
            let r = cb.show_ui(ui, |ui| {
                if boards.is_empty() {
                    ui.label(theme::text(ui, "no MONO42 on USB", Tone::Dim));
                }
                for b in &boards {
                    let on = connected && port == b.data;
                    let text = format!("{}{}", label(&b.data, "MONO42"), if b.boot { "  (bootloader)" } else { "" });
                    if ui.add_enabled(!b.boot, egui::Button::selectable(on, text)).on_hover_text(format!("serial {}", b.serial)).clicked() {
                        self.conn.select(Some(b.data.clone()));
                    }
                }
                // BLE: 붙은 기기는 광고를 멈춰 찾은 목록에 없다 — 따로 보인다
                let ble_on = connected && crate::ble::is_ble(&port);
                if ble_on {
                    let _ = ui.selectable_label(true, label(&port, "MONO42")).on_hover_text(&port);
                }
                for f in near.iter().filter(|f| !(ble_on && f.port == port)) {
                    let text = format!("{}{}", label(&f.port, &f.name), f.rssi.map_or(String::new(), |r| format!("  {r} dBm")));
                    if ui.selectable_label(false, text).on_hover_text(&f.port).clicked() {
                        self.conn.select(Some(f.port.clone()));
                    }
                }
                if let Some(e) = &ble_err {
                    ui.label(theme::text(ui, e.clone(), Tone::Dim));
                } else if near.is_empty() && !ble_on {
                    ui.label(theme::text(ui, "BLE: 기기의 무선을 켜고 Scan", Tone::Dim));
                }
            });
            if let Status::Error(e) = &status {
                r.response.on_hover_text(e);
            }
            // 연결 단추: 켜 두었어도 기기가 없으면 (찾는 중 · 오류) Disconnect 가 아니라 Stop (찾기 멈춤)
            let labels = ["Connect", "Disconnect", "Stop"];
            let on = self.conn.enabled();
            let (label, tip) = if !on {
                (labels[0], "기기 USB (CDC 1) 를 열어 두고 1 초마다 PING — 런처에 Studio 아이콘. 꽂으면 저절로 붙음")
            } else if connected {
                (labels[1], "연결 끊기 — 펌웨어 PC 도구를 쓸 때는 Disconnect")
            } else {
                (labels[2], "기기를 찾는 중 (꽂거나, BLE 로 골랐으면 기기의 무선을 켜면 저절로 붙음) — 눌러 찾기를 멈춤")
            };
            if ui.add_enabled_ui(idle, |ui| theme::fixed_button(ui, label, &labels)).inner.on_hover_text(tip).clicked() {
                self.conn.set_enabled(!on);
            }
            if theme::fixed_button(ui, "Scan", &["Scan"]).on_hover_text("꽂힌 보드 · 근처의 BLE 기기 (무선을 켠 것) 찾기 — 5 초").clicked() {
                self.conn.scan();
            }
            ui.separator();
            let id = self.project.cart.id.clone();
            // 내장 게임과 같은 id: SD 로는 보내지 않고 내장 판을 실행 (RAM · FLASH 로는 보내서 그 판을 실행 — 자리를 밝혀서)
            let builtin = games.iter().any(|g| g.id == id && g.builtin) && self.device_target == crate::devfiles::Target::Sd;
            let has_id = !id.is_empty();
            // TARGET: 게임을 넣을 곳. 못 쓰는 칸은 흐리게 (SD 는 카드가 없을 때, RAM · FLASH 는 펌웨어가 지원하기 전) — 가리키면 까닭
            {
                use crate::devfiles::Target;
                theme::field(ui, "target");
                let cur = self.device_target;
                let shown = if connected && self.target_block(info.as_ref(), store.as_ref()).is_some() { format!("{} ✕", cur.label()) } else { cur.label().to_string() };
                let r = egui::ComboBox::from_id_salt("devtarget").width(70.0).selected_text(shown).show_ui(ui, |ui| {
                    for t in Target::ALL {
                        let sup = info.as_ref().is_some_and(|i| t.supported(i));
                        // 막는 까닭: 펌웨어 대기 · 이 게임은 SD 에서만 (둘 다면 둘 다)
                        let mut why: Vec<String> = Vec::new();
                        if connected && !sup {
                            why.push(if t == Target::Sd {
                                "기기에 SD 카드가 없다".into()
                            } else {
                                "기기 펌웨어가 아직 지원하지 않는다 (펌웨어에 부탁해 둠)".into()
                            });
                        }
                        if connected && sup {
                            why.extend(self.fit_reason(t, store.as_ref()));
                        }
                        let why = (!why.is_empty()).then(|| why.join("\n"));
                        let resp = ui.add_enabled(why.is_none(), egui::Button::selectable(cur == t, t.label()));
                        let resp = match &why {
                            Some(w) => resp.on_disabled_hover_text(format!("{}\n\n{w}", t.tip())),
                            None => resp.on_hover_text(t.tip()),
                        };
                        if resp.clicked() {
                            self.device_target = t;
                        }
                    }
                });
                let tip = match self.target_block(info.as_ref(), store.as_ref()) {
                    Some(w) if connected => format!("{}\n\n{w}", cur.tip()),
                    _ => cur.tip().to_string(),
                };
                r.response.on_hover_text(tip);
            }
            let block = if builtin { None } else { self.target_block(info.as_ref(), store.as_ref()) };
            let run_tip = if builtin {
                "내장 게임 — 펌웨어에 든 판을 실행한다 (내장 게임은 SD 로 덮어쓰지 않음)".to_string()
            } else if let Some(w) = &block {
                w.clone()
            } else {
                format!("바뀐 파일만 기기 {} 로 보내고 실행 (F6 은 보내기만)", self.device_target.label())
            };
            // Run / Stop 한 단추: 기기에서 게임이 안 돌면 「▶ Run」 (보내고 실행), 돌고 있으면 켜진 모양 「■ Stop」 (멈춤).
            // 도는 게임은 DEV_INFO · GAME_START / END 알림으로 안다. 폭은 두 글자 중 긴 쪽
            let running = info.as_ref().map(|i| i.cur_game.clone()).filter(|g| connected && !g.is_empty());
            let labels = ["▶ Run", "■ Stop"];
            let (can, tip) = match &running {
                Some(g) => (game_ok && idle, format!("기기에서 {g} 실행 중 — 눌러 멈춤")),
                None => (game_ok && files_ok && idle && has_id && block.is_none(), run_tip.clone()),
            };
            let (icon, text, color) = if running.is_some() {
                ("■", "Stop", theme::tone(ui, Tone::Err))
            } else {
                ("▶", "Run", theme::tone(ui, Tone::Ok))
            };
            if ui.add_enabled_ui(can, |ui| theme::fixed_toggle_icon(ui, icon, color, text, &labels, running.is_some())).inner.on_hover_text(tip).clicked() {
                if running.is_some() {
                    self.conn.job("stop", Box::new(|l, _| crate::devfiles::stop(l).map(|_| crate::conn::JobOut { msg: "멈춤".into(), ..Default::default() })));
                } else {
                    self.device_push(true);
                }
            }
            let push_block = if self.device_target == crate::devfiles::Target::Ram {
                Some("RAM 은 실행만 (남지 않음) — Push 는 SD · FLASH 에서".to_string())
            } else {
                block.clone()
            };
            let push_tip = match (&push_block, builtin) {
                (_, true) => "내장 게임은 보내지 않는다".to_string(),
                (Some(w), _) => w.clone(),
                (None, _) => format!("바뀐 파일만 기기 {} 로 (실행 안 함, F6)", self.device_target.label()),
            };
            if ui.add_enabled_ui(files_ok && idle && has_id && !builtin && push_block.is_none(), |ui| theme::fixed_button(ui, "⇪ Push", &["⇪ Push"])).inner.on_hover_text(push_tip).clicked() {
                self.device_push(false);
            }
            if ui.add_enabled_ui(game_ok && idle, |ui| theme::fixed_button(ui, "Shot", &["Shot"])).inner.on_hover_text("기기 화면을 PNG 로").clicked() {
                self.conn.job(
                    "shot",
                    Box::new(|l, _| {
                        let fb = crate::devfiles::shot(l)?;
                        Ok(crate::conn::JobOut { msg: "화면 받음".into(), shot: Some(fb), ..Default::default() })
                    }),
                );
            }
            // 미러: 켜면 SIMULATOR 패널이 기기 화면을 (기기 게임 프레임이 2.4 ~ 4 ms 느려지니 볼 때만)
            let mirror_ok = connected && info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_MIRROR));
            let mirror_tip = if mirror_ok {
                if self.mirror {
                    format!("기기 화면을 시뮬레이터 패널에 — 받는 중 {:.0} fps. 끄면 시뮬레이터로", self.mirror_fps)
                } else {
                    "켜면 시뮬레이터 패널이 기기 화면을 보여 준다 (바뀐 줄만 받음, 최대 30 fps). 켜 두면 기기 게임 프레임이 2.4 ~ 4 ms 느려지니 볼 때만".into()
                }
            } else if connected {
                "기기 펌웨어가 화면 미러 (V261219R17) 전이다 — Device update 로 올린다".into()
            } else {
                "기기를 연결하면 쓸 수 있다".into()
            };
            if ui.add_enabled_ui(mirror_ok, |ui| theme::fixed_toggle(ui, "Mirror", &["Mirror"], self.mirror && mirror_ok)).inner.on_hover_text(mirror_tip).clicked() {
                self.mirror = !self.mirror;
            }
            ui.separator();
            // 원격 입력: 켜 둔 동안 시뮬레이터 화면 누르기 · TILT 패드가 기기에도 (글자가 같아 폭이 그대로)
            let touch_tip = "켜면 시뮬레이터 화면을 누르는 동안 기기에도 같은 자리를 누른다 (떼면 풂). 끄면 기기는 실제 터치로";
            let remote_ok = game_ok && !self.controller;
            if ui.add_enabled_ui(remote_ok, |ui| ui.add(egui::Button::new("Touch").selected(self.remote_touch).min_size(egui::vec2(0.0, 0.0)))).inner.on_hover_text(touch_tip).clicked() {
                self.remote_touch = !self.remote_touch;
            }
            let tilt_tip = "켜면 STATS 의 TILT 패드 값을 기기 기울기로 넣는다 (IMU 대신). 끄면 기기는 실제 IMU 로";
            if ui.add_enabled_ui(remote_ok, |ui| ui.add(egui::Button::new("Tilt").selected(self.remote_tilt))).inner.on_hover_text(tilt_tip).clicked() {
                self.remote_tilt = !self.remote_tilt;
            }
            ui.separator();
            // 컨트롤러 모드: 기기 → 시뮬레이터 (Touch · Tilt 와 반대 방향이라 같이 켜지 않는다)
            let input_ok = connected && info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_INPUT));
            let ctrl_tip = if input_ok || self.controller {
                "켜면 기기의 버튼 · 터치 · 기울기로 시뮬레이터를 움직인다. 그동안 기기 버튼은 기기 게임 · 런처에 들어가지 않는다 (GRAB). 끄거나 연결이 끊기면 풀림"
            } else if connected {
                "기기 펌웨어가 입력 읽기 (V261219R12) 전이다 — Device update 로 올린다"
            } else {
                "기기를 연결하면 쓸 수 있다"
            };
            let on = self.controller && input_ok;
            let resp = ui.add_enabled_ui(input_ok, |ui| theme::fixed_toggle(ui, "🎮 Controller", &["🎮 Controller"], on)).inner;
            let resp = match &self.dev_input {
                Some(i) if on => resp.on_hover_text(format!(
                    "{ctrl_tip}\n\nbuttons {:08b} · touch {} · tilt {} {} {} mg",
                    i.buttons,
                    if i.touching() { format!("{} {}", i.touch.0, i.touch.1) } else { "—".into() },
                    i.tilt.0,
                    i.tilt.1,
                    i.tilt.2
                )),
                _ => resp.on_hover_text(ctrl_tip),
            };
            if resp.clicked() {
                self.controller = !self.controller;
                if self.controller {
                    self.remote_touch = false;
                    self.remote_tilt = false;
                }
            }
            // 오른쪽: 하는 일 · 결과
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                match (&job, &last) {
                    (Some((name, x, now)), _) => {
                        ui.add(egui::ProgressBar::new(*x).desired_width(220.0).text(format!("{name} {now}")));
                    }
                    (None, Some(Ok(s))) => {
                        ui.add(egui::Label::new(theme::text(ui, s, Tone::Dim)).truncate());
                    }
                    (None, Some(Err(e))) => {
                        ui.add(egui::Label::new(theme::text(ui, e, Tone::Err)).truncate()).on_hover_text(e);
                    }
                    _ => {}
                }
            });
        });
    }

    /// 지금 프로젝트를 기기로 (바뀐 파일만), `run` 이면 이어서 실행. 내장 게임은 보내지 않고 실행만.
    /// 지금 프로젝트를 `t` 에 넣을 수 없는 까닭 (크기 · 파일 수 · 경로 — `devfiles::fit`). 파일 크기는 2 초마다 다시 읽는다.
    fn fit_reason(&mut self, t: crate::devfiles::Target, store: Option<&mono42_proto::StoreInfo>) -> Option<String> {
        let stale = match &self.dev_sizes {
            Some((at, d, _)) => at.elapsed().as_secs_f32() > 2.0 || *d != self.project.dir,
            None => true,
        };
        if stale {
            self.dev_sizes = Some((std::time::Instant::now(), self.project.dir.clone(), crate::devfiles::project_sizes(&self.project)));
        }
        crate::devfiles::fit(t, &self.project.cart.id, &self.dev_sizes.as_ref().unwrap().2, store)
    }

    /// 지금 TARGET 으로 이 프로젝트를 넣을 수 없는 까닭 (없으면 None).
    fn target_block(&mut self, info: Option<&mono42_proto::DevInfo>, store: Option<&mono42_proto::StoreInfo>) -> Option<String> {
        use crate::devfiles::Target;
        let t = self.device_target;
        let info = info?;
        if !t.supported(info) {
            return Some(match t {
                Target::Sd if !info.has(mono42_proto::DEV_FLAG_SD_READY) => "SD 카드가 없다 — TARGET 을 바꾸거나 카드를 꽂는다".into(),
                _ => format!("TARGET {} 은 기기 펌웨어가 아직 지원하지 않는다", t.label()),
            });
        }
        self.fit_reason(t, store)
    }

    fn device_push(&mut self, run: bool) {
        use crate::devfiles::Target;
        let id = self.project.cart.id.clone();
        let target = self.device_target;
        let (builtin, dir, info, store) = {
            let s = self.conn.lock();
            // 내장과 같은 id 는 SD 로 보내지 않는다 (RAM · FLASH 는 보낸다)
            let builtin = target == Target::Sd && s.games.iter().any(|g| g.id == id && g.builtin);
            // 그 자리에 이미 있는 판의 폴더 (없으면 id)
            let dir = match target {
                Target::Ram => id.clone(),
                _ => s.games.iter().find(|g| g.id == id && g.place == target.place()).map(|g| g.dir.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| id.clone()),
            };
            (builtin, dir, s.info.clone(), s.store.clone())
        };
        // 자리를 밝혀 실행 (펌웨어 64 — 같은 id 가 여러 자리에 있을 수 있다). 그전 펌웨어는 자리 없이
        let placed = info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_FLASH_GAMES));
        let place = placed.then(|| if builtin { mono42_proto::WHERE_BUILTIN } else { target.place() });
        // TARGET 으로 넣을 수 없으면 (SD 없음 · 펌웨어 대기 · 크기 · RAM 에 Push) 까닭만 알린다
        if !builtin {
            let why = if !run && target == Target::Ram {
                Some("RAM 은 실행만 (남지 않음) — Push 는 SD · FLASH 에서".to_string())
            } else {
                self.target_block(info.as_ref(), store.as_ref())
            };
            if let Some(w) = why {
                self.sim.note(format!("[device] {w}"), true);
                self.conn.lock().last = Some(Err(w.clone()));
                self.push_alert = Some(format!("넣을 수 없다 — {w}"));
                return;
            }
        }
        self.push_view = Some(PushView { started: std::time::Instant::now(), target, id: id.clone(), run, commit_at: None, builtin });
        // 편집 중인 파일은 먼저 저장 (기기에는 디스크 내용이 간다)
        if self.dirty() {
            self.save_current();
        }
        let files = if builtin { Vec::new() } else { crate::devfiles::project_files(&self.project) };
        let name = if run { format!("run {id}") } else { format!("push {id}") };
        self.conn.job(
            name,
            Box::new(move |l, prog| {
                let t0 = std::time::Instant::now();
                let mut msg = String::new();
                if !builtin {
                    let r = crate::devfiles::install(l, &target.path(&dir), &files, prog)?;
                    msg = format!("{} 보냄 {} · 같음 {} · 지움 {}", target.label(), r.sent, r.same, r.removed);
                    // SD 는 기기가 목록을 다시 읽은 뒤 실행 (플래시 · RAM 은 확정 직후 RUN 을 기기가 5 초까지 기다려 준다)
                    if run && target == Target::Sd && r.sent + r.removed > 0 {
                        // 기기가 목록을 다시 읽을 때까지 (1 초 조용한 뒤)
                        for _ in 0..30 {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            if crate::devfiles::game_list(l)?.iter().any(|g| g.id == id) && t0.elapsed().as_millis() > 1200 {
                                break;
                            }
                        }
                    }
                }
                if run {
                    prog(1.0, "실행".into());
                    crate::devfiles::run(l, &id, place)?;
                    msg = if msg.is_empty() { format!("▶ {id} (내장)") } else { format!("{msg} → ▶ {id}") };
                }
                Ok(crate::conn::JobOut { msg: format!("{msg} ({:.1} s)", t0.elapsed().as_secs_f32()), ..Default::default() })
            }),
        );
    }

    /// 보내는 중 진행 창 (0.3 초 넘게 걸릴 때): 대상 · 게임 · 진행 막대 · 지금 파일, 플래시 · RAM 확정 동안은 걸린 초.
    /// 끝나면 닫고, 실패면 까닭을 알림 창으로.
    fn push_window(&mut self, ctx: &egui::Context) {
        if let Some(v) = &mut self.push_view {
            let (job, last) = {
                let s = self.conn.lock();
                (s.job.clone(), s.last.clone())
            };
            match job {
                Some((_, x, now)) => {
                    if now == "commit" && v.commit_at.is_none() {
                        v.commit_at = Some(std::time::Instant::now());
                    }
                    if v.started.elapsed().as_secs_f32() > 0.3 {
                        let (target, id, run, builtin, commit_at, started) = (v.target, v.id.clone(), v.run, v.builtin, v.commit_at, v.started);
                        let title = if builtin { "Run on device".to_string() } else { format!("{} to {}", if run { "Run" } else { "Push" }, target.label()) };
                        theme::busy(ctx, &title, |ui| {
                            ui.label(theme::text(ui, &id, Tone::Head));
                            ui.add_space(6.0);
                            let (bar, line) = if now == "실행" {
                                (egui::ProgressBar::new(1.0), "실행".to_string())
                            } else if let Some(c) = commit_at {
                                let what = if target == crate::devfiles::Target::Flash { "플래시에 쓰는 중" } else { "RAM 에 올리는 중" };
                                (egui::ProgressBar::new(1.0).animate(true), format!("{what} … {:.0} s", c.elapsed().as_secs_f32()))
                            } else if now.is_empty() {
                                (egui::ProgressBar::new(0.0).animate(true), "기기 파일과 견주는 중".to_string())
                            } else {
                                (egui::ProgressBar::new(x).show_percentage(), now.clone())
                            };
                            ui.add(bar.desired_width(ui.available_width().max(320.0)));
                            ui.add_space(4.0);
                            ui.label(theme::text(ui, line, Tone::Dim));
                            ui.label(theme::text(ui, format!("{:.0} s", started.elapsed().as_secs_f32()), Tone::Dim));
                        });
                        ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    }
                }
                None => {
                    if let Some(Err(e)) = last {
                        self.push_alert = Some(if e.contains("NO_SPACE") { format!("넣을 수 없다 — 기기 자리가 모자란다 ({e})") } else { e });
                    }
                    self.push_view = None;
                }
            }
        }
        if let Some(msg) = self.push_alert.clone() {
            let mut open = true;
            theme::dialog(ctx, "Device", &mut open, "Close", |ui| {
                ui.label(theme::text(ui, msg, Tone::Err));
            });
            if !open {
                self.push_alert = None;
            }
        }
    }

    /// 기기 화면을 PNG 로 저장 (저장 창, 이름은 시각).
    fn save_device_shot(&mut self, fb: &[u8]) {
        let png = match crate::devfiles::shot_png(fb) {
            Ok(p) => p,
            Err(e) => {
                self.sim.note(format!("[device] shot: {e}"), true);
                return;
            }
        };
        let name = format!("{}-device-{}.png", if self.project.cart.id.is_empty() { "mono42" } else { &self.project.cart.id }, chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let mut fd = rfd::FileDialog::new().add_filter("png", &["png"]).set_file_name(&name);
        if let Some(d) = &self.project.dir {
            fd = fd.set_directory(d);
        }
        if let Ok(p) = std::env::var("MONO42_SHOT_OUT") {
            // 캡처 · 시험용: 창 없이 이 경로로
            let _ = std::fs::write(&p, &png);
            self.sim.note(format!("[device] shot → {p}"), false);
            return;
        }
        if let Some(path) = fd.save_file() {
            match std::fs::write(&path, &png) {
                Ok(_) => self.sim.note(format!("[device] shot → {}", path.display()), false),
                Err(e) => self.sim.note(format!("[device] shot: {e}"), true),
            }
        }
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (dev, on) = self.conn.status_line();
            theme::dot(ui, on, if on { Tone::Ok } else { Tone::Dim });
            ui.label(theme::text(ui, dev, if on { Tone::Normal } else { Tone::Dim }));
            theme::sep(ui);
            let sd = self.conn.lock().info.as_ref().map(|i| {
                if i.has(mono42_proto::DEV_FLAG_SD_READY) {
                    format!("SD {:.1} GB free", i.sd_free_kb as f64 / 1024.0 / 1024.0)
                } else {
                    "SD none".into()
                }
            });
            ui.label(theme::text(ui, sd.unwrap_or_else(|| "SD --".into()), Tone::Dim));
            theme::sep(ui);
            let (s, t) = if self.sim.error.is_some() {
                ("SIM error".to_string(), Tone::Err)
            } else if self.sim.running() && self.sim.pace {
                // 기기 속도 흉내: 최근 1초 어림으로 도는 fps
                let fps = self.sim.dev_stats().map_or(self.sim.fps as f32, |(a, _)| {
                    crate::devspeed::fps(a.total(), self.sim.fps)
                });
                let t = if fps < self.sim.fps as f32 - 0.5 { Tone::Warn } else { Tone::Ok };
                (format!("SIM {fps:.0} fps (device)"), t)
            } else if self.sim.running() {
                (format!("SIM {} fps", self.sim.fps), Tone::Ok)
            } else {
                ("SIM paused".to_string(), Tone::Warn)
            };
            ui.label(theme::text(ui, s, t));
            if let Some(n) = self.sim.net_status() {
                theme::sep(ui);
                ui.label(theme::text(ui, n, Tone::Ok));
            }
            theme::sep(ui);
            ui.label(theme::text(ui, format!("LUA {} KB", self.sim.vm().heap_used().div_ceil(1024)), Tone::Normal));
            theme::sep(ui);
            // MCP 서버는 Claude Code 가 따로 켜는 프로세스라 연결 여부는 모른다: 이 프로젝트에 설정이 있는지만
            if self.project.has_mcp_json() {
                theme::dot(ui, true, Tone::Ok);
                ui.label(theme::text(ui, "MCP .mcp.json", Tone::Ok))
                    .on_hover_text("이 폴더에서 Claude Code 를 켜면 MONO42 도구가 붙는다 (AI > MCP server settings)");
            } else {
                theme::dot(ui, false, Tone::Dim);
                ui.label(theme::text(ui, "MCP off", Tone::Dim));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(theme::text(ui, "F5 run  F8 pause  F10 step  ⌘S save  F6 push", Tone::Dim));
            });
        });
    }

    fn save_and_run(&mut self, ctx: &egui::Context) {
        if self.save_current() {
            self.sim.note(format!("저장: {}", self.open_file), false);
        }
        self.run(ctx);
    }

    fn left_panel(&mut self, ui: &mut egui::Ui) {
        theme::section(ui, "Project");
        // baram-can-studio 처럼: 구역 제목 글자 · 이름표 · 파일 아이콘이 모두 같은 세로줄 (TEXT_INSET) 에서 시작
        let panel_w = ui.available_width();
        let field_w = {
            let font = egui::TextStyle::Body.resolve(ui.style());
            let cw = ui.fonts_mut(|f| f.glyph_width(&font, 'M'));
            theme::TEXT_INSET + cw * 8.0 + 8.0
        };
        let value_w = (panel_w - field_w - ui.spacing().item_spacing.x).max(40.0);
        egui::Grid::new("project_info").num_columns(2).show(ui, |ui| {
            theme::field(ui, "name");
            ui.add(egui::Label::new(theme::text(ui, &self.project.cart.title, Tone::Head)).truncate());
            ui.end_row();
            if !self.project.cart.author.is_empty() {
                theme::field(ui, "author");
                ui.add(egui::Label::new(self.project.cart.author.as_str()).truncate())
                    .on_hover_text("Project > Game info… 에서 고친다");
                ui.end_row();
            }
            theme::field(ui, "builtin");
            ui.label(theme::text(ui, if self.project.cart.builtin { "yes — default firmware" } else { "no — download only" }, Tone::Dim))
                .on_hover_text("cart.json 의 builtin (Project > Game info… 에서 고친다)");
            ui.end_row();
            theme::field(ui, "folder");
            match &self.project.dir {
                // 한 줄로: 홈은 ~, 넘치면 앞 폴더를 …/ 로 접는다 (프로젝트 폴더 이름은 늘 보이게). 전체는 마우스를 올리면
                Some(d) => {
                    let line = short_path(ui, d, value_w);
                    ui.add(egui::Label::new(line).wrap_mode(egui::TextWrapMode::Extend)).on_hover_text(d.display().to_string());
                }
                None => {
                    ui.label(theme::text(ui, "in memory", Tone::Dim))
                        .on_hover_text("Example project — File > New project to save it in a folder");
                }
            }
            ui.end_row();
            if !self.project.cart.template.is_empty() {
                theme::field(ui, "template");
                ui.label(&self.project.cart.template);
                ui.end_row();
            }
        });
        ui.add_space(8.0);
        theme::section(ui, "Files");
        let mut pick = None;
        let files = self.project.list();
        ui.scope(|ui| {
            // 줄 간격 = 위 표의 줄 간격 (TreeRow 가 높이에 넣는다)
            ui.spacing_mut().item_spacing.y = 0.0;
            self.file_tree(ui, &files, "", 0, &mut pick);
        });
        if let Some(f) = pick {
            self.open_in_editor(&f);
        }
        ui.add_space(8.0);
        theme::section(ui, "Assets");
        theme::inset(ui, |ui| {
            ui.label(theme::text(ui, "sprites · tiles · portraits", Tone::Dim));
        });
        ui.add_space(8.0);
        theme::section(ui, "Check");
        theme::inset(ui, |ui| {
            ui.label(theme::text(ui, "Not checked", Tone::Dim));
        });
    }

    /// 프로젝트 파일을 폴더 구조로: 파일 먼저 (게임 파일이 위에 바로 보이게), 그다음 폴더 (처음엔 접힘, 지금 연 파일이 든 폴더만 펼침).
    fn file_tree(&self, ui: &mut egui::Ui, files: &[String], prefix: &str, depth: usize, pick: &mut Option<String>) {
        let mut dirs: std::collections::BTreeMap<&str, usize> = Default::default();
        let mut here = Vec::new();
        for f in files {
            let Some(rest) = f.strip_prefix(prefix) else { continue };
            match rest.split_once('/') {
                Some((d, _)) => *dirs.entry(d).or_default() += 1,
                None => here.push(f),
            }
        }
        for f in here {
            let cur = *f == self.open_file;
            let name = &f[prefix.len()..];
            let label = if cur && self.dirty() { format!("{name} *") } else { name.to_string() };
            let text = TEXT_EXT.iter().any(|e| f.ends_with(e));
            let tone = if text { Tone::Normal } else { Tone::Dim };
            let row = TreeRow { depth, folder: None, name: &label, count: None, tone, selected: cur };
            if row.show(ui, text).clicked() {
                *pick = Some(f.clone());
            }
        }
        for (d, n) in dirs {
            let path = format!("{prefix}{d}/");
            let id = ui.make_persistent_id(("tree", &path));
            let open = ui.data(|m| m.get_temp::<bool>(id)).unwrap_or_else(|| self.open_file.starts_with(&path));
            let row = TreeRow { depth, folder: Some(open), name: d, count: Some(n), tone: Tone::Head, selected: false };
            if row.show(ui, true).clicked() {
                ui.data_mut(|m| m.insert_temp(id, !open));
            }
            if open {
                self.file_tree(ui, files, &path, depth + 1, pick);
            }
        }
    }

    fn right_panel(&mut self, ui: &mut egui::Ui) {
        let mirrored = self.mirror_fb.is_some();
        let title = if mirrored { format!("Simulator — device {:.0} fps", self.mirror_fps) } else { "Simulator".into() };
        // 소리가 꺼져 있으면 제목 막대 오른쪽에 「SOUND OFF」 (누르면 켬 — Run ▸ Sound 와 같음)
        let badge = if self.audio.device.is_none() {
            Some(("NO AUDIO", Tone::Dim, "소리 장치를 찾지 못했다 — 맥의 출력 장치를 확인하고 Studio 를 다시 연다"))
        } else if !self.sound_on {
            Some(("SOUND OFF", Tone::Warn, "시뮬레이터 소리가 꺼져 있다 — 눌러 켠다 (Run ▸ Sound)"))
        } else {
            None
        };
        if theme::section_badge(ui, &title, badge) && self.audio.device.is_some() {
            self.sound_on = true;
        }
        ui.add_space(4.0);
        let img = match &self.mirror_fb {
            Some(fb) => self.mirror_image(fb),
            None => self.sim_image(),
        };
        match &mut self.sim_tex {
            Some(t) => t.set(img, TextureOptions::NEAREST),
            None => self.sim_tex = Some(ui.ctx().load_texture("sim", img, TextureOptions::NEAREST)),
        }
        if let Some(t) = self.sim_tex.as_ref().map(|t| t.id()) {
            // 정수 배율 (실제 픽셀 기준, 1비트 픽셀이 뭉개지지 않게). 본체를 두르면 1배도 안 들어갈 때만 화면만.
            let avail = self.right_w;
            let ppp = ui.ctx().pixels_per_point();
            // 실제 픽셀 배율. 1pt 보다 작게는 줄이지 않는다 (Retina 에서 1배 = 반 크기라 너무 작다).
            let fit = |w: f32| ((avail * ppp) / w).floor().min(3.0 * ppp.ceil());
            let frame = self.device_frame && fit(shell::BODY_W) >= ppp.ceil();
            // 진동: 본체를 프레임마다 조금씩 흔든다 (LCD 픽셀, 세기만큼)
            let vibe = if mirrored { 0 } else { self.sim.vm().vibe() };
            let shake = if vibe > 0 {
                let f = self.sim.vm().frames() as i32;
                let k = 0.5 + 1.5 * vibe as f32 / 255.0;
                egui::vec2(((f * 7) % 3 - 1) as f32, ((f * 5 + 1) % 3 - 1) as f32) * k
            } else {
                egui::Vec2::ZERO
            };
            let overlay = self.perf_overlay && !mirrored;
            ui.vertical_centered(|ui| {
                if frame {
                    let px = fit(shell::BODY_W).max(ppp.ceil()) / ppp;
                    let scr;
                    (self.mouse, self.touch, scr) = shell::show(ui, t, px, self.keys, shake);
                    if overlay {
                        crate::perf::overlay(ui, scr, &self.sim);
                    }
                } else {
                    self.mouse = Buttons::default();
                    let px = fit(rt::SCREEN_W as f32).max(ppp.ceil()) / ppp;
                    let size = egui::vec2(rt::SCREEN_W as f32, rt::SCREEN_H as f32) * px;
                    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::drag());
                    let r = egui::Rect::from_min_size(shell::snap(ui, r.min + shake * px), size);
                    let uv = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
                    ui.painter().image(t, r, uv, Color32::WHITE);
                    self.touch = shell::touch_at(ui, &resp, r, px);
                    shell::touch_cursor(ui, &resp, r);
                    if overlay {
                        crate::perf::overlay(ui, r, &self.sim);
                    }
                }
            });
        }
        if let Some(e) = self.sim.error.clone() {
            // 첫 줄만 (전체는 콘솔에). 누르면 그 줄로
            ui.add_space(4.0);
            let go = theme::inset(ui, |ui| Self::log_line(ui, e.lines().next().unwrap_or_default(), Tone::Err));
            if let Some((f, n)) = go {
                self.goto_source(ui.ctx(), &f, n);
            }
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
            theme::field(ui, "touch");
            ui.label(match self.touch {
                Some((x, y)) => theme::text(ui, format!("{x}, {y}"), Tone::Info),
                None => theme::text(ui, "--", Tone::Dim),
            });
            ui.end_row();
            // 이름 칸과 값 칸을 같은 높이 (패드 높이) 로 잡고 그 안에서 세로 가운데 — ui.horizontal 은 첫 높이가
            // 한 줄이라 그보다 큰 패드가 아래로 밀려 이름과 어긋났다
            let h = 2.0 * ui.spacing().interact_size.y; // tilt_pad 크기
            theme::field_h(ui, "tilt", h);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    tilt_pad(ui, &mut self.tilt);
                    let (x, y) = self.tilt;
                    let t = if x == 0.0 && y == 0.0 { Tone::Dim } else { Tone::Info };
                    ui.label(theme::text(ui, format!("x {x:+.2}\ny {y:+.2}"), t));
                },
            );
            ui.end_row();
            theme::field(ui, "clock");
            self.clock_row(ui);
            ui.end_row();
            theme::field(ui, "vibrate");
            let v = self.sim.vm().vibe();
            ui.label(if v > 0 {
                theme::text(ui, format!("on  {:.0}%", v as f32 * 100.0 / 255.0), Tone::Warn)
            } else {
                theme::text(ui, "--", Tone::Dim)
            });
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
            theme::field(ui, "gamepad");
            let pads = self.pads.names();
            ui.label(if pads.is_empty() {
                theme::text(ui, "--", Tone::Dim)
            } else {
                theme::text(ui, pads.join(", "), Tone::Info)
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
            // 기기 프레임 시간 어림 (devspeed): 최근 1초 평균 = Lua + 그리기, 가장 긴 프레임 → fps
            theme::field(ui, "device");
            let budget = 1000.0 / self.sim.fps.max(1) as f32;
            match self.sim.dev_stats() {
                Some((avg, max)) => {
                    let tone = if avg.total() > budget { Tone::Warn } else { Tone::Normal };
                    ui.label(theme::text(
                        ui,
                        format!("{:>5.1} ms  (lua {:.1} · draw {:.1})", avg.total(), avg.lua, avg.draw),
                        tone,
                    ))
                    .on_hover_text(format!(
                        "기기 시간 어림, 가정 {} — {}. Run > Device speed 로 이 시간대로 돌린다",
                        self.sim.profile.name, self.sim.profile.hint
                    ));
                    ui.end_row();
                    theme::field(ui, "dev max");
                    let tone = if max > budget { Tone::Warn } else { Tone::Normal };
                    ui.label(theme::text(
                        ui,
                        format!("{:>5.1} ms  {:>4.1} fps", max, crate::devspeed::fps(max, self.sim.fps)),
                        tone,
                    ));
                }
                None => {
                    ui.label("--");
                }
            }
            ui.end_row();
            // 기기 실측 (연결 · 기기에서 게임이 돌 때): 어림 (DEVICE · DEV MAX) 바로 아래에 견줘 보게
            let (real, sram_cap) = {
                let s = self.conn.lock();
                let on = s.status() == crate::conn::Status::Connected;
                (
                    s.dev_stat.clone().filter(|d| on && d.stat.state != 0 && d.at.elapsed().as_secs_f32() < 3.0),
                    s.info.as_ref().map_or(0, |i| i.lua_sram_kb),
                )
            };
            if let Some(d) = real {
                let g = &d.stat;
                let state = match g.state {
                    2 => "  paused",
                    3 => "  error",
                    _ => "",
                };
                let other = if g.id != self.project.cart.id { format!("  · {}", g.id) } else { String::new() };
                let tip = format!(
                    "기기에서 잰 값 (STAT, 0.5 초마다) — {}\n\
                     최근: 평균 {:.1} ms · {:.1} fps\n\
                     시작부터: 평균 {:.1} ms · {:.1} fps · {} 프레임 · {:.0} s\n\
                     가장 긴 프레임 {:.1} ms · 40 ms 넘은 프레임 {}\n\
                     Lua 힙 {} KB — 풀에서 SRAM {} KB 씀 (블록 머리 포함, 한도 {} KB), SRAM 이 모자라 PSRAM 으로 넘친 것 {} KB · 소리 모자람 {} · 로그 버림 {}",
                    g.id,
                    d.recent_ms,
                    d.recent_fps,
                    g.avg_us as f32 / 1000.0,
                    g.fps_x10 as f32 / 10.0,
                    g.frames,
                    g.run_ms as f32 / 1000.0,
                    g.max_us as f32 / 1000.0,
                    g.late,
                    g.heap_kb,
                    g.sram_kb,
                    sram_cap,
                    g.psram_kb,
                    g.snd_under,
                    g.log_drop
                );
                theme::field(ui, "dev real");
                let tone = if d.recent_ms > budget { Tone::Warn } else { Tone::Ok };
                ui.label(theme::text(ui, format!("{:>5.1} ms  {:>4.1} fps{state}{other}", d.recent_ms, d.recent_fps), tone)).on_hover_text(&tip);
                ui.end_row();
                theme::field(ui, "real max");
                let max = g.max_us as f32 / 1000.0;
                let tone = if max > budget { Tone::Warn } else { Tone::Ok };
                ui.label(theme::text(ui, format!("{:>5.1} ms  late {}", max, g.late), tone)).on_hover_text(&tip);
                ui.end_row();
                theme::field(ui, "dev heap");
                // SRAM 쓴 양 / 한도 (DEV_INFO lua_sram_kb), PSRAM 으로 넘치면 노랑 (느린 메모리)
                let tone = if g.psram_kb > 0 { Tone::Warn } else { Tone::Ok };
                ui.label(theme::text(ui, format!("{:>5} KB  (sram {} / {} · psram {})", g.heap_kb, g.sram_kb, sram_cap, g.psram_kb), tone)).on_hover_text(&tip);
                ui.end_row();
            }
            theme::field(ui, "save");
            // 게임 저장 파일 크기 / 한도 (runtime M42_SAVE_MAX)
            ui.label(match self.save_bytes {
                Some(b) => format!("{:>5.1} / 16 KB  {}", b as f32 / 1024.0, rt::SAVE_FILE),
                None => "--".to_string(),
            });
            ui.end_row();
        });
    }

    /// STATS 의 CLOCK: 시뮬레이터 시각 (date()) 보기 · 바꾸기. 값을 누르면 글로 고치고, 단추로 ±1분 · ±1시간 · 지금.
    fn clock_row(&mut self, ui: &mut egui::Ui) {
        let now = pc_clock() + self.clock_off;
        ui.vertical(|ui| {
            ui.add_space(6.0); // 위 줄 (TILT 패드) 과 붙지 않게
            if let Some(buf) = &mut self.clock_edit {
                let r = ui.add(
                    egui::TextEdit::singleline(buf)
                        .desired_width(170.0)
                        .font(egui::TextStyle::Monospace)
                        .hint_text("2026-12-07 06:59:50"),
                );
                if !r.has_focus() && !r.lost_focus() {
                    r.request_focus();
                }
                if r.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        match parse_clock(buf.trim(), now) {
                            Some(t) => self.clock_off = t - pc_clock(),
                            None => self.sim.note(format!("CLOCK: '{}' 를 못 읽었다 (예: 2026-12-07 06:59:50 · 06:59)", buf.trim()), true),
                        }
                    }
                    self.clock_edit = None;
                }
            } else {
                let tone = if self.clock_off == 0 { Tone::Normal } else { Tone::Warn };
                let r = ui
                    .add(egui::Label::new(theme::text(ui, clock_text(now), tone)).sense(egui::Sense::click()))
                    .on_hover_text("date() 가 보는 시각. 눌러서 바꾸기 (2026-12-07 06:59:50 · 06:59:50 · 06:59), Enter 로 정함 · Esc 그만");
                if r.clicked() {
                    self.clock_edit = Some(clock_text(now)[..19].to_string());
                }
            }
            ui.horizontal(|ui| {
                for (label, d) in [("-1h", -3600), ("-1m", -60), ("+1m", 60), ("+1h", 3600)] {
                    if ui.small_button(label).clicked() {
                        self.clock_off += d;
                    }
                }
                let off = self.clock_off != 0;
                if ui.add_enabled(off, egui::Button::new("now").small()).on_hover_text("PC 시각으로 되돌리기").clicked() {
                    self.clock_off = 0;
                }
            });
            ui.add_space(4.0);
        });
    }

    fn center(&mut self, ui: &mut egui::Ui) {
        if self.show_console {
            // 탭마다 높이를 따로 기억한다 (터미널은 크게)
            if self.term_right {
                self.bottom_term = false;
            }
            let (id, h) = if self.bottom_dev {
                ("bottom_dev", 300.0)
            } else if self.bottom_term {
                ("bottom_term", 380.0)
            } else {
                ("console", 160.0)
            };
            egui::Panel::bottom(id).resizable(true).default_size(h).frame(theme::panel_frame(ui)).show(ui, |ui| {
                self.bottom_tabs(ui);
                ui.add_space(2.0);
                if self.bottom_dev {
                    self.dev_cli_body(ui);
                } else if self.bottom_term {
                    self.term_body(ui);
                } else {
                    let mut go = None;
                    egui::ScrollArea::both().stick_to_bottom(true).auto_shrink([false, false]).show(ui, |ui| {
                        theme::inset(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            for l in &self.sim.log {
                                let t = if l.err { Tone::Err } else { Tone::Normal };
                                // 스택 추적은 줄마다 따로 (줄마다 다른 위치로 간다)
                                for line in l.text.lines() {
                                    if let Some(loc) = Self::log_line(ui, line, t) {
                                        go = Some(loc);
                                    }
                                }
                            }
                        });
                    });
                    if let Some((f, n)) = go {
                        self.goto_source(ui.ctx(), &f, n);
                    }
                }
            });
        }
        let title = if self.dirty() {
            format!("Editor — {}  * (⌘S save · F5 run)", self.open_file)
        } else {
            format!("Editor — {}", self.open_file)
        };
        theme::section(ui, &title);
        let hits = self.find_bar(ui);
        let mut reveal = self.find.as_mut().is_some_and(|f| std::mem::take(&mut f.reveal));
        // .lua 는 문법 색 (highlight.rs), 그 밖의 파일(md · json)은 그대로
        let lua = self.open_file.ends_with(".lua");
        let colors = crate::highlight::Colors::new(self.palette.dark, self.palette.fg);
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let font = egui::TextStyle::Monospace.resolve(ui.style());
            let job = if lua {
                crate::highlight::lua_job(buf.as_str(), font, &colors, wrap_width)
            } else {
                let mut j = egui::text::LayoutJob::simple(buf.as_str().to_owned(), font, colors.normal, wrap_width);
                j.wrap.max_width = wrap_width;
                j
            };
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let palette = self.palette;
        // 지금 오류가 이 파일의 줄이면 표시 (0부터)
        let err_line = self
            .sim
            .error
            .as_deref()
            .and_then(crate::highlight::lua_location)
            .filter(|(f, _)| *f == self.open_file)
            .map(|(_, n)| n - 1);
        let mut goto = self.goto_line.take();
        egui::ScrollArea::both().show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // 줄 번호 칸: 자리수에 맞춘 폭을 먼저 비워 두고, 편집기를 그린 뒤 그 줄 위치에 번호를 쓴다
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                let lines = self.editor.split('\n').count();
                let digits = lines.to_string().len().max(2) as f32;
                let cw = ui.ctx().fonts_mut(|f| f.glyph_width(&font, '0'));
                let gw = (digits * cw + 14.0).round();
                let x0 = ui.cursor().min.x;
                ui.add_space(gw);
                let out = egui::TextEdit::multiline(&mut self.editor)
                    .id(editor_id())
                    .code_editor()
                    .desired_width(f32::INFINITY)
                    .desired_rows(30)
                    .layouter(&mut layouter)
                    .show(ui);
                let edit = out.response.rect;
                let gutter = egui::Rect::from_min_max(egui::pos2(x0, edit.top()), egui::pos2(x0 + gw, edit.bottom()));
                // 커서가 있는 줄 (편집기에 초점이 있을 때만 밝게)
                let cur_line = out
                    .cursor_range
                    .filter(|_| out.response.has_focus())
                    .map(|r| self.editor.chars().take(r.primary.index.into()).filter(|&c| c == '\n').count());
                let p = ui.painter();
                p.rect_filled(gutter, 0.0, palette.panel_bg);
                let clip = ui.clip_rect();
                // 찾은 곳: 글자 위에 옅게, 지금 것은 진하게 + 테두리 (글자 위치는 galley 에서)
                if let Some((hits, cur)) = &hits {
                    let gp = out.galley_pos.to_vec2();
                    let at = |c: usize| out.galley.pos_from_cursor(egui::text::CCursor::new(c)).translate(gp);
                    for (k, r) in hits.iter().enumerate() {
                        let a = at(r.start);
                        let now = *cur == Some(k);
                        if !now && (a.bottom() < clip.top() || a.top() > clip.bottom()) {
                            continue;
                        }
                        let b = at(r.end);
                        // 자동 줄넘김으로 두 줄에 걸치면 앞 줄 끝까지 · 뒷줄 처음부터
                        let rects = if (a.top() - b.top()).abs() < 1.0 {
                            vec![egui::Rect::from_min_max(a.left_top(), egui::pos2(b.left(), a.bottom()))]
                        } else {
                            vec![
                                egui::Rect::from_min_max(a.left_top(), egui::pos2(edit.right(), a.bottom())),
                                egui::Rect::from_min_max(egui::pos2(out.galley_pos.x, b.top()), b.left_bottom()),
                            ]
                        };
                        for rc in rects {
                            if now {
                                p.rect_filled(rc, 2.0, palette.warn.gamma_multiply(0.45));
                                p.rect_stroke(rc, 2.0, egui::Stroke::new(1.0, palette.warn), egui::StrokeKind::Outside);
                                if std::mem::take(&mut reveal) {
                                    ui.scroll_to_rect(rc.expand(8.0), Some(egui::Align::Center));
                                }
                            } else {
                                p.rect_filled(rc, 2.0, palette.warn.gamma_multiply(0.2));
                            }
                        }
                    }
                }
                let mut line = 0;
                let mut start = true;
                for row in &out.galley.rows {
                    if start {
                        let y = out.galley_pos.y + row.pos.y;
                        let band = egui::Rect::from_min_max(
                            egui::pos2(gutter.left(), y),
                            egui::pos2(edit.right(), y + row.rect().height()),
                        );
                        if goto == Some(line) {
                            ui.scroll_to_rect(band, Some(egui::Align::Center));
                            goto = None;
                        }
                        if y + row.rect().height() >= clip.top() && y <= clip.bottom() {
                            let is_err = err_line == Some(line);
                            if is_err {
                                // 글자 위에 옅은 빨강 (편집기 바탕이 나중에 그려져서 밑에 깔 수 없다)
                                p.rect_filled(band, 0.0, palette.error.gamma_multiply(0.18));
                            }
                            let col = if is_err {
                                palette.error
                            } else if cur_line == Some(line) {
                                palette.fg
                            } else {
                                palette.dim
                            };
                            p.text(
                                egui::pos2(gutter.right() - 8.0, y),
                                egui::Align2::RIGHT_TOP,
                                (line + 1).to_string(),
                                font.clone(),
                                col,
                            );
                        }
                        line += 1;
                    }
                    // 줄바꿈으로 끝난 줄 다음이 새 줄 (자동 줄넘김으로 이어진 줄에는 번호 없음)
                    start = row.ends_with_newline;
                }
            });
        });
    }
}

/// 구역 제목 막대(`theme::section`) 안에 작은 단추 · 글자를 얹는다. 막대 높이에 맞게 단추 여백을 줄인다.
fn in_bar(ui: &mut egui::Ui, bar: egui::Rect, layout: egui::Layout, add: impl FnOnce(&mut egui::Ui)) {
    // 왼쪽은 제목 글자 자리를 비운다 (탭이면 표시 막대 바로 옆부터)
    let inner = egui::Rect::from_min_max(bar.min + egui::vec2(theme::TEXT_INSET, 1.0), bar.max - egui::vec2(3.0, 1.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(layout), |ui| {
        ui.spacing_mut().button_padding = egui::vec2(6.0, 0.0);
        ui.spacing_mut().interact_size.y = inner.height();
        ui.spacing_mut().item_spacing.x = 6.0;
        add(ui);
    });
}

fn term_id() -> egui::Id {
    egui::Id::unique("studio_terminal")
}

fn dev_cli_id() -> egui::Id {
    egui::Id::unique("studio_device_cli")
}

fn editor_id() -> egui::Id {
    egui::Id::unique("editor")
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if let Some(s) = &mut self.shot {
            s.inject(raw);
        }
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(KEY_THEME, self.palette.name.to_string());
        storage.set_string(KEY_FONT, self.font_px.to_string());
        storage.set_string(KEY_RLCD, if self.rlcd_view { "1" } else { "0" }.to_string());
        storage.set_string(KEY_FRAME, if self.device_frame { "1" } else { "0" }.to_string());
        // MONO42_FW_BIN 등으로 채운 시험용 경로는 남기지 않는다
        if !["MONO42_FW_BIN", "MONO42_ASSET_BIN", "MONO42_RF_BIN", "MONO42_UPDATE_SRC"].iter().any(|k| std::env::var_os(k).is_some()) {
            storage.set_string(KEY_FW_BIN, self.fw_bin.clone());
            storage.set_string(KEY_ASSET_BIN, self.asset_bin.clone());
            storage.set_string(KEY_RF_BIN, self.rf_bin.clone());
            storage.set_string(KEY_UPDATE_SRC, if self.update_github { "github" } else { "files" }.into());
            storage.set_string(KEY_ASSET_FILE, if self.asset_file { "1" } else { "0" }.into());
        }
        storage.set_string(KEY_DEVICE_CONNECT, if self.connect_pref { "1" } else { "0" }.into());
        if std::env::var("MONO42_TARGET").is_err() {
            storage.set_string(KEY_DEVICE_TARGET, self.device_target.label().into());
        }
        storage.set_string(KEY_SOUND, if self.sound_on { "1" } else { "0" }.to_string());
        // MONO42_PROJECT 로 연 시험용 프로젝트는 "지난 프로젝트" 로 남기지 않는다
        if std::env::var_os("MONO42_PROJECT").is_none() {
            let dir = self.project.dir.as_ref().map(|d| d.display().to_string()).unwrap_or_default();
            storage.set_string(KEY_PROJECT, dir);
        }
        storage.set_string(KEY_ROOT, self.projects_root.display().to_string());
        storage.set_string(KEY_TERM, self.term_app.clone());
        storage.set_string(KEY_GAMEPAD, self.pads.to_json());
        storage.set_string(KEY_OVERLAY, if self.perf_overlay { "1" } else { "0" }.to_string());
        storage.set_string(KEY_DEV_PACE, if self.sim.pace { "1" } else { "0" }.to_string());
        storage.set_string(KEY_DEV_PROFILE, self.sim.profile.name.to_string());
        if std::env::var_os("MONO42_TERM_POS").is_none() {
            storage.set_string(KEY_TERM_POS, if self.term_right { "right" } else { "bottom" }.to_string());
        }
    }

    fn on_exit(&mut self) {
        self.sim.net_leave();
        self.save_current();
        let pending = self.sim.flush_save();
        self.write_save(pending);
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(s) = &mut self.shot {
            s.tick(ctx);
        }
        let (f5, f8, f10) =
            ctx.input(|i| (i.key_pressed(egui::Key::F5), i.key_pressed(egui::Key::F8), i.key_pressed(egui::Key::F10)));
        let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
        self.find_keys(ctx);
        if save {
            self.save_and_run(ctx);
        } else if f5 {
            self.run(ctx);
        }
        self.poll_watch(ctx);
        self.poll_link(ctx);
        if f8 {
            self.sim.paused = !self.sim.paused;
        }
        self.keys = shell::keyboard(ctx) | self.pads.poll() | self.shot.as_ref().map_or(Buttons::default(), |s| s.hold);
        // 컨트롤러 모드: 기기 버튼 (KEY 비트 = btn 순서) · 터치 · 기울기 (mg → g, STATS 의 TILT 패드도 따라감)
        let mut touch = self.touch;
        if let Some(i) = self.dev_input {
            self.keys = self.keys | Buttons(i.buttons);
            if i.touching() {
                touch = Some((i.touch.0 as i32, i.touch.1 as i32));
            }
            if i.tilt_ok() {
                self.tilt = (i.tilt.0 as f32 / 1000.0, i.tilt.1 as f32 / 1000.0);
            }
        }
        self.sim.set_touch(touch);
        self.sim.set_tilt(self.tilt.0, self.tilt.1);
        if f10 {
            self.sim.paused = true;
            self.sim.frame(self.keys | self.mouse);
        }
        self.sim.set_clock(pc_clock() + self.clock_off); // date() = PC 의 현지 시각 (+ STATS 에서 바꾼 만큼)
        self.sim.tick(self.keys | self.mouse, std::time::Instant::now());
        self.poll_net(ctx);
        let sound = self.sim.take_audio(usize::MAX);
        if self.sound_on && self.sim.running() {
            self.audio.push(&sound);
        } else {
            self.audio.clear();
        }
        let saved = self.sim.take_save();
        self.write_save(saved);
        if self.sim.running() {
            ctx.request_repaint_after(self.sim.net_repaint());
        } else if self.project.dir.is_some() {
            // 멈춰 있어도 파일 감시는 돈다
            ctx.request_repaint_after(WATCH_EVERY);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let frame = theme::panel_frame(ui);
        let bar = theme::bar_frame(ui);
        let central = theme::central_frame(ui);
        egui::Panel::top("menu").frame(bar).show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("devbar").frame(bar).show(ui, |ui| self.device_bar(ui));
        egui::Panel::bottom("status").frame(bar).show(ui, |ui| self.status_bar(ui));
        if self.show_left {
            egui::Panel::left("left")
                .resizable(true)
                .default_size(220.0)
                .frame(frame)
                .show(ui, |ui| {
                    // 파일이 많으면 (음성 · 그림 폴더) 패널 높이를 넘는다
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.left_panel(ui));
                });
        }
        // 오른쪽 끝 터미널: 시뮬레이터 패널보다 먼저 넣어 창 가장 오른쪽에 (VS Code 의 Claude Code 자리)
        if self.term_right && self.show_term_right {
            egui::Panel::right("term_right")
                .resizable(true)
                .default_size(560.0)
                .min_size(320.0)
                .frame(frame)
                .show(ui, |ui| self.term_right_panel(ui));
        }
        if self.show_right {
            // 최소 폭: LCD 픽셀 하나가 1pt 이상 (Retina 에서 실제 2배) 으로 들어가게. 패널 안쪽 여백 30 + 스크롤바 몫
            // (시뮬레이터 폭은 막대 몫을 늘 빼고 잰다 — right_w)
            let bar = ui.spacing().scroll.allocated_width().max(ui.spacing().scroll.bar_width);
            let min_w = if self.device_frame { shell::BODY_W } else { rt::SCREEN_W as f32 } + 30.0 + bar;
            egui::Panel::right("right")
                .resizable(true)
                .default_size(min_w)
                .min_size(min_w)
                .frame(frame)
                .show(ui, |ui| {
                    // 시뮬레이터를 크게 하면 STATS 가 패널 아래로 넘친다. 시뮬레이터 폭은 스크롤 막대가 있든 없든
                    // 같게 (막대 몫을 늘 뺀다) — 아니면 막대 때문에 배율 · 본체 여부가 프레임마다 바뀐다
                    let bar = ui.spacing().scroll.allocated_width().max(ui.spacing().scroll.bar_width);
                    self.right_w = (ui.available_width() - bar).max(1.0);
                    egui::ScrollArea::vertical().id_salt("right").auto_shrink([false, false]).show(ui, |ui| self.right_panel(ui));
                });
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
        self.mcp_dialog_ui(&ctx);
        self.ask_dialog_ui(&ctx);
        self.new_dialog_ui(&ctx);
        self.template_dialog_ui(&ctx);
        self.info_dialog_ui(&ctx);
        if let Some(d) = &mut self.update_dlg {
            let open = d.ui(&ctx);
            self.fw_bin = d.fw.path.clone();
            self.asset_bin = d.asset.path.clone();
            self.rf_bin = d.module.path.clone();
            self.update_github = d.github;
            self.asset_file = d.asset_file;
            if !open {
                self.update_dlg = None;
            }
        }
        if self.setup_dlg.as_mut().is_some_and(|d| !d.ui(&ctx)) {
            self.setup_dlg = None;
        }
        if std::env::var_os("MONO42_DIALOG").is_none() {
            self.connect_pref = self.conn.enabled();
        }
        // 업데이트 창이 열려 있는 동안 기기 연결은 포트를 놓는다 (같은 CDC 1)
        let pause = self.update_dlg.is_some() || self.setup_dlg.is_some();
        if pause != self.conn_paused {
            self.conn_paused = pause;
            self.conn.pause(pause);
        }
        if let Some(d) = &mut self.games_dlg {
            if !d.ui(&ctx, &mut self.conn, &self.project) {
                self.games_dlg = None;
            }
        }
        if let Some(d) = &mut self.devinfo_dlg {
            if !d.ui(&ctx, &mut self.conn) {
                self.devinfo_dlg = None;
            }
        }
        self.push_window(&ctx);
        // 기기 게임의 로그 · 오류는 CONSOLE 로, 받은 화면은 PNG 파일로
        let (glog, shot) = {
            let mut s = self.conn.lock();
            (std::mem::take(&mut s.game_log), s.shot.take())
        };
        for (line, err) in glog {
            let line = if line.starts_with("[device]") { line } else { format!("[device] {line}") };
            self.sim.note(line, err);
        }
        if let Some(fb) = shot {
            self.save_device_shot(&fb);
        }
        // 원격 터치 · 기울기: 넣을 값만 적어 두면 연결 스레드가 바뀐 것만 보낸다
        {
            let touch = if self.remote_touch { self.touch.map(|(x, y)| (x as i16, y as i16)) } else { None };
            let tilt = self.remote_tilt.then(|| {
                let (x, y) = self.tilt;
                let z = (1.0 - x * x - y * y).max(0.0).sqrt();
                ((x * 1000.0) as i16, (y * 1000.0) as i16, (z * 1000.0) as i16)
            });
            let mut s = self.conn.lock();
            s.remote_touch = touch;
            s.remote_tilt = tilt;
            // 컨트롤러 모드: 원하는 것을 적고 받은 입력을 가져온다 (연결 · 지원일 때만)
            let ctrl = self.controller && s.status() == crate::conn::Status::Connected && s.info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_INPUT));
            s.controller = ctrl;
            self.dev_input = if ctrl { s.input } else { None };
            // 미러: 새 화면이 오면 가져온다
            let mir = self.mirror && s.status() == crate::conn::Status::Connected && s.info.as_ref().is_some_and(|i| i.has(mono42_proto::DEV_FLAG_MIRROR));
            s.mirror = mir;
            if !mir || s.mirror_fb.is_none() {
                self.mirror_fb = None;
            } else if s.mirror_seq != self.mirror_seq {
                self.mirror_seq = s.mirror_seq;
                self.mirror_fb = s.mirror_fb.clone();
            }
            self.mirror_fps = s.mirror_fps;
        }
        // 캡처 · 시험용: MONO42_DEVICE_DO=run|push|shot — 연결되면 한 번 (목록을 받은 뒤)
        if !self.device_do_done && !(self.controller && self.dev_input.is_none()) && self.conn.connected() && self.conn.lock().job.is_none() && !self.conn.lock().games.is_empty() {
            self.device_do_done = true;
            match std::env::var("MONO42_DEVICE_DO").as_deref() {
                Ok("run") => self.device_push(true),
                Ok("push") => self.device_push(false),
                Ok("stop") => self.conn.job("stop", Box::new(|l, _| crate::devfiles::stop(l).map(|_| crate::conn::JobOut { msg: "멈춤".into(), ..Default::default() }))),
                Ok("shot") => self.conn.job(
                    "shot",
                    Box::new(|l, _| Ok(crate::conn::JobOut { msg: "화면 받음".into(), shot: Some(crate::devfiles::shot(l)?), ..Default::default() })),
                ),
                _ => {}
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F6)) && self.conn.connected() && self.conn.lock().job.is_none() {
            self.device_push(false);
        }
        self.pads.window_ui(&ctx);
    }
}

/// 보내는 중 (진행 창).
struct PushView {
    started: std::time::Instant,
    target: crate::devfiles::Target,
    id: String,
    run: bool,
    /// 내장 판 실행만 (보내지 않음)
    builtin: bool,
    /// 플래시 · RAM 확정 (cart.json PUT_END) 을 시작한 때
    commit_at: Option<std::time::Instant>,
}

fn scratch() -> Project {
    let t = project::builtin_templates().into_iter().find(|t| t.info.name == "collect").expect("collect template");
    Project::scratch(&t)
}

/// 새 프로젝트 기본 위치: ~/Documents/MONO42 (없으면 홈).
fn default_root() -> PathBuf {
    std::env::home_dir().map(|h| h.join("Documents").join("MONO42")).unwrap_or_else(|| PathBuf::from("."))
}

/// PROJECT 파일 나무의 한 줄: 모든 줄이 같은 높이 · 같은 들여쓰기 칸. 폴더 = 펼침 삼각형 · 폴더 그림 · 밝은 이름 · 오른쪽 파일 수,
/// 파일 = 문서 그림 · 이름 (편집기로 못 여는 것은 흐리게). 고른 줄은 패널 폭 전체를 칠한다.
struct TreeRow<'a> {
    depth: usize,
    folder: Option<bool>,
    name: &'a str,
    count: Option<usize>,
    tone: Tone,
    selected: bool,
}

impl TreeRow<'_> {
    fn show(&self, ui: &mut egui::Ui, clickable: bool) -> egui::Response {
        use egui::{pos2, vec2, Shape, Stroke};
        let p = theme::pal(ui);
        // 표 (theme::field) 한 줄과 같은 높이: 위젯 높이 + 기본 줄 간격
        let h = ui.spacing().interact_size.y + ui.style().spacing.item_spacing.y.max(4.0);
        let sense = if clickable { egui::Sense::click() } else { egui::Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), sense);
        let painter = ui.painter();
        if self.selected {
            painter.rect_filled(rect, 0.0, p.sel_bg);
        } else if clickable && resp.hovered() {
            painter.rect_filled(rect, 0.0, p.hover_bg);
        }
        let dim = theme::tone(ui, Tone::Dim);
        let cy = rect.center().y;
        // VS Code 탐색기처럼: 가는 꺾쇠 · 들여쓰기 안내선 · 종류별 색 그림.
        // 그림은 TEXT_INSET 에서 시작 (구역 제목 글자 · 이름표와 같은 줄), 꺾쇠는 그 왼쪽 여백에
        let base = rect.left() + theme::TEXT_INSET;
        let ix = base + self.depth as f32 * 16.0;
        for d in 0..self.depth {
            let x = (base + d as f32 * 16.0 + 7.0).round() + 0.5;
            painter.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0, p.border));
        }
        if let Some(open) = self.folder {
            let c = pos2(ix - 5.0, cy);
            let pts = if open {
                vec![c + vec2(-3.0, -1.5), c + vec2(0.0, 1.5), c + vec2(3.0, -1.5)]
            } else {
                vec![c + vec2(-1.5, -3.0), c + vec2(1.5, 0.0), c + vec2(-1.5, 3.0)]
            };
            painter.add(Shape::line(pts, Stroke::new(1.5, dim)));
        }
        if self.folder.is_some() {
            // 폴더 = 꼭지 달린 상자 (펼치면 앞판이 열린 모양)
            let col = if self.selected { p.sel_fg } else { p.warn };
            let tab = egui::Rect::from_min_max(pos2(ix, cy - 6.0), pos2(ix + 6.0, cy - 3.0));
            painter.rect_filled(tab, 1.0, col);
            if self.folder == Some(true) {
                painter.rect_filled(egui::Rect::from_min_max(pos2(ix, cy - 4.0), pos2(ix + 14.0, cy + 6.0)), 1.5, col.gamma_multiply(0.55));
                let front = vec![pos2(ix + 2.0, cy - 1.0), pos2(ix + 15.0, cy - 1.0), pos2(ix + 13.0, cy + 6.0), pos2(ix, cy + 6.0)];
                painter.add(Shape::convex_polygon(front, col, Stroke::NONE));
            } else {
                painter.rect_filled(egui::Rect::from_min_max(pos2(ix, cy - 4.0), pos2(ix + 14.0, cy + 6.0)), 1.5, col);
            }
        } else {
            // 파일 = 귀 접힌 종이, 종류마다 색과 속 무늬 (글 = 두 줄, 소리 = 물결, 저장 = 칸)
            let name = self.name.trim_end_matches(" *");
            let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
            let (col, mark) = match ext {
                "lua" => (theme::series(ui, 1), 1),
                "json" => (theme::series(ui, 2), 1),
                "md" | "txt" => (theme::series(ui, 6), 1),
                "wav" | "mid" => (theme::series(ui, 3), 2),
                "m42" => (dim, 3),
                _ => (dim, 0),
            };
            let col = if self.selected { p.sel_fg } else { col };
            let (l, t, r, b) = (ix + 1.0, cy - 7.0, ix + 12.0, cy + 7.0);
            let st = Stroke::new(1.0, col);
            painter.add(Shape::line(
                vec![pos2(l, t), pos2(r - 4.0, t), pos2(r, t + 4.0), pos2(r, b), pos2(l, b), pos2(l, t)],
                st,
            ));
            painter.add(Shape::line(vec![pos2(r - 4.0, t), pos2(r - 4.0, t + 4.0), pos2(r, t + 4.0)], st));
            match mark {
                1 => {
                    for y in [cy + 0.5, cy + 3.5] {
                        painter.line_segment([pos2(l + 2.5, y), pos2(r - 2.5, y)], st);
                    }
                }
                2 => {
                    let w: Vec<_> = (0..5).map(|i| pos2(l + 2.0 + i as f32 * 1.75, cy + 2.0 + if i % 2 == 0 { 2.0 } else { -2.0 })).collect();
                    painter.add(Shape::line(w, st));
                }
                3 => {
                    painter.rect_filled(egui::Rect::from_min_max(pos2(l + 3.0, cy), pos2(r - 3.0, cy + 4.0)), 0.0, col);
                }
                _ => {}
            }
        }
        let font = egui::TextStyle::Body.resolve(ui.style());
        let col = if self.selected { p.sel_fg } else { theme::tone(ui, self.tone) };
        let g = painter.layout_no_wrap(self.name.to_string(), font.clone(), col);
        painter.galley(pos2(ix + 20.0, cy - g.size().y / 2.0), g, col);
        if let Some(n) = self.count {
            let g = painter.layout_no_wrap(n.to_string(), font, dim);
            painter.galley(pos2(rect.right() - 8.0 - g.size().x, cy - g.size().y / 2.0), g, dim);
        }
        if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
    }
}

/// 폴더 경로를 폭 `width` 안 한 줄로: 홈 폴더는 `~`, 그래도 넘치면 앞쪽 폴더부터 `…/` 로 접는다.
fn short_path(ui: &egui::Ui, dir: &std::path::Path, width: f32) -> String {
    let home = std::env::home_dir();
    let rel = home.as_deref().and_then(|h| dir.strip_prefix(h).ok());
    let full = match rel {
        Some(r) if r.as_os_str().is_empty() => "~".to_string(),
        Some(r) => format!("~/{}", r.display()),
        None => dir.display().to_string(),
    };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let fits = |s: &str| ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE).size().x) <= width;
    if fits(&full) {
        return full;
    }
    let parts: Vec<&str> = full.split('/').filter(|p| !p.is_empty()).collect();
    for skip in 1..parts.len() {
        let s = format!("…/{}", parts[skip..].join("/"));
        if fits(&s) {
            return s;
        }
    }
    format!("…/{}", parts.last().copied().unwrap_or_default())
}

/// PC 의 현지 시각 (1970-01-01 00:00 부터 초, 시간대를 더한 값) — 런타임 m42_clock_set 에 넣는 꼴.
fn pc_clock() -> i64 {
    chrono::Local::now().naive_local().and_utc().timestamp()
}

/// `2026-12-07 06:59:50 Mon` (현지 시각 초 → 글).
fn clock_text(sec: i64) -> String {
    chrono::DateTime::from_timestamp(sec, 0).map_or("--".into(), |t| t.format("%Y-%m-%d %H:%M:%S %a").to_string())
}

/// CLOCK 에 친 글 → 현지 시각 초. `YYYY-MM-DD HH:MM[:SS]` 또는 `HH:MM[:SS]` (날짜는 지금 것 그대로).
fn parse_clock(s: &str, now: i64) -> Option<i64> {
    use chrono::{NaiveDateTime, NaiveTime};
    for f in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(s, f) {
            return Some(t.and_utc().timestamp());
        }
    }
    let day = chrono::DateTime::from_timestamp(now, 0)?.date_naive();
    for f in ["%H:%M:%S", "%H:%M"] {
        if let Ok(t) = NaiveTime::parse_from_str(s, f) {
            return Some(day.and_time(t).and_utc().timestamp());
        }
    }
    None
}

/// 기울기 패드: 점을 끌어 기울인다 (원 안 = -1 ~ 1 g, 오른쪽 · 아래로 끌면 그쪽이 내려감). 두 번 누르면 평평하게.
fn tilt_pad(ui: &mut egui::Ui, tilt: &mut (f32, f32)) {
    use egui::{pos2, vec2, Stroke};
    let p = theme::pal(ui);
    let s = 2.0 * ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(vec2(s, s), egui::Sense::click_and_drag());
    let c = rect.center();
    let r = s / 2.0 - 4.0;
    if resp.double_clicked() {
        *tilt = (0.0, 0.0);
    } else if resp.dragged() || resp.is_pointer_button_down_on() {
        if let Some(m) = resp.interact_pointer_pos() {
            let mut d = (m - c) / r;
            if d.length() > 1.0 {
                d = d.normalized();
            }
            *tilt = ((d.x * 100.0).round() / 100.0, (d.y * 100.0).round() / 100.0);
        }
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, p.input_bg);
    painter.circle_stroke(c, r, Stroke::new(1.0, p.border));
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], Stroke::new(1.0, p.line));
    painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], Stroke::new(1.0, p.line));
    let dot = c + vec2(tilt.0, tilt.1) * r;
    let col = if *tilt == (0.0, 0.0) { theme::tone(ui, Tone::Dim) } else { p.info };
    painter.circle_filled(dot, 4.0, col);
    resp.on_hover_text("끌어서 기울이기 (오른쪽 · 아래로 끌면 그쪽이 내려감) · 두 번 누르면 평평하게");
}

#[cfg(test)]
mod tests {
    use super::{clock_text, parse_clock};

    #[test]
    fn clock_text_and_parse() {
        let t = crate::sim::TEST_CLOCK; // 2026-01-01 (목) 09:00:00
        assert_eq!(clock_text(t), "2026-01-01 09:00:00 Thu");
        assert_eq!(parse_clock("2026-01-01 09:00:00", 0), Some(t));
        assert_eq!(parse_clock("2026-01-01 09:00", 0), Some(t));
        assert_eq!(parse_clock("06:59:50", t), Some(t - 2 * 3600 - 10), "날짜는 그대로");
        assert_eq!(parse_clock("23:30", t), Some(t + 14 * 3600 + 30 * 60));
        assert_eq!(parse_clock("내일", t), None);
        assert_eq!(parse_clock("25:00", t), None);
    }
}
