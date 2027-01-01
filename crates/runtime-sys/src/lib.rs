//! 공유 게임 런타임(`/runtime`, C + Lua 5.4)의 FFI 와 안전한 감싸기 [`Vm`]. 헤더: `runtime/include/m42.h`.
//!
//! 런타임은 전역 상태 하나뿐이라, [`Vm::lock`] 이 잠금을 쥔 손잡이를 준다 (여러 스레드 · 테스트가 동시에 못 쓰게).

use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::sync::{Mutex, MutexGuard};

pub const SCREEN_W: usize = 400;
pub const SCREEN_H: usize = 300;
/// 1비트 프레임버퍼 한 줄 바이트 수.
pub const FB_STRIDE: usize = SCREEN_W / 8;
pub const FB_BYTES: usize = FB_STRIDE * SCREEN_H;
/// 기본 Lua 힙 한도 (`M42_HEAP_LIMIT_DEFAULT`).
pub const HEAP_LIMIT_DEFAULT: usize = 1024 * 1024;
/// 소리 표본율 (`M42_SND_RATE`, 모노 16비트).
pub const SND_RATE: u32 = 16000;

/// 한 프레임의 그리기 일 (`m42_draw_stat_t`, runtime/include/m42.h). 시뮬레이터가 기기 프레임 시간을 어림한다.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DrawStat {
    pub pset: u32,
    pub span: u32,
    pub span_bytes: u32,
    pub bits: u32,
    pub glyph: u32,
    pub spr_rows: u32,
    pub cls: u32,
    pub cls_gray: u32,
    pub copy: u32,
    pub poly_rows: u32,
    pub poly_edges: u32,
    pub fog_rows: u32,
    pub fog_px: u32,
    pub iso_cells: u32,
    pub polys: u32,
    pub strokes: u32,
    pub stroke_rows: u32,
    pub cam_pts: u32,
    pub caps: u32,
    pub cap_rows: u32,
    pub cap_px: u32,
    pub cap_out: u32,
}

/// `net.start` 의 data · `net.send` 한 번의 최대 크기 (`M42_NET_DATA_MAX`).
pub const NET_DATA_MAX: usize = 200;
/// `net.start` 의 mode.
pub const NET_INPUT: u8 = 0;
pub const NET_MSG: u8 = 1;

/// 끝난 까닭 (`M42_NET_END_*`).
pub const NET_END_STOP: u8 = 1;
pub const NET_END_LEFT: u8 = 2;
pub const NET_END_LOST: u8 = 3;
pub const NET_END_DESYNC: u8 = 4;
pub const NET_END_ERROR: u8 = 5;

/// 연결 상태 (`m42_net_stat_t`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetStat {
    pub on: u8,
    pub mode: u8,
    pub me: u8,
    pub ended: u8,
    pub peer_paused: u8,
    pub syncing: u8,
    pub wait_ms: u32,
    pub frame: u32,
    pub late: u32,
    pub resyncs: u32,
    pub check: u16,
}

/// [`Vm::net_step`] 의 답.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetStep {
    /// 연결이 없다
    Off,
    /// 버튼이 들어갔다: [`Vm::net_frame`]
    Ready,
    /// 상대 버튼을 기다린다: 조금 뒤에 다시
    Wait,
    /// 끝났다 (까닭 = `net_stat().ended`)
    Ended,
}

/// 연결 정보 (`m42_net_cfg_t`). 두 쪽이 `me` · `peer` 말고는 같아야 한다.
#[derive(Debug, Clone)]
pub struct NetCfg {
    pub mode: u8,
    pub me: u8,
    pub delay: u8,
    pub seed: u32,
    pub data: Vec<u8>,
    pub peer: String,
}

pub mod ffi {
    use std::ffi::{c_char, c_int, c_void};

    /// `m42_read_fn`: require 가 파일을 읽을 때.
    pub type ReadFn = unsafe extern "C" fn(ctx: *mut c_void, path: *const c_char, len: *mut usize) -> *const c_char;
    pub type WriteFn =
        unsafe extern "C" fn(ctx: *mut c_void, path: *const c_char, data: *const c_char, len: usize) -> c_int;
    /// `m42_stream_fn`: 음성 파일을 조금씩 읽을 때.
    pub type StreamFn =
        unsafe extern "C" fn(ctx: *mut c_void, path: *const c_char, offset: u32, buf: *mut c_void, len: u32) -> c_int;

    /// `m42_net_send_fn`: 상대에게 보낼 메시지.
    pub type SendFn = unsafe extern "C" fn(ctx: *mut c_void, msg: *const u8, len: c_int) -> c_int;

    /// `m42_net_cfg_t`
    #[repr(C)]
    pub struct NetCfgRaw {
        pub mode: u8,
        pub me: u8,
        pub delay: u8,
        pub seed: u32,
        pub data: *const c_char,
        pub data_len: u16,
        pub peer: *const c_char,
    }
    /// `m42_net_req_t`
    #[repr(C)]
    pub struct NetReqRaw {
        pub mode: u8,
        pub data_len: u16,
        pub data: [u8; super::NET_DATA_MAX],
    }

    unsafe extern "C" {
        pub fn m42_api_version() -> u32;
        pub fn m42_fb() -> *mut u8;
        pub fn m42_cls(c: c_int);
        pub fn m42_pset(x: c_int, y: c_int, c: c_int);
        pub fn m42_text(x: c_int, y: c_int, s: *const c_char, c: c_int) -> c_int;
        pub fn m42_font_add(name: *const c_char, data: *const u8, len: usize) -> c_int;
        pub fn m42_btn_set(mask: u8);
        pub fn m42_touch_set(down: c_int, x: c_int, y: c_int);
        pub fn m42_vibe() -> u8;
        pub fn m42_tilt_set(x_mg: c_int, y_mg: c_int, z_mg: c_int);
        pub fn m42_clock_set(sec: i64);
        pub fn m42_log_pop(buf: *mut c_char, size: c_int) -> c_int;
        pub fn m42_vm_load(src: *const c_char, len: usize, name: *const c_char) -> c_int;
        pub fn m42_vm_frame() -> c_int;
        pub fn m42_vm_close();
        pub fn m42_vm_running() -> c_int;
        pub fn m42_vm_error() -> *const c_char;
        pub fn m42_vm_set_heap_limit(bytes: usize);
        pub fn m42_vm_heap_used() -> usize;
        pub fn m42_vm_heap_peak() -> usize;
        pub fn m42_vm_heap_limit() -> usize;
        pub fn m42_vm_set_strip_locals(on: c_int);
        pub fn m42_vm_strip_bytes() -> usize;
        pub fn m42_vm_instr() -> u32;
        pub fn m42_draw_stat() -> *const super::DrawStat;
        pub fn m42_vm_frames() -> u32;
        pub fn m42_vm_set_profile(on: c_int);
        pub fn m42_vm_profile_collect(on: c_int);
        pub fn m42_vm_profile(kind: c_int, i: c_int) -> *const super::ProfRaw;
        pub fn m42_vm_set_fps(fps: c_int);
        pub fn m42_vm_set_reader(f: Option<ReadFn>, ctx: *mut c_void);
        pub fn m42_vm_set_writer(f: Option<WriteFn>, ctx: *mut c_void);
        pub fn m42_vm_save_flush();
        pub fn m42_net_set_sender(f: Option<SendFn>, ctx: *mut c_void);
        pub fn m42_net_begin(cfg: *const NetCfgRaw) -> c_int;
        pub fn m42_net_end();
        pub fn m42_net_recv(msg: *const u8, len: c_int);
        pub fn m42_net_lost();
        pub fn m42_net_pause(on: c_int);
        pub fn m42_net_quit(why: c_int);
        pub fn m42_net_poll();
        pub fn m42_net_step(buttons: u8, now_ms: u32) -> c_int;
        pub fn m42_net_request(r: *mut NetReqRaw) -> c_int;
        pub fn m42_net_stat(s: *mut super::NetStat);
        pub fn m42_snd_mix(out: *mut i16, n: c_int);
        pub fn m42_snd_set_stream(f: Option<StreamFn>, ctx: *mut c_void);
    }
}

/// 런타임 판 (`M42_API_VERSION`).
pub fn api_version() -> u32 {
    unsafe { ffi::m42_api_version() }
}

static LOCK: Mutex<()> = Mutex::new(());

/// require 가 읽는 파일들 (프로젝트 안 상대 경로 → 내용). [`Vm::set_files`] 로 바꾼다.
static FILES: Mutex<BTreeMap<String, Vec<u8>>> = Mutex::new(BTreeMap::new());

/// 런타임의 require 가 부른다. 돌려준 포인터는 FILES 의 값을 가리킨다: FILES 는 `&mut Vm` 을 쥔 `set_files` 에서만
/// 바뀌고, 이 함수는 Vm 호출(load · frame) 안에서만 불리므로 그동안 값이 살아 있다.
unsafe extern "C" fn read_file(_ctx: *mut c_void, path: *const c_char, len: *mut usize) -> *const c_char {
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
    if path == SAVE_FILE {
        // 저장 파일은 FILES 가 아니라 SAVE 에서. 런타임은 불러올 때 곧바로 읽고 끝낸다 (그 뒤에야 write_save 가 바꾼다).
        let save = SAVE.lock().unwrap_or_else(|e| e.into_inner());
        return match &save.data {
            Some(d) => {
                unsafe { *len = d.len() };
                d.as_ptr() as *const c_char
            }
            None => std::ptr::null(),
        };
    }
    let files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    match files.get(path.as_ref()) {
        Some(data) => {
            unsafe { *len = data.len() };
            data.as_ptr() as *const c_char
        }
        None => std::ptr::null(),
    }
}

/// 음성 파일 (snd.voice) 을 찾는 프로젝트 폴더. 없으면 FILES 에서만. [`Vm::set_sound_root`].
static SOUND_ROOT: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);
/// 지금 열어 둔 음성 파일 (같은 파일을 조금씩 이어 읽으니 다시 열지 않는다).
/// 열어 둔 소리 파일 (음성 · MIDI 가 함께 읽으니 몇 개를 같이, 최근에 쓴 것이 앞).
static SOUND_FILE: Mutex<Vec<(String, std::fs::File)>> = Mutex::new(Vec::new());
const SOUND_OPEN_MAX: usize = 4;

/// 런타임 소리가 음성 파일을 조금씩 읽는다: FILES (메모리 프로젝트 · 시험) 에 있으면 거기서, 아니면 프로젝트 폴더에서.
/// 프로젝트 밖 (`..` · 절대 경로) 은 없는 파일로 본다.
unsafe extern "C" fn stream_file(_ctx: *mut c_void, path: *const c_char, offset: u32, buf: *mut c_void, len: u32) -> c_int {
    use std::io::{Read, Seek, SeekFrom};
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy().into_owned();
    let out = unsafe { std::slice::from_raw_parts_mut(buf as *mut u8, len as usize) };
    if let Some(data) = FILES.lock().unwrap_or_else(|e| e.into_inner()).get(&path) {
        let start = (offset as usize).min(data.len());
        let n = (data.len() - start).min(out.len());
        out[..n].copy_from_slice(&data[start..start + n]);
        return n as c_int;
    }
    if path.is_empty() || path.starts_with('/') || path.split(['/', '\\']).any(|c| c == "..") || path.contains(':') {
        return -1;
    }
    let Some(root) = SOUND_ROOT.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return -1 };
    let mut open = SOUND_FILE.lock().unwrap_or_else(|e| e.into_inner());
    match open.iter().position(|(p, _)| *p == path) {
        Some(0) => {}
        Some(i) => {
            let e = open.remove(i);
            open.insert(0, e);
        }
        None => {
            let Ok(f) = std::fs::File::open(root.join(&path)) else { return -1 };
            open.truncate(SOUND_OPEN_MAX - 1);
            open.insert(0, (path, f));
        }
    }
    let f = &mut open[0].1;
    if f.seek(SeekFrom::Start(offset as u64)).is_err() {
        return -1;
    }
    let mut n = 0;
    while n < out.len() {
        match f.read(&mut out[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(_) => return -1,
        }
    }
    n as c_int
}

/// 게임 저장 파일 이름 (런타임 `M42_SAVE_FILE`). 프로젝트 폴더 · 기기 카트 폴더에 둔다.
pub const SAVE_FILE: &str = "save.m42";

/// 게임 저장: 불러올 때 런타임이 읽을 내용과, 런타임이 새로 쓴 내용 (호스트가 아직 파일로 옮기지 않았으면 dirty).
struct SaveSlot {
    data: Option<Vec<u8>>,
    dirty: bool,
}

static SAVE: Mutex<SaveSlot> = Mutex::new(SaveSlot { data: None, dirty: false });

unsafe extern "C" fn write_save(_ctx: *mut c_void, path: *const c_char, data: *const c_char, len: usize) -> c_int {
    let path = unsafe { CStr::from_ptr(path) }.to_string_lossy();
    if path != SAVE_FILE {
        return -1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(data as *const u8, len) }.to_vec();
    let mut save = SAVE.lock().unwrap_or_else(|e| e.into_inner());
    save.data = Some(bytes);
    save.dirty = true;
    0
}

/// 상대에게 보낼 메시지 (런타임이 넣고, 호스트가 [`Vm::net_take_out`] 으로 꺼내 나른다).
static NET_OUT: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

unsafe extern "C" fn net_send(_ctx: *mut c_void, msg: *const u8, len: c_int) -> c_int {
    let m = unsafe { std::slice::from_raw_parts(msg, len as usize) }.to_vec();
    NET_OUT.lock().unwrap_or_else(|e| e.into_inner()).push(m);
    0
}

/// 내장 글꼴 (`runtime/fonts/README.md`). 런타임은 데이터를 복사하지 않고 가리키므로 `'static` 이어야 한다.
pub const BUILTIN_FONTS: &[(&str, &[u8])] = &[
    ("galmuri9", include_bytes!("../../../runtime/fonts/galmuri9.m42f")),
    ("galmuri11", include_bytes!("../../../runtime/fonts/galmuri11.m42f")),
    ("galmuri11b", include_bytes!("../../../runtime/fonts/galmuri11b.m42f")),
    ("neodgm", include_bytes!("../../../runtime/fonts/neodgm.m42f")),
];

/// 내장 글꼴 이름 ("default" 포함).
pub fn font_names() -> Vec<&'static str> {
    std::iter::once("default").chain(BUILTIN_FONTS.iter().map(|(n, _)| *n)).collect()
}

fn register_builtin_fonts() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        for (name, data) in BUILTIN_FONTS {
            let n = std::ffi::CString::new(*name).unwrap();
            let r = unsafe { ffi::m42_font_add(n.as_ptr(), data.as_ptr(), data.len()) };
            assert_eq!(r, 0, "built-in font {name}");
        }
        unsafe { ffi::m42_vm_set_reader(Some(read_file), std::ptr::null_mut()) };
        unsafe { ffi::m42_vm_set_writer(Some(write_save), std::ptr::null_mut()) };
        unsafe { ffi::m42_net_set_sender(Some(net_send), std::ptr::null_mut()) };
        unsafe { ffi::m42_snd_set_stream(Some(stream_file), std::ptr::null_mut()) };
    });
}

/// 게임 런타임 손잡이. 쥐고 있는 동안 다른 곳은 런타임을 못 쓴다.
pub struct Vm {
    _guard: MutexGuard<'static, ()>,
    /// 다음 프레임에 넣을 터치 자리 (화면 픽셀). [`Vm::set_touch`]
    touch: Option<(i32, i32)>,
}

impl Vm {
    /// 런타임을 잡는다 (다른 곳이 쥐고 있으면 기다린다).
    pub fn lock() -> Self {
        let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        register_builtin_fonts();
        Self { _guard: guard, touch: None }
    }

    /// 게임 스크립트를 불러 `init()` 까지 부른다. 이전 게임 · 스프라이트는 지운다.
    pub fn load(&mut self, src: &str, name: &str) -> Result<(), String> {
        let name = std::ffi::CString::new(name.replace('\0', "")).unwrap_or_default();
        let r = unsafe { ffi::m42_vm_load(src.as_ptr() as *const c_char, src.len(), name.as_ptr()) };
        if r == 0 {
            Ok(())
        } else {
            Err(self.error())
        }
    }

    /// require 가 읽을 파일들을 바꾼다 (경로는 `/` 로 나눈 상대 경로, 예: `story.lua`, `data/items.lua`).
    pub fn set_files(&mut self, files: BTreeMap<String, Vec<u8>>) {
        *FILES.lock().unwrap_or_else(|e| e.into_inner()) = files;
    }

    /// 음성 파일 (`snd.voice`) 을 읽을 프로젝트 폴더 (None = [`Vm::set_files`] 의 파일에서만).
    pub fn set_sound_root(&mut self, dir: Option<std::path::PathBuf>) {
        *SOUND_ROOT.lock().unwrap_or_else(|e| e.into_inner()) = dir;
        SOUND_FILE.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// 소리 `out.len()` 샘플을 만든다 ([`SND_RATE`], 모노 16비트). 게임 프레임마다 약 `SND_RATE / fps`.
    pub fn audio(&mut self, out: &mut [i16]) {
        unsafe { ffi::m42_snd_mix(out.as_mut_ptr(), out.len() as c_int) };
    }

    /// 다음 [`Vm::load`] 가 읽을 저장 파일 내용 (None = 저장 없음, 새 게임). 쓴 것 표시도 지운다.
    pub fn set_save(&mut self, data: Option<Vec<u8>>) {
        *SAVE.lock().unwrap_or_else(|e| e.into_inner()) = SaveSlot { data, dirty: false };
    }

    /// 게임이 새로 쓴 저장 (지난번 이후 바뀌었으면 한 번만 준다). 호스트가 파일로 옮긴다.
    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        let mut save = SAVE.lock().unwrap_or_else(|e| e.into_inner());
        if !save.dirty {
            return None;
        }
        save.dirty = false;
        save.data.clone()
    }

    /// 쓰기 간격(`M42_SAVE_EVERY`) 때문에 아직 안 쓴 저장을 지금 쓴다. 그 뒤 [`Vm::take_save`].
    pub fn flush_save(&mut self) {
        unsafe { ffi::m42_vm_save_flush() };
    }

    /// 지금 진동 세기 (0 = 끔 · 255 = 가장 셈). 프레임 뒤에 읽는다.
    pub fn vibe(&self) -> u8 {
        unsafe { ffi::m42_vibe() }
    }

    /// 기울기 (g, 놓은 판 = 0, 0). x + = 오른쪽이 내려감, y + = 아래가 내려감. z 는 1 g 가 되게 채운다.
    pub fn set_tilt(&mut self, x: f32, y: f32) {
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        let mg = |v: f32| (v * 1000.0).round() as c_int;
        unsafe { ffi::m42_tilt_set(mg(x), mg(y), mg(z)) };
    }

    /// 현지 시각 (1970-01-01 00:00 부터 초, 시간대를 더한 값). 런타임이 프레임마다 1/fps 초씩 이어 센다.
    pub fn set_clock(&mut self, sec: i64) {
        unsafe { ffi::m42_clock_set(sec) };
    }

    /// 터치 자리 (화면 픽셀, 안 닿았으면 None). 바꿀 때까지 프레임마다 그대로 넣는다.
    pub fn set_touch(&mut self, t: Option<(i32, i32)>) {
        self.touch = t;
    }

    /// 버튼 상태(비트 k = up down left right a b start select)를 넣고 `update()` · `draw()` 한 번.
    pub fn frame(&mut self, buttons: u8) -> Result<(), String> {
        let (down, x, y) = self.touch.map_or((0, 0, 0), |(x, y)| (1, x, y));
        unsafe {
            ffi::m42_btn_set(buttons);
            ffi::m42_touch_set(down, x, y);
        }
        if !self.running() {
            return Err(self.error());
        }
        if unsafe { ffi::m42_vm_frame() } == 0 {
            Ok(())
        } else {
            Err(self.error())
        }
    }

    pub fn close(&mut self) {
        unsafe { ffi::m42_vm_close() }
    }

    // ── 기기 둘이 같이 (docs/15-net.md) ──

    /// 상대와 붙었다. mode 가 [`NET_INPUT`] 이면 이어서 게임을 처음부터 [`Vm::load`].
    pub fn net_begin(&mut self, c: &NetCfg) -> Result<(), String> {
        NET_OUT.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let peer = std::ffi::CString::new(c.peer.replace('\0', "")).unwrap_or_default();
        let raw = ffi::NetCfgRaw {
            mode: c.mode,
            me: c.me,
            delay: c.delay,
            seed: c.seed,
            data: c.data.as_ptr() as *const c_char,
            data_len: c.data.len() as u16,
            peer: peer.as_ptr(),
        };
        if unsafe { ffi::m42_net_begin(&raw) } == 0 { Ok(()) } else { Err("net: bad settings".into()) }
    }
    /// 연결 정리. `net.stop(글)` 로 끝났으면 다음에 불러오는 게임이 `net.data()` 로 그 글을 받는다.
    pub fn net_end(&mut self) {
        unsafe { ffi::m42_net_end() }
    }
    /// 이번 프레임의 내 버튼을 넣고, 계산해도 되는지 묻는다.
    pub fn net_step(&mut self, buttons: u8, now_ms: u32) -> NetStep {
        match unsafe { ffi::m42_net_step(buttons, now_ms) } {
            1 => NetStep::Ready,
            2 => NetStep::Wait,
            3 => NetStep::Ended,
            _ => NetStep::Off,
        }
    }
    /// [`NetStep::Ready`] 뒤의 한 프레임 (버튼은 `net_step` 이 넣었다).
    pub fn net_frame(&mut self) -> Result<(), String> {
        let (down, x, y) = self.touch.map_or((0, 0, 0), |(x, y)| (1, x, y));
        unsafe { ffi::m42_touch_set(down, x, y) };
        if self.running() && unsafe { ffi::m42_vm_frame() } == 0 { Ok(()) } else { Err(self.error()) }
    }
    pub fn net_recv(&mut self, msg: &[u8]) {
        unsafe { ffi::m42_net_recv(msg.as_ptr(), msg.len() as c_int) }
    }
    /// 보낼 메시지를 모두 꺼낸다 (차례대로 나른다).
    pub fn net_take_out(&mut self) -> Vec<Vec<u8>> {
        unsafe { ffi::m42_net_poll() };
        std::mem::take(&mut *NET_OUT.lock().unwrap_or_else(|e| e.into_inner()))
    }
    pub fn net_lost(&mut self) {
        unsafe { ffi::m42_net_lost() }
    }
    pub fn net_pause(&mut self, on: bool) {
        unsafe { ffi::m42_net_pause(on as c_int) }
    }
    pub fn net_quit(&mut self, why: u8) {
        unsafe { ffi::m42_net_quit(why as c_int) }
    }
    /// 게임이 `net.start` 를 불렀나: (mode, data).
    pub fn net_request(&mut self) -> Option<(u8, Vec<u8>)> {
        let mut r = ffi::NetReqRaw { mode: 0, data_len: 0, data: [0; NET_DATA_MAX] };
        if unsafe { ffi::m42_net_request(&mut r) } == 0 {
            return None;
        }
        Some((r.mode, r.data[..r.data_len as usize].to_vec()))
    }
    pub fn net_stat(&self) -> NetStat {
        let mut s = NetStat::default();
        unsafe { ffi::m42_net_stat(&mut s) };
        s
    }

    pub fn running(&self) -> bool {
        unsafe { ffi::m42_vm_running() != 0 }
    }

    /// 마지막 오류 (없으면 빈 문자열).
    pub fn error(&self) -> String {
        unsafe { CStr::from_ptr(ffi::m42_vm_error()) }.to_string_lossy().into_owned()
    }

    pub fn set_heap_limit(&mut self, bytes: usize) {
        unsafe { ffi::m42_vm_set_heap_limit(bytes) }
    }
    /// 불러올 때 지역 변수 · 업밸류 이름을 버린다 (기기 힙 절약, 줄 번호는 남음 — m42.h). 다음 load 부터.
    pub fn set_strip_locals(&mut self, on: bool) {
        unsafe { ffi::m42_vm_set_strip_locals(c_int::from(on)) }
    }
    /// 이름을 버리지 않을 때: 기기 (`M42_STRIP_LOCALS` 1) 라면 줄었을 힙 바이트 (어림, 조금 많게).
    pub fn strip_bytes(&self) -> usize {
        unsafe { ffi::m42_vm_strip_bytes() }
    }
    pub fn heap_used(&self) -> usize {
        unsafe { ffi::m42_vm_heap_used() }
    }
    pub fn heap_peak(&self) -> usize {
        unsafe { ffi::m42_vm_heap_peak() }
    }
    pub fn heap_limit(&self) -> usize {
        unsafe { ffi::m42_vm_heap_limit() }
    }
    /// 마지막 프레임의 Lua 명령 수 (1000 단위).
    pub fn instr(&self) -> u32 {
        unsafe { ffi::m42_vm_instr() }
    }
    /// 마지막 프레임의 그리기 일 (기기 프레임 시간 어림용).
    pub fn draw_stat(&self) -> DrawStat {
        unsafe { *ffi::m42_draw_stat() }
    }
    /// 불러온 뒤 지난 프레임 수.
    pub fn frames(&self) -> u32 {
        unsafe { ffi::m42_vm_frames() }
    }
    pub fn set_fps(&mut self, fps: u32) {
        unsafe { ffi::m42_vm_set_fps(fps as c_int) }
    }

    /// 프로파일러 켜기 · 끄기 (load 전에 켠다 — 명령마다 hook 이라 몇 배 느리다). 켜면 앞 결과는 지운다.
    pub fn set_profile(&mut self, on: bool) {
        unsafe { ffi::m42_vm_set_profile(on as c_int) }
    }
    /// 세기 시작 · 멈춤 (켠 뒤, 볼 프레임 구간에서만).
    pub fn profile_collect(&mut self, on: bool) {
        unsafe { ffi::m42_vm_profile_collect(on as c_int) }
    }
    /// 센 결과 (정렬 안 됨): `funcs` = 함수마다 (줄 = 정의한 줄), `lines` = 줄마다. 끄기 전에 읽는다.
    pub fn profile(&self) -> Profile {
        let read = |kind: c_int| {
            let mut v = Vec::new();
            for i in 0.. {
                let p = unsafe { ffi::m42_vm_profile(kind, i) };
                if p.is_null() {
                    break;
                }
                let e = unsafe { &*p };
                let s = |b: &[c_char]| unsafe { CStr::from_ptr(b.as_ptr()) }.to_string_lossy().into_owned();
                v.push(ProfEntry { src: s(&e.src), line: e.line, name: s(&e.name), count: e.count as u64 });
            }
            v
        };
        Profile { funcs: read(0), lines: read(1) }
    }

    /// 프레임버퍼 (FB_BYTES 바이트, 한 줄 = FB_STRIDE, MSB 가 왼쪽 픽셀, 1 = 검정).
    pub fn framebuffer(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(ffi::m42_fb(), FB_BYTES) }
    }

    /// 점 하나 (0 흰색 / 1 검정). 화면 밖은 0.
    pub fn pixel(&self, x: usize, y: usize) -> u8 {
        if x >= SCREEN_W || y >= SCREEN_H {
            return 0;
        }
        (self.framebuffer()[y * FB_STRIDE + x / 8] >> (7 - x % 8)) & 1
    }

    /// 쌓인 기록 줄(log · print · 오류)을 모두 꺼낸다.
    pub fn drain_log(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        let mut buf = [0 as c_char; 256];
        while unsafe { ffi::m42_log_pop(buf.as_mut_ptr(), buf.len() as c_int) } >= 0 {
            out.push(unsafe { CStr::from_ptr(buf.as_ptr()) }.to_string_lossy().into_owned());
        }
        out
    }

    /// 화면에 직접 그리기 (스크립트 없을 때의 안내 화면 등).
    pub fn cls(&mut self, c: u8) {
        unsafe { ffi::m42_cls(c as c_int) }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u8) -> i32 {
        let s = std::ffi::CString::new(s.replace('\0', "")).unwrap_or_default();
        unsafe { ffi::m42_text(x, y, s.as_ptr(), c as c_int) }
    }
}

#[repr(C)]
pub struct ProfRaw {
    src: [c_char; 48],
    line: c_int,
    name: [c_char; 32],
    count: u32,
}

/// 프로파일 한 칸: 파일 · 줄 · 함수 이름 (줄 칸은 "") · Lua 명령 수 (자기 몫).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfEntry {
    pub src: String,
    pub line: i32,
    pub name: String,
    pub count: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Profile {
    pub funcs: Vec<ProfEntry>,
    pub lines: Vec<ProfEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn black(vm: &Vm) -> usize {
        vm.framebuffer().iter().map(|b| b.count_ones() as usize).sum()
    }

    #[test]
    fn api_version_is_1() {
        assert_eq!(api_version(), 1);
    }

    #[test]
    fn draws_from_lua() {
        let mut vm = Vm::lock();
        vm.load("function draw() cls(0) pset(0,0) pset(399,299) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert_eq!(vm.framebuffer()[0], 0x80);
        assert_eq!(vm.framebuffer()[FB_BYTES - 1], 0x01);
        assert_eq!(black(&vm), 2);
    }

    #[test]
    fn strip_locals_keeps_line_numbers() {
        // 지역 변수 이름을 버려도 오류에 파일:줄은 남고, 이름만 빠진다. 힙은 준다
        let mut src = String::from("local function f()\n  local hero = nil\n  return hero.x\nend\nfunction update() f() end\n");
        for i in 0..200 {
            src.push_str(&format!("function g{i}(a, b, c) local d, e = a + b, b * c return d - e end\n"));
        }
        let mut vm = Vm::lock();
        let run = |vm: &mut Vm, strip: bool| {
            vm.set_strip_locals(strip);
            vm.load(&src, "t.lua").unwrap();
            let heap = vm.heap_used();
            let err = vm.frame(0).unwrap_err();
            vm.set_strip_locals(false);
            (heap, err)
        };
        let (full, e_full) = run(&mut vm, false);
        let (stripped, e_strip) = run(&mut vm, true);
        assert!(e_full.contains("t.lua:3:") && e_full.contains("local 'hero'"), "{e_full}");
        assert!(e_strip.contains("t.lua:3:") && !e_strip.contains("'hero'"), "{e_strip}");
        assert!(stripped + 8 * 1024 < full, "heap {full} → {stripped}");
        // 버리지 않을 때 센 「줄었을 양」 은 실제 차이와 비슷하다 (이름이 다른 데 쓰이면 조금 많게)
        vm.load(&src, "t.lua").unwrap();
        let est = vm.strip_bytes();
        let real = full - stripped;
        assert!(est >= real && est < real + real / 4, "strip est {est} real {real}");
    }

    #[test]
    fn screen_load_shifted() {
        // 그려 두고 밀어서 되살린 화면 = 처음부터 밀린 자리에 그린 화면 (검정만 — 회색은 화면에 붙은 무늬)
        let scene = |dx: i32, dy: i32| {
            format!(
                "poly({{{a},{b},{c},{d},{e},{f}}},1,true) circ({g},{h},9) line({i},{j},{k},{l}) pset({o},{m}) pset({p},{n})",
                a = 50 + dx, b = 40 + dy, c = 130 + dx, d = 70 + dy, e = 60 + dx, f = 120 + dy,
                g = 200 + dx, h = 150 + dy, i = 20 + dx, j = 280 + dy, k = 380 + dx, l = 20 + dy, m = 100 + dy, n = 200 + dy, o = 30 + dx, p = 370 + dx
            )
        };
        let mut vm = Vm::lock();
        for (dx, dy) in [(-13, 7), (5, -3), (8, 0), (0, -16), (-1, 1)] {
            vm.load(&format!("function draw() cls() {} screen_save() cls(1) screen_load({dx}, {dy}) end", scene(0, 0)), "t.lua")
                .unwrap();
            vm.frame(0).unwrap();
            let got = vm.framebuffer().to_vec();
            vm.load(&format!("function draw() cls() {} end", scene(dx, dy)), "t.lua").unwrap();
            vm.frame(0).unwrap();
            let fb = vm.framebuffer();
            let bad = (0..FB_BYTES).find(|&i| got[i] != fb[i]);
            assert!(bad.is_none(), "shift {dx},{dy}: byte {:?} got {:08b} want {:08b}", bad.map(|i| (i % 50 * 8, i / 50)), got[bad.unwrap()], fb[bad.unwrap()]);
        }
    }

    #[test]
    fn far_lines_are_clipped_not_walked() {
        // 화면 밖 먼 끝점 선 (투영 꼭짓점이 카메라 면 가까이에서 수백만 px) 을 점마다 따라가지 않는다 — 펌웨어 보고 (molly frame too long)
        let mut vm = Vm::lock();
        let far = "line(-3e6,10,3e6,20) line(-1e12,0,1e12,299) line(200,150,5e7,-4e7) line(0/0,0,10,10) \
                   poly({-2e6,-1e6, 3e6,150, 200,4e6}, 1) poly({1e300,1e300, -1e300,5, 50,50}, 1)";
        vm.load(&format!("function draw() cls() {far} end"), "t.lua").unwrap();
        let t0 = std::time::Instant::now();
        vm.frame(0).unwrap();
        assert!(t0.elapsed().as_millis() < 200, "far lines took {:?}", t0.elapsed());
        // 화면을 가로지른 선은 보인다: line(-3e6,10,3e6,20) 은 가운데 (x 200) 에서 y 15 근처
        let fb = vm.framebuffer();
        let bit = |x: usize, y: usize| (fb[y * FB_STRIDE + x / 8] >> (7 - x % 8)) & 1;
        assert!((13..=17).any(|y| bit(200, y) == 1), "crossing line missing");
        assert!((0..SCREEN_W).all(|x| (0..SCREEN_H).any(|y| bit(x, y) == 1)));

        // 가까운 선 (끝점이 화면에서 4096 px 안) 은 예전과 점 하나까지 같다: 직접 Bresenham 으로 견줌
        vm.load("function draw() cls() line(-3000,-50,3500,330) line(410,-20,-30,310) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        let got = vm.framebuffer().to_vec();
        let mut want = vec![0u8; FB_BYTES];
        for (mut x0, mut y0, x1, y1) in [(-3000i32, -50i32, 3500i32, 330i32), (410, -20, -30, 310)] {
            let (dx, sx) = ((x1 - x0).abs(), if x0 < x1 { 1 } else { -1 });
            let (dy, sy) = (-(y1 - y0).abs(), if y0 < y1 { 1 } else { -1 });
            let mut err = dx + dy;
            loop {
                if (0..SCREEN_W as i32).contains(&x0) && (0..SCREEN_H as i32).contains(&y0) {
                    want[y0 as usize * FB_STRIDE + x0 as usize / 8] |= 0x80 >> (x0 % 8);
                }
                if x0 == x1 && y0 == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x0 += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y0 += sy;
                }
            }
        }
        assert!(got == want, "near lines changed");
    }

    #[test]
    fn screen_load_rect_only_touches_rect() {
        // 사각형 안만 (밀어서) 되살리고 밖은 그대로
        let mut vm = Vm::lock();
        let scene = "poly({50,40,130,70,60,120},1,true) circ(200,150,30,1,true) line(0,0,399,299)";
        vm.load(&format!("function draw() cls() {scene} screen_save() cls() rect(0,0,400,300,1,true) screen_load(5, -3, 37, 21, 150, 140) end"), "t.lua")
            .unwrap();
        vm.frame(0).unwrap();
        let got = vm.framebuffer().to_vec();
        vm.load(&format!("function draw() cls() {scene} screen_save() screen_load(5, -3) end"), "t.lua").unwrap();
        vm.frame(0).unwrap();
        let shifted = vm.framebuffer().to_vec();
        for y in 0..SCREEN_H {
            for x in 0..SCREEN_W {
                let inside = (37..187).contains(&x) && (21..161).contains(&y);
                let bit = |b: &[u8]| (b[y * FB_STRIDE + x / 8] >> (7 - x % 8)) & 1;
                let want = if inside { bit(&shifted) } else { 1 };
                assert_eq!(bit(&got), want, "{x},{y}");
            }
        }
    }

    #[test]
    fn pattern_origin_moves_gray() {
        // 무늬 원점을 (dx, dy) 로 두고 (dx, dy) 만큼 옮겨 그린 회색 = 원점 (0,0) 에서 그린 것을 민 것
        let mut vm = Vm::lock();
        let gray = |dx: i32, dy: i32| {
            format!(
                "rect({},{},90,60,gray(7),true) poly({{{},{},{},{},{},{}}},gray(11),true) fog({{{},{},30,20,0.8}}) text({},{},'가A',gray(9))",
                20 + dx, 30 + dy, 150 + dx, 40 + dy, 230 + dx, 60 + dy, 170 + dx, 130 + dy, 300 + dx, 200 + dy, 30 + dx, 200 + dy
            )
        };
        for (dx, dy) in [(3, 5), (-6, 1), (13, -7)] {
            vm.load(&format!("function draw() cls() {} end", gray(0, 0)), "t.lua").unwrap();
            vm.frame(0).unwrap();
            let base = vm.framebuffer().to_vec();
            vm.load(&format!("function draw() cls() local ox, oy = pattern_origin({dx}, {dy}) assert(ox == 0 and oy == 0) {} pattern_origin() end", gray(dx, dy)), "t.lua")
                .unwrap();
            vm.frame(0).unwrap();
            for y in 0..SCREEN_H as i32 {
                for x in 0..SCREEN_W as i32 {
                    let (sx, sy) = (x - dx, y - dy);
                    let want = if sx >= 0 && sy >= 0 && (sx as usize) < SCREEN_W && (sy as usize) < SCREEN_H {
                        (base[sy as usize * FB_STRIDE + sx as usize / 8] >> (7 - sx % 8)) & 1
                    } else {
                        0
                    };
                    assert_eq!(vm.pixel(x as usize, y as usize), want, "origin {dx},{dy} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn poly_integer_path_matches_double() {
        // 기기용 정수 poly (Q8 몫 · 나머지) = 옛 double poly, 점 하나까지 — 정수 · 1/256 꼭짓점, 아무 모양 (볼록 아님 포함), 화면 밖 걸침
        unsafe extern "C" {
            fn m42_poly(xy: *const f64, n: std::ffi::c_int, c: std::ffi::c_int, fill: std::ffi::c_int);
            fn m42_poly_dbl(xy: *const f64, n: std::ffi::c_int, c: std::ffi::c_int);
        }
        let _vm = Vm::lock();
        let mut seed = 12345u32;
        let mut rnd = |m: u32| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed >> 8) % m
        };
        for case in 0..3000 {
            let n = 3 + rnd(6) as usize;
            let frac = case % 3 == 0;
            let xy: Vec<f64> = (0..2 * n)
                .map(|i| {
                    let base = rnd(if i % 2 == 0 { 520 } else { 420 }) as f64 - 60.0;
                    if frac { base + rnd(256) as f64 / 256.0 } else { base }
                })
                .collect();
            let c = if case % 2 == 0 { 1 } else { 0x100 + 8 };
            unsafe {
                ffi::m42_cls(0);
                m42_poly(xy.as_ptr(), n as _, c, 1);
                let a = std::slice::from_raw_parts(ffi::m42_fb(), FB_BYTES).to_vec();
                ffi::m42_cls(0);
                m42_poly_dbl(xy.as_ptr(), n as _, c);
                let b = std::slice::from_raw_parts(ffi::m42_fb(), FB_BYTES);
                assert!(a == b, "case {case}: {xy:?}");
            }
        }
    }

    #[test]
    fn iso_draws_like_polys_and_interleaves_objects() {
        let mut vm = Vm::lock();
        let setup = "local w = iso.new(-1, -1, -1, 6, 6, 4) \
                     w:style(1, { top = 0, right = gray(8), left = gray(4) }) \
                     local V = { cs = 1, sn = 0, cx = 0, cy = 0, ox = 200, oy = 100, s = 24 } ";
        // 블록 하나 = 같은 점의 poly · line (면 채우기 E · S → 윗면 → 옆면 테두리 → 윗 테두리)
        vm.load(&format!("{setup} function draw() cls() w:set(0, 0, 0, 1) assert(w:draw(V) == 1) end"), "t.lua").unwrap();
        vm.frame(0).unwrap();
        let a = vm.framebuffer().to_vec();
        vm.load(
            "function draw() cls() local E = {224,112, 200,124, 200,100, 224,88} local S = {200,124, 176,112, 176,88, 200,100} \
             poly(E, gray(8), true) poly(S, gray(4), true) poly({200,76, 224,88, 200,100, 176,88}, 0, true) poly(E, 1) poly(S, 1) \
             line(200,76,224,88) line(224,88,200,100) line(200,100,176,88) line(176,88,200,76) end",
            "t.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
        assert!(a == vm.framebuffer(), "iso block differs from polys");
        // 움직이는 것: 블록 (깊이 1.5) 보다 뒤면 가려지고 앞이면 위에
        for (k, want) in [(1.0, 0u8), (2.0, 1u8)] {
            vm.load(
                &format!("{setup} function draw() cls() w:set(0, 0, 0, 1) w:draw(V, {{ {k}, false, function(c) rect(190, 80, 20, 16, c, true) end, 1 }}, 1) end"),
                "t.lua",
            )
            .unwrap();
            vm.frame(0).unwrap();
            assert_eq!(vm.pixel(200, 88), want, "object depth {k}");
        }
        // 가려진 칸은 세지 않는다: 3×3×2 덩어리 → 위층 9 + 아래층 앞쪽 5. 그리기 사각형 밖이면 0.
        vm.load(
            &format!(
                "{setup} function draw() cls() for x = 0, 2 do for y = 0, 2 do for z = 0, 1 do w:set(x, y, z, 1) end end end \
                 assert(w:draw(V) == 14) clip(0, 0, 10, 10) assert(w:draw(V) == 0) clip() \
                 assert(w:get(2, 2, 1) == 1 and w:get(9, 9, 9) == 0) \
                 w:clear() w:set(0, -1, 2, 1) w:rotate(1) assert(w:get(4, 0, 2) == 1 and w:get(0, -1, 2) == 0) \
                 w:rotate(-1) assert(w:get(0, -1, 2) == 1) w:clear() assert(w:draw(V) == 0) end"
            ),
            "t.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
    }

    /// 한 프레임 그리고 화면을 돌려준다.
    fn drawn(vm: &mut Vm, body: &str) -> Vec<u8> {
        vm.load(&format!("function draw() cls() {body} end"), "t.lua").unwrap();
        vm.frame(0).unwrap();
        vm.framebuffer().to_vec()
    }

    #[test]
    fn stroke_shapes() {
        let mut vm = Vm::lock();
        // 곧은 선 (양 끝 평평) = 같은 네모 poly
        for (s, p) in [
            ("{50,60,5, 150,60,5}", "{50,55, 150,55, 150,65, 50,65}"),
            ("{80,40,7, 80,140,3}", "{73,40, 87,40, 83,140, 77,140}"),
        ] {
            let a = drawn(&mut vm, &format!("stroke({s}, 1, nil, 'flat')"));
            let b = drawn(&mut vm, &format!("poly({p}, 1, true)"));
            assert!(a == b && a.iter().any(|&x| x != 0), "{s}");
        }
        // 점마다 정의대로 (두 원을 감싼 볼록한 모양): 거리로 직접 견준다
        let (x0, y0, r0, x1, y1, r1) = (100.3f64, 80.7, 9.5, 160.2, 131.4, 4.2);
        drawn(&mut vm, &format!("stroke({{{x0},{y0},{r0}, {x1},{y1},{r1}}})"));
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = dx.hypot(dy);
        for y in 0..SCREEN_H {
            for x in 0..SCREEN_W {
                let (px, py) = (x as f64 + 0.5 - x0, y as f64 + 0.5 - y0);
                // 굵기가 변하는 캡슐까지의 거리: 축 방향 · 수직 방향
                let (u, v) = ((px * dx + py * dy) / l, ((px * dy - py * dx) / l).abs());
                let b = (r0 - r1) / l;
                let a = (1.0 - b * b).sqrt();
                let k = -b * v + a * u;
                let d = if k < 0.0 { u.hypot(v) - r0 } else if k > a * l { (u - l).hypot(v) - r1 } else { v * a + u * b - r0 };
                if d.abs() > 0.01 {
                    assert_eq!(vm.pixel(x, y), (d < 0.0) as u8, "{x},{y} d {d}");
                }
            }
        }
        // 테두리: 꺾인 선 안쪽은 이음매 없이 흰색, 겉 모양은 테두리 없는 것과 같다
        let pts = "{60,60,8, 110,90,7, 90,150,5}";
        let full = drawn(&mut vm, &format!("stroke({pts})"));
        let edged = drawn(&mut vm, &format!("stroke({pts}, 0, 1)"));
        assert!(edged.iter().zip(&full).all(|(e, f)| e & !f == 0), "edge outside the shape");
        assert_eq!((vm.pixel(110, 90), vm.pixel(85, 75), vm.pixel(100, 120)), (0, 0, 0));
        // 겉 점 (이웃 중 하나가 모양 밖) 은 모두 테두리
        let bit = |f: &[u8], x: usize, y: usize| (f[y * FB_STRIDE + x / 8] >> (7 - x % 8)) & 1;
        for y in 40..170 {
            for x in 40..130 {
                if bit(&full, x, y) == 1 && (bit(&full, x - 1, y) & bit(&full, x + 1, y) & bit(&full, x, y - 1) & bit(&full, x, y + 1)) == 0 {
                    assert_eq!(bit(&edged, x, y), 1, "no edge at {x},{y}");
                }
            }
        }
        // 이상한 값: 화면 밖 · NaN · 아주 큰 값 · 점 하나 · 빈 표는 오류 없이, 세 개씩이 아니면 오류
        drawn(&mut vm, "stroke({}) stroke({50,50,0/0, 1,1,1}) stroke({1e30,0,5, -1e30,9,5}) stroke({-50,-50,5, -90,-20,3}) stroke({200,150,10})");
        assert_eq!((vm.pixel(200, 150), vm.pixel(200, 158), vm.pixel(200, 162)), (1, 1, 0));
        vm.load("stroke({1,2})", "t.lua").unwrap_err();
        vm.load("stroke({1,2,3}, 1, 0, 'bad')", "t.lua").unwrap_err();
    }

    #[test]
    fn cam_projects_like_lua() {
        let mut vm = Vm::lock();
        let setup = "local O = { yaw = 0.7, pitch = 0.38, zoom = 54, dist = 16, tx = 9, ty = 7, tz = 1.4, ox = 200.5, oy = 168.5, near = 2.5 } \
            local v = cam.new(O) \
            local function P(x, y, z) local c, s, cp, sp = math.cos(O.yaw), math.sin(O.yaw), math.cos(O.pitch), math.sin(O.pitch) \
              local dx, dy, dz = x - O.tx, y - O.ty, z - O.tz local a, b = c * dx + s * dy, s * dx - c * dy \
              local d = b * cp - dz * sp local k = O.zoom * 16 / (16 + d) return O.ox + a * k, O.oy - (dz * cp + b * sp) * k, d, k end \
            local function near(a, b) return math.abs(a - b) < 0.01 end ";
        vm.load(
            &format!(
                "{setup} for i = 1, 200 do local x, y, z = rnd() * 14, rnd() * 15, rnd() * 4 \
                   local a, b, c, d = v:point(x, y, z) local e, f, g, h = P(x, y, z) \
                   assert(near(a, e) and near(b, f) and near(c, g) and near(d, h)) end \
                 local T, X, Y, D, K = {{ 100, 0, 50, 0, 100, 0 }}, {{}}, {{}}, {{}}, {{}} \
                 assert(v:points(T, X, Y, D, K, 5, 6, 1, 0.5, 0.01) == 2) \
                 local c, s = math.cos(0.5), math.sin(0.5) \
                 local a, b, d, k = P(5 + c, 6 + s, 1.5) assert(near(X[1], a) and near(Y[1], b) and near(D[1], d) and near(K[1], k)) \
                 a, b = P(5 - s, 6 + c, 1) assert(near(X[2], a) and near(Y[2], b)) \
                 assert(v:points(T, X, Y) == 2) \
                 assert(v:set({{ dist = 0 }}) == v) local _, _, _, k0 = v:point(0, 0, 0) assert(k0 == 54) \
                 local _, _, _, kb = cam.new({{ pitch = 0, tx = 0, ty = 0 }}):point(0, 30, 0) assert(kb == 0)"
            ),
            "t.lua",
        )
        .unwrap();
        // 선 · 이어진 선 · 면 = 옮긴 점으로 그린 2D 와 같다
        let a = drawn(&mut vm, &format!("{setup} v:line(4, 3, 0, 12, 9, 0) v:path({{4,3,0, 12,9,0, 9,11,1}}, 1) v:poly({{6,6,0, 9,6,0, 9,9,0, 6,9,0}}, gray(8), true)"));
        let b = drawn(
            &mut vm,
            &format!("{setup} local function L(a, b, c, d, e, f) local x, y = v:point(a, b, c) local z, w = v:point(d, e, f) line(x, y, z, w) end \
                L(4,3,0, 12,9,0) L(12,9,0, 9,11,1) local Q = {{}} for _, p in ipairs({{ {{6,6}}, {{9,6}}, {{9,9}}, {{6,9}} }}) do Q[#Q+1], Q[#Q+2] = v:point(p[1], p[2], 0) end \
                poly({{ Q[1], Q[2], Q[3], Q[4], Q[5], Q[6], Q[7], Q[8] }}, gray(8), true)"),
        );
        let diff: u32 = a.iter().zip(&b).map(|(p, q)| (p ^ q).count_ones()).sum();
        assert!(diff == 0 && a.iter().any(|&x| x != 0), "{diff} px differ");
        // 카메라 뒤로 이어지는 선 · 면은 잘려서 보인다 (뒤집혀 나타나지 않는다), 모두 뒤면 아무것도
        let t0 = std::time::Instant::now();
        let w = drawn(&mut vm, "local v = cam.new({ pitch = 0.3, tz = 1 }) v:line(0, -20, 0, 0, 60, 0) v:poly({-1,-5,0, 1,-5,0, 1,60,0, -1,60,0}, 1, true)");
        assert!(t0.elapsed().as_millis() < 200);
        assert_eq!((vm.pixel(200, 299), vm.pixel(200, 190)), (1, 1));
        // 먼 끝 (0, -20, 0) 은 화면 y 61 — 그 위에 무엇이 있으면 뒤쪽이 뒤집혀 나온 것
        assert!(w[..FB_STRIDE * 60].iter().all(|&x| x == 0), "flipped above the far end");
        let n = drawn(&mut vm, "local v = cam.new({ pitch = 0 }) v:line(0, 30, 0, 5, 40, 0) v:path({0,30,0, 1,50,1}) v:poly({0,30,0, 1,30,0, 1,40,0}, 1, true)");
        assert!(n.iter().all(|&x| x == 0));
        vm.load("cam.new({ zoom = 0 })", "t.lua").unwrap_err();
        vm.load("cam.new():path({1,2})", "t.lua").unwrap_err();
        vm.load("cam.new():points({1,2,'x'}, {}, {})", "t.lua").unwrap_err();
    }

    /// v:shapes: 점마다 정의대로 (막대마다 깊이, 가장 가까운 것, 이웃과 견주어 선) 따로 계산한 그림과 견준다.
    #[test]
    fn shapes_match_brute_force() {
        #[derive(Clone, Copy)]
        struct Cap { a: [f64; 4], b: [f64; 4], col: u8, key: usize, body: usize, soft: bool } // x, y, r, z
        let mut vm = Vm::lock();
        let mut seed = 7u32;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed % 10000) as f64 / 10000.0 };
        let (mut bad, mut ink, mut outline) = ([0u32; 2], 0u32, 0u32);
        for round in 0..24 {
            let taper = round % 2; // 홀수 번: 굵기가 변하는 막대
            // 평행 투영 · 정면 (pitch 0): 화면 X = 200 + x·10, Y = 150 − z·10, 깊이 = −y (yaw 0). 반 굵기 = r·10 + 0.7
            let (mut caps, mut lua) = (vec![], String::new());
            for body in 0..3usize {
                let pt: Vec<[f64; 3]> = (0..6).map(|_| [rnd() * 24.0 - 12.0, rnd() * 3.0, rnd() * 24.0 - 12.0]).collect();
                let cols = [0u8, 1, 0];
                let mut parts = String::new();
                for i in 0..6usize {
                    let (p, q) = (pt[i], pt[if i == 5 { 5 } else { i + 1 }]);
                    let (ra, k, m) = (0.4 + rnd() * 1.6, 0.75 + rnd() * 0.5, i % 3);
                    let rb = if taper == 1 { ra * k } else { ra };
                    parts += &format!("{},{},{ra},{rb},{},", i + 1, if i == 5 { 6 } else { i + 2 }, m + 1);
                    let f = |p: [f64; 3], r: f64| [200.0 + p[0] * 10.0, 150.0 - p[2] * 10.0, r * 10.0 + 0.7, -p[1]];
                    caps.push(Cap { a: f(p, ra), b: f(q, if i == 5 { ra } else { rb }), col: cols[m], key: body * 8 + m, body, soft: m == 2 });
                }
                let pts: String = pt.iter().map(|p| format!("{},{},{},", p[0], p[1], p[2])).collect();
                lua += &format!("{{ cam.shape({{ joints = 6, parts = {{ {parts} }}, soft = {{ 3 }}, edge = 0.3 }}), {{ {pts} }}, 0, 0, 0, 0, 1, 0, 1, 0 }},");
            }
            let clip = if round % 6 > 3 { "clip(120, 90, 150, 110)" } else { "" };
            drawn(&mut vm, &format!("{clip} cam.new({{ pitch = 0, dist = 0, zoom = 10 }}):shapes({{ {lua} }})"));
            let (cx0, cy0, cx1, cy1) = if clip.is_empty() { (0, 0, SCREEN_W as i32 - 1, SCREEN_H as i32 - 1) } else { (120, 90, 269, 199) };
            // 점 (x, y) 의 가장 앞 막대와 깊이
            let hit = |x: i32, y: i32| -> Option<(usize, f64)> {
                let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                let mut best: Option<(usize, f64)> = None;
                for (i, c) in caps.iter().enumerate() {
                    let (dx, dy) = (c.b[0] - c.a[0], c.b[1] - c.a[1]);
                    let l = dx.hypot(dy);
                    let (r0, r1) = (c.a[2], c.b[2]);
                    let t = if l > 1e-9 { ((px - c.a[0]) * dx + (py - c.a[1]) * dy) / (l * l) } else { 0.0 };
                    // 안인가: 두 원을 감싼 볼록한 모양
                    let inside = if l <= (r0 - r1).abs() + 1e-3 {
                        (px - c.a[0]).hypot(py - c.a[1]) < r0
                    } else {
                        let (u, v) = (t * l, ((px - c.a[0]) * dy - (py - c.a[1]) * dx).abs() / l);
                        let b = (r0 - r1) / l;
                        let a = (1.0 - b * b).sqrt();
                        let k = -b * v + a * u;
                        (if k < 0.0 { u.hypot(v) - r0 } else if k > a * l { (u - l).hypot(v) - r1 } else { v * a + u * b - r0 }) < 0.0
                    };
                    if !inside { continue; }
                    let tc = t.clamp(0.0, 1.0);
                    let (qx, qy) = (c.a[0] + dx * tc, c.a[1] + dy * tc);
                    let r = r0 + (r1 - r0) * tc;
                    let d2 = (px - qx).powi(2) + (py - qy).powi(2);
                    let z = c.a[3] + (c.b[3] - c.a[3]) * tc - (r - d2 / r) / 10.0;
                    if best.is_none_or(|b| z < b.1) { best = Some((i, z)); }
                }
                best
            };
            for y in cy0..=cy1 {
                for x in cx0..=cx1 {
                    let Some((i, z)) = hit(x, y) else { outline += (vm.pixel(x as usize, y as usize) != 0) as u32; continue };
                    ink += 1;
                    let c = caps[i];
                    let (mut v, mut rim, mut done) = (c.col, false, false);
                    for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                        if nx < cx0 || ny < cy0 || nx > cx1 || ny > cy1 { continue; }
                        let Some((j, zn)) = hit(nx, ny) else { rim = true; continue };
                        let (o, dz) = (caps[j], zn - z);
                        if i == j || done { continue; }
                        if dz > 0.3 || o.body != c.body && dz > 0.0 { v = if c.col == 1 && o.col == 1 { 0 } else { 1 }; done = true; continue; }
                        if o.key != c.key && dz > 0.0 && o.col != 1 && c.col != 1 && !o.soft && !c.soft { v = 1; done = true; }
                    }
                    let got = vm.pixel(x as usize, y as usize);
                    if rim { outline += (got != 1) as u32 } else { bad[taper] += (got != v) as u32 }
                }
            }
        }
        // 굵기가 변하는 막대의 깊이는 줄마다 한 굵기로 어림한다 → 만나는 선이 점 하나쯤 옮겨 갈 수 있다
        assert!(ink > 100_000 && outline == 0 && bad[0] < ink / 10_000 && (bad[1] as f64) < ink as f64 * 0.015, "{outline} · {bad:?} of {ink} px differ");
    }

    #[test]
    fn shapes_order_edges_and_errors() {
        let mut vm = Vm::lock();
        let pre = "local v = cam.new({ pitch = 0, dist = 0, zoom = 10, near = 1 }) \
            local S = cam.shape({ joints = 2, parts = { 1, 2, 3, 3, 1 } }) local BALL = cam.shape({ joints = 1, parts = { 1, 1, 5, 5, 1 } }) ";
        // 공 하나 = 테두리 있는 원, 안은 색
        drawn(&mut vm, &format!("{pre} rect(150, 100, 100, 100, 1, true) v:shapes({{ {{ BALL, {{ 0, 0, 0 }}, 0, 0, 0, 0, 1, 0 }} }})"));
        assert_eq!((vm.pixel(200, 150), vm.pixel(230, 150), vm.pixel(200, 99), vm.pixel(160, 110)), (0, 0, 1, 1));
        // 목록 순서는 상관없다. 가까운 쪽 (y 가 큰 쪽이 앞) 이 위
        let two = |a: &str, b: &str| format!("{pre} local P, Q = {{ S, {{ -10, 0, 0, 10, 0, 0 }}, 0, 0, 0, 0, 1, 0 }}, {{ S, {{ 0, 6, -10, 0, 6, 10 }}, 0, 0, 0, 0, 1, gray(8) }} v:shapes({{ {a}, {b} }})");
        let a = drawn(&mut vm, &two("P", "Q"));
        let b = drawn(&mut vm, &two("Q", "P"));
        assert!(a == b);
        let g = (0..8).map(|i| vm.pixel(196 + i, 150) as u32).sum::<u32>();
        assert_eq!(g, 4, "gray bar in front");
        assert_eq!((vm.pixel(169, 150), vm.pixel(150, 150)), (1, 0)); // 세로 막대 왼쪽 테두리 · 가로 막대 속
        // n 개만, 검정끼리는 흰 선, 카메라 뒤는 안 그린다, 막대가 없으면 아무것도
        drawn(&mut vm, &format!("{pre} v:shapes({{ {{ S, {{ -10, 0, 0, 10, 0, 0 }}, 0, 0, 0, 0, 1, 1 }}, {{ S, {{ 0, 6, -10, 0, 6, 10 }}, 0, 0, 0, 0, 1, 1 }} }})"));
        assert_eq!((vm.pixel(150, 150), vm.pixel(169, 150), vm.pixel(200, 150)), (1, 0, 1));
        let e = drawn(&mut vm, &format!("{pre} v:shapes({{ {{ S, {{ 0, 0, 0, 1, 0, 0 }} }} }}, 0) v:shapes({{}}) local w = cam.new({{ pitch = 0 }}) w:shapes({{ {{ S, {{ 0, 30, 0, 1, 30, 0 }} }} }})"));
        assert!(e.iter().all(|&x| x == 0));
        // 이상한 값도 멈추지 않는다 (NaN · 아주 큰 값 · 굵기 0)
        drawn(&mut vm, &format!("{pre} v:shapes({{ {{ S, {{ 0/0, 0, 0, 1, 0, 0 }} }}, {{ S, {{ 1e30, 0, 0, -1e30, 0, 5 }} }}, {{ BALL, {{ 0, 0, 0 }}, 0, 0, 0, 0, 0 }} }})"));
        for bad in [
            "cam.shape({ parts = { 1, 1, 1, 1, 1 } })",
            "cam.shape({ joints = 1, parts = { 1, 2, 1, 1, 1 } })",
            "cam.shape({ joints = 1, parts = { 1, 1, 1, 1, 9 } })",
            "cam.shape({ joints = 1, parts = {} })",
            "cam.new():shapes({ { 1, {} } })",
            "cam.new():shapes({ { cam.shape({ joints = 1, parts = { 1, 1, 1, 1, 1 } }), { 1, 2 } } })",
        ] {
            vm.load(bad, "t.lua").unwrap_err();
        }
    }

    #[test]
    fn sprite_capture_roundtrip() {
        // 화면을 떠서 다른 자리에 spr = 같은 그림 (key 색은 투명)
        let mut vm = Vm::lock();
        vm.load(
            "function draw() cls() rect(10,10,40,30,gray(8),true) circ(30,25,12) line(10,10,49,39)              local w, h = sprite_capture('cap', 10, 10, 40, 30, {key = 0}) assert(w == 40 and h == 30)              rect(200,100,40,30,1,true) spr('cap', 200, 100)              sprite_capture('edge', 390, 290, 20, 20) spr('edge', 100, 200) end",
            "t.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
        for y in 0..30 {
            for x in 0..40 {
                // key 0 (흰색) 자리는 투명 → 밑의 검정이 보인다
                let src = vm.pixel(10 + x, 10 + y);
                assert_eq!(vm.pixel(200 + x, 100 + y), 1, "{x},{y} (src {src})");
            }
        }
        // 화면 밖은 투명, 안쪽 흰색은 key 가 없으니 흰색으로 덮는다
        assert_eq!(vm.pixel(100, 200), 0);
        vm.load(
            "function draw() cls() rect(10,10,40,30,gray(8),true) circ(30,25,12)              sprite_capture('cap', 10, 10, 40, 30) rect(200,100,40,30,1,true) spr('cap', 200, 100) end",
            "t.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
        for y in 0..30 {
            for x in 0..40 {
                assert_eq!(vm.pixel(200 + x, 100 + y), vm.pixel(10 + x, 10 + y), "{x},{y}");
            }
        }
        assert!(vm.load("sprite_capture('x', 0, 0, 0, 5)", "t.lua").is_err());
    }

    #[test]
    fn profile_counts_functions_and_lines() {
        let mut vm = Vm::lock();
        vm.set_profile(true);
        vm.load(
            "local function heavy()\n  local s = 0\n  for i = 1, 1000 do s = s + i end\n  return s\nend\n\
             local function light() return 1 end\n\
             function draw() heavy() light() end\n",
            "p.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
        assert!(vm.profile().funcs.is_empty(), "not collecting yet");
        vm.profile_collect(true);
        vm.frame(0).unwrap();
        vm.frame(0).unwrap();
        vm.profile_collect(false);
        vm.frame(0).unwrap();
        let p = vm.profile();
        let heavy = p.funcs.iter().find(|e| e.line == 1).expect("heavy");
        let light = p.funcs.iter().find(|e| e.line == 6).expect("light");
        assert_eq!(heavy.name, "heavy");
        assert!(heavy.src.contains("p.lua"));
        assert!(heavy.count > 2 * 1900 && heavy.count < 2 * 2200, "{}", heavy.count);
        assert!(light.count < 20);
        let loop_line = p.lines.iter().find(|e| e.line == 3).expect("line 3");
        assert!(loop_line.count > 2 * 1900);
        // 프로파일 중에도 명령 수는 그대로 센다
        assert!(vm.instr() > 1900 && vm.instr() < 2200, "{}", vm.instr());
        vm.set_profile(false);
        assert!(vm.profile().funcs.is_empty());
    }

    #[test]
    fn clip_skips_outside() {
        // clip 밖 줄을 건너뛰어도 안쪽 그림은 그대로
        let mut vm = Vm::lock();
        let draw = "sprite('b', {'####','#..#','#..#','####'}) spr('b', 18, 18, {scale = 3}) spr('b', 30, 8) \
                    poly({0,0,60,10,25,60},1,true) line(0,59,59,0)";
        vm.load(&format!("function draw() cls() {draw} end"), "t.lua").unwrap();
        vm.frame(0).unwrap();
        let full = vm.framebuffer().to_vec();
        vm.load(&format!("function draw() cls() clip(20, 21, 15, 9) {draw} clip() end"), "t.lua").unwrap();
        vm.frame(0).unwrap();
        for y in 0..60 {
            for x in 0..60 {
                let inside = (20..35).contains(&x) && (21..30).contains(&y);
                let want = if inside { (full[y * 50 + x / 8] >> (7 - x % 8)) & 1 } else { 0 };
                assert_eq!(vm.pixel(x, y), want, "{x},{y}");
            }
        }
    }

    #[test]
    fn rect_circle_line() {
        let mut vm = Vm::lock();
        vm.load("function draw() cls() rect(10,10,4,3,1,true) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert_eq!(black(&vm), 12);
        vm.load("function draw() cls() rect(10,10,4,3) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert_eq!(black(&vm), 10); // 둘레만
        vm.load("function draw() cls() line(0,0,9,0) circ(100,100,5,1,true) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert!(vm.pixel(9, 0) == 1 && vm.pixel(100, 100) == 1 && vm.pixel(100, 106) == 0);
    }

    #[test]
    fn hangul_and_ascii_text() {
        let mut vm = Vm::lock();
        vm.load("function draw() cls() w = text(0,0,'A한글') end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        // 'A' 8 px + 한글 두 자 16 px 씩
        let ink = |x0: usize, x1: usize| {
            (0..16).flat_map(|y| (x0..x1).map(move |x| (x, y))).any(|(x, y)| vm.pixel(x, y) == 1)
        };
        assert!(ink(0, 8) && ink(8, 24) && ink(24, 40));
        assert!(!ink(40, 80));
        let mut vm2 = vm;
        vm2.load("log(text_width('A한글'))", "t.lua").unwrap();
        assert_eq!(vm2.drain_log(), vec!["40 16"]); // 폭 · 높이
    }

    #[test]
    fn sprites_flip_and_transparency() {
        let mut vm = Vm::lock();
        let src = r##"
            sprite("p", { "#.", "o#" })
            function draw() cls(1) spr("p", 0, 0) spr("p", 10, 0, {flip=true}) spr("p", 20, 0, {scale=2}) end
        "##;
        vm.load(src, "t.lua").unwrap();
        vm.frame(0).unwrap();
        // 바탕이 검정: '.' 투명은 검정 그대로, 'o' 는 흰색
        assert_eq!((vm.pixel(0, 0), vm.pixel(1, 0), vm.pixel(0, 1), vm.pixel(1, 1)), (1, 1, 0, 1));
        assert_eq!((vm.pixel(10, 1), vm.pixel(11, 1)), (1, 0)); // 좌우 뒤집힘
        assert_eq!((vm.pixel(20, 2), vm.pixel(21, 3)), (0, 0)); // 2배: 'o' 가 2x2
    }

    /// sprite(name, [[ 줄들 ]]): 글 하나로도 정의 (줄 앞뒤 빈칸 · 빈 줄 무시), 크기를 돌려준다.
    #[test]
    fn sprite_from_one_string() {
        let mut vm = Vm::lock();
        let src = r####"
            local w, h = sprite("p", [[
              #.
              o#
            ]])
            log("%d %d", w, h)
            log("%d %d", sprite("t", { "###", "###" }))
            function draw() cls(1) spr("p", 0, 0) end
        "####;
        vm.load(src, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["2 2", "3 2"]);
        vm.frame(0).unwrap();
        assert_eq!((vm.pixel(0, 0), vm.pixel(1, 0), vm.pixel(0, 1), vm.pixel(1, 1)), (1, 1, 0, 1));
        let e = vm.load("sprite('x', [[\n##\n#\n]])", "t.lua").unwrap_err();
        assert!(e.contains("row 2 has 1 chars"), "{e}");
    }

    /// poly: 두 점 형식 · 채움 (픽셀 중심) · 테두리 · 화면 밖 자르기.
    #[test]
    fn poly_fill_and_outline() {
        let mut vm = Vm::lock();
        let src = r####"
            function draw()
              cls()
              poly({ 10, 10, 20, 10, 20, 15, 10, 15 }, 1, true)        -- 10..19 × 10..14 (끝점 중심 규칙)
              poly({ { 30, 10 }, { 40, 10 }, { 40, 20 } }, 1)          -- 테두리만
              poly({ -50, 290, 450, 290, 450, 400, -50, 400 }, 1, true) -- 아래 10 줄, 넘친 것은 자름
            end
        "####;
        vm.load(src, "t.lua").unwrap();
        vm.frame(0).unwrap();
        let count = |x0: usize, y0: usize, x1: usize, y1: usize| {
            (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| vm.pixel(x, y) == 1).count()
        };
        assert_eq!(count(0, 0, 30, 30), 10 * 5);
        assert_eq!((vm.pixel(9, 10), vm.pixel(10, 10), vm.pixel(19, 14), vm.pixel(20, 14)), (0, 1, 1, 0));
        assert_eq!((vm.pixel(35, 10), vm.pixel(40, 15), vm.pixel(36, 14)), (1, 1, 0));
        assert_eq!(count(0, 280, 400, 300), 400 * 10);
        let e = vm.load("function draw() poly({1, 2, 3}) end", "t.lua").and_then(|_| vm.frame(0)).unwrap_err();
        assert!(e.contains("x, y pairs"), "{e}");
    }

    /// 한도: 256 개 · 128 KB. 128×128 (한 점 3 비트 = 6 KB) 은 21 개까지, 그다음은 no room.
    #[test]
    fn sprite_pool_limits() {
        let mut vm = Vm::lock();
        let src = r####"
            local big = {}
            for i = 1, 128 do big[i] = string.rep("#", 128) end
            local n = 0
            while n < 30 and pcall(sprite, "b" .. n, big) do n = n + 1 end
            log("%d", n)
        "####;
        vm.load(src, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["21"]);
        let src = r####"
            local n = 0
            while n < 300 and pcall(sprite, "s" .. n, { "##", "##" }) do n = n + 1 end
            log("%d", n)
        "####;
        vm.load(src, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["256"]);
    }

    /// 화면 한 장 (400×300) 까지 스프라이트로. 그보다 크면 오류.
    #[test]
    fn sprite_full_screen() {
        let mut vm = Vm::lock();
        let src = r####"
            local rows = {}
            for y = 1, 300 do rows[y] = string.rep(y % 2 == 0 and "#" or "o", 400) end
            log("%d %d", sprite("bg", rows))
            log("%s", tostring(pcall(sprite, "w", { string.rep("#", 401) })))
            log("%s", tostring(pcall(sprite, "h", (function() local t = {} for i = 1, 301 do t[i] = "#" end return t end)())))
            function draw() cls(0) spr("bg", 0, 0) end
        "####;
        vm.load(src, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["400 300", "false", "false"]);
        vm.frame(0).unwrap();
        assert_eq!((vm.pixel(0, 0), vm.pixel(399, 1), vm.pixel(200, 299)), (0, 1, 1));
    }

    // ── net (docs/15-net.md) ── 상대는 내가 보낸 버튼 메시지를 되돌려 주는 것으로 흉내 낸다 (같은 계산을 한 셈)

    fn net_cfg(mode: u8) -> NetCfg {
        NetCfg { mode, me: 1, delay: 1, seed: 77, data: b"hello".to_vec(), peer: "AB".into() }
    }
    /// n 프레임. 되돌리기 전에 `f` 가 메시지를 고친다.
    fn net_run(vm: &mut Vm, n: u32, f: impl Fn(&mut Vec<u8>)) -> NetStep {
        let mut last = NetStep::Off;
        for i in 0..n {
            last = vm.net_step(1, i);
            for mut m in vm.net_take_out() {
                if m[0] == 1 {
                    f(&mut m);
                    vm.net_recv(&m);
                }
            }
            if last == NetStep::Ready {
                vm.net_frame().unwrap();
            }
        }
        last
    }

    #[test]
    fn net_start_is_a_request_and_single_player_has_one_player() {
        let mut vm = Vm::lock();
        vm.load(
            "function update() log('%s %s %d %s', tostring(btn('up')), tostring(btn('up', 2)), net.me(), tostring(net.on()))
             net.start{ data = 'x=1' } end",
            "t.lua",
        )
        .unwrap();
        vm.frame(1).unwrap();
        assert_eq!(vm.drain_log(), ["true false 1 false"]);
        assert_eq!(vm.net_request(), Some((NET_INPUT, b"x=1".to_vec())));
        assert_eq!(vm.net_request(), None);
        assert!(vm.load("btn('up', 3)", "t.lua").unwrap_err().contains("player: 1 or 2"));
    }

    #[test]
    fn net_lockstep_hides_device_inputs_and_keeps_the_save_file() {
        let mut vm = Vm::lock();
        vm.set_clock(1000);
        vm.set_save(Some(b"return { best = 7 }".to_vec()));
        vm.net_begin(&net_cfg(NET_INPUT)).unwrap();
        vm.set_touch(Some((10, 10)));
        vm.set_tilt(0.5, 0.0);
        vm.load(
            "function update()
               if frame() == 2 then
                 save.set('best', 1)
                 log('%s %s %s %d %s', tostring(touch()), tostring(date()), net.data(), tilt() * 1000 // 1, tostring(save.get('best')))
                 log('%s %s', tostring(btn('up', 1)), tostring(btn('down', 2)))
               end
               if frame() == 40 then net.stop('bye') log('%s', tostring(net.on())) end
             end",
            "t.lua",
        )
        .unwrap();
        let end = net_run(&mut vm, 60, |m| m[3] = 2); // 상대는 아래를 누른다
        assert_eq!(end, NetStep::Ended);
        assert_eq!(vm.drain_log(), ["nil nil hello 0 1", "true true", "true"]);
        assert_eq!(vm.net_stat().ended, NET_END_STOP);
        vm.net_end();
        vm.flush_save();
        // 다시 1인용: 저장이 그대로고 net.stop 의 글을 한 번만 받는다
        let one = "log('%s %s %s', tostring(save.get('best')), tostring(net.data()), tostring(net.on()))";
        vm.load(one, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), ["7 bye false"]);
        assert!(vm.take_save().is_none(), "2인용의 저장이 파일로 가면 안 된다");
        vm.load(one, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), ["7 nil false"]);
        vm.set_touch(None);
        vm.set_tilt(0.0, 0.0);
    }

    #[test]
    fn net_same_seed_same_random_and_draw_does_not_move_it() {
        let mut vm = Vm::lock();
        let mut run = |draw: &str| {
            vm.net_begin(&net_cfg(NET_INPUT)).unwrap();
            let src = format!("function update() if frame() == 5 then log('%d %d', rnd(1000000), math.random(1000000)) end end function draw() {draw} end");
            vm.load(&src, "t.lua").unwrap();
            net_run(&mut vm, 12, |_| {});
            vm.net_quit(NET_END_LEFT);
            vm.net_end();
            vm.drain_log()
        };
        let a = run("");
        assert_eq!(a.len(), 1);
        assert_eq!(a, run("rnd() math.random(5)"));
    }

    #[test]
    fn net_desync_resyncs_from_net_save_or_ends() {
        let mut vm = Vm::lock();
        let game = "x = 0 function update() x = x + 1 net.check(x) end";
        for (more, ended, resyncs) in
            [("function net_save() return tostring(x) end function net_load(s) x = tonumber(s) end", 0, 1), ("", NET_END_DESYNC, 0)]
        {
            vm.net_begin(&net_cfg(NET_INPUT)).unwrap();
            vm.load(&format!("{game} {more}"), "t.lua").unwrap();
            net_run(&mut vm, 60, |m| {
                if m[1] == 20 {
                    m[4] ^= 1; // 한 번 다른 검사 값
                }
            });
            let st = vm.net_stat();
            assert_eq!((st.ended, st.resyncs), (ended, resyncs), "{:?}", vm.drain_log());
            vm.net_quit(NET_END_LEFT);
            vm.net_end();
        }
    }

    #[test]
    fn net_waits_then_gives_up_and_pause_stops_the_clock() {
        let mut vm = Vm::lock();
        vm.net_begin(&net_cfg(NET_INPUT)).unwrap();
        vm.load("function update() end", "t.lua").unwrap();
        net_run(&mut vm, 10, |_| {});
        assert_eq!(vm.net_step(0, 100), NetStep::Ready);
        vm.net_frame().unwrap();
        vm.net_take_out(); // 이번 버튼부터 상대에게 가지 않는다
        while vm.net_step(0, 100) == NetStep::Ready {
            vm.net_frame().unwrap();
        }
        assert_eq!(vm.net_step(0, 1100), NetStep::Wait);
        assert_eq!(vm.net_stat().wait_ms, 1000);
        vm.net_recv(&[4, 1]); // 상대가 멈췄다
        assert_eq!(vm.net_step(0, 60_000), NetStep::Wait);
        assert_eq!(vm.net_step(0, 90_000), NetStep::Wait);
        vm.net_recv(&[4, 0]);
        assert_eq!(vm.net_step(0, 90_000), NetStep::Wait);
        assert_eq!(vm.net_step(0, 95_001), NetStep::Ended);
        assert_eq!(vm.net_stat().ended, NET_END_LOST);
        vm.net_end();
    }

    #[test]
    fn net_bad_messages_end_the_link() {
        let mut vm = Vm::lock();
        for bad in [&[1u8, 9, 0, 0, 0, 0][..], &[1, 1], &[2, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF], &[3, 0, 0, 1]] {
            vm.net_begin(&net_cfg(NET_INPUT)).unwrap();
            vm.load("", "t.lua").unwrap();
            vm.net_recv(bad);
            assert_eq!(vm.net_stat().ended, NET_END_LOST, "{bad:?}");
            vm.net_end();
        }
        vm.net_recv(&[1, 0, 0, 0, 0, 0]); // 끝난 뒤에 와도 괜찮다
    }

    #[test]
    fn net_msg_mode_sends_and_receives_text() {
        let mut vm = Vm::lock();
        vm.net_begin(&net_cfg(NET_MSG)).unwrap();
        vm.load(
            "function init() log('%s', tostring(net.send('hi'))) end
             function update() local m = net.recv() if m then log('%s from %s', m, net.peer()) end end",
            "t.lua",
        )
        .unwrap();
        assert_eq!(vm.net_take_out(), [b"\x06hi".to_vec()]);
        vm.net_recv(b"\x06one");
        vm.net_recv(b"\x06two");
        for t in 0..3 {
            assert_eq!(vm.net_step(0, t), NetStep::Ready);
            vm.net_frame().unwrap();
        }
        assert_eq!(vm.drain_log(), ["true", "one from AB", "two from AB"]);
        vm.net_lost();
        assert_eq!(vm.net_step(0, 9), NetStep::Ended);
        vm.net_end();
    }

    #[test]
    fn buttons_btn_and_btnp() {
        let mut vm = Vm::lock();
        let src = "function update() log('%s %s', tostring(btn('a')), tostring(btnp('a'))) end";
        vm.load(src, "t.lua").unwrap();
        vm.drain_log();
        vm.frame(1 << 4).unwrap();
        vm.frame(1 << 4).unwrap();
        vm.frame(0).unwrap();
        assert_eq!(vm.drain_log(), vec!["true true", "true false", "false false"]);
    }

    #[test]
    fn errors_report_line_and_stop() {
        let mut vm = Vm::lock();
        let e = vm.load("function init()\n  nope()\nend", "main.lua").unwrap_err();
        assert!(e.contains("main.lua:2"), "{e}");
        assert!(!vm.running());
        assert!(vm.frame(0).is_err());
        let e = vm.load("x = = 1", "main.lua").unwrap_err();
        assert!(e.contains("main.lua:1"), "{e}");
        // 파일 · OS 라이브러리는 없다
        let e = vm.load("io.open('x')", "main.lua").unwrap_err();
        assert!(e.contains("io"), "{e}");
    }

    #[test]
    fn endless_loop_is_stopped() {
        let mut vm = Vm::lock();
        vm.load("function update() while true do end end", "t.lua").unwrap();
        let e = vm.frame(0).unwrap_err();
        assert!(e.contains("frame too long"), "{e}");
    }

    #[test]
    fn heap_limit_is_enforced() {
        let mut vm = Vm::lock();
        vm.set_heap_limit(128 * 1024);
        let e = vm.load("t = {} for i = 1, 1e6 do t[i] = i end", "t.lua").unwrap_err();
        assert!(e.contains("memory"), "{e}");
        vm.set_heap_limit(HEAP_LIMIT_DEFAULT);
        vm.load("x = 1", "t.lua").unwrap();
        assert!(vm.heap_used() > 0 && vm.heap_used() <= HEAP_LIMIT_DEFAULT);
    }

    #[test]
    fn gray_levels_fill_n_of_16() {
        let mut vm = Vm::lock();
        for n in [0, 1, 4, 8, 12, 16] {
            vm.load(&format!("function draw() cls(gray({n})) end"), "t.lua").unwrap();
            vm.frame(0).unwrap();
            // 화면 전체에서 정확히 n/16 이 검정 (400 x 300 은 4 의 배수)
            assert_eq!(black(&vm), SCREEN_W * SCREEN_H * n / 16, "gray({n})");
        }
        // 50% 는 4x4 안에 8 칸, 사각형도 같은 무늬 (화면 좌표에 고정)
        vm.load("function draw() cls() rect(0,0,8,8,gray(8),true) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert_eq!(black(&vm), 32);
        // 범위 밖은 오류
        assert!(vm.load("gray(17)", "t.lua").is_err());
    }

    #[test]
    fn sprite_gray_pattern_follows_sprite() {
        let mut vm = Vm::lock();
        let src = r##"
            sprite("g", { "++++", "++++", "++++", "++++" })
            sprite("q", { "::::", "::::", "::::", "::::" })
            function draw() cls() spr("g", 0, 0) spr("g", 101, 50) spr("q", 200, 0) end
        "##;
        vm.load(src, "t.lua").unwrap();
        vm.frame(0).unwrap();
        // 같은 스프라이트는 어디에 그려도 같은 무늬 (원점 기준)
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(vm.pixel(x, y), vm.pixel(101 + x, 50 + y));
            }
        }
        let count = |x0: usize| {
            (0..4).flat_map(|y| (x0..x0 + 4).map(move |x| (x, y))).filter(|&(x, y)| vm.pixel(x, y) == 1).count()
        };
        assert_eq!(count(0), 8); // 50%
        assert_eq!(count(200), 4); // 25%
    }

    #[test]
    fn fonts_switch_measure_and_wrap() {
        let mut vm = Vm::lock();
        let size = |vm: &mut Vm, code: &str| {
            vm.load(&format!("log('%d %d', text_width({code}))"), "t.lua").unwrap();
            vm.drain_log().pop().unwrap()
        };
        // default: 영문 8 · 한글 16, 줄 16
        assert_eq!(size(&mut vm, "'A한'"), "24 16");
        // Galmuri 는 비례 폭: 'i' 가 'W' 보다 좁다, 줄 높이 12 / 16
        let i9 = size(&mut vm, "'i', {font='galmuri9'}");
        let w9 = size(&mut vm, "'W', {font='galmuri9'}");
        assert!(
            i9.split(' ').next().unwrap().parse::<i32>().unwrap()
                < w9.split(' ').next().unwrap().parse::<i32>().unwrap()
        );
        assert!(i9.ends_with(" 12"), "{i9}");
        assert!(size(&mut vm, "'가', {font='galmuri11'}").ends_with(" 16"));
        // 배율 · 줄바꿈 (띄어쓰기에서)
        assert_eq!(size(&mut vm, "'AB', {scale=3}"), "48 48");
        assert_eq!(size(&mut vm, "'AAA BBB', {wrap=40}"), "24 32");
        assert_eq!(size(&mut vm, "'AAAAAAAA', {wrap=20}"), "16 64"); // 띄어쓰기 없으면 글자 단위
                                                                     // font() 는 바꾸고 이전 이름을 돌려준다, 불러오면 default 로
        vm.load("log(font('galmuri11')) log(font()) log(font_height())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["default", "galmuri11", "16"]);
        vm.load("log(font())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["default"]);
        assert!(vm.load("font('nope')", "t.lua").is_err());
        // default 에 없는 기호는 galmuri11 에서 빌린다 ('?' 폭 8 이 아니라 그 글자 폭)
        let x = size(&mut vm, "'×'");
        let x11 = size(&mut vm, "'×', {font='galmuri11'}");
        assert_eq!(x, x11);
        // ui.font: 대화창 · 메뉴 글꼴. 이전 이름을 돌려주고, 지금 글꼴은 건드리지 않는다
        vm.load("log(ui.font('default')) log(ui.font()) log(font())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["galmuri11", "default", "default"]);
        assert!(vm.load("ui.font('nope')", "t.lua").is_err());
        vm.load("log(ui.font())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["galmuri11"], "불러올 때마다 처음으로");
    }

    #[test]
    fn galmuri_draws_hangul_and_outline() {
        let mut vm = Vm::lock();
        vm.load("function draw() cls() text(10, 10, '한글', {font='galmuri11'}) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        let ink = black(&vm);
        assert!(ink > 20, "{ink}");
        // 테두리: 흰 바탕에 검정 테두리 + 흰 글자 → 검은 점이 늘고, 글자 자리는 흰색
        vm.load("function draw() cls() text(10, 10, '한글', {font='galmuri11', c=0, outline=1}) end", "t.lua").unwrap();
        vm.frame(0).unwrap();
        assert!(black(&vm) > ink);
        // 없는 글자는 '?' 로 (Galmuri 한국어 세트에 가나는 없다)
        vm.load("log(text_width('あ', {font='galmuri9'}) == text_width('?', {font='galmuri9'}))", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["true"]);
    }

    #[test]
    fn rnd_is_repeatable_after_load() {
        let mut vm = Vm::lock();
        let src = "log(rnd(1000)) log(rnd(1000))";
        vm.load(src, "t.lua").unwrap();
        let a = vm.drain_log();
        vm.load(src, "t.lua").unwrap();
        assert_eq!(a, vm.drain_log());
    }

    #[test]
    fn require_reads_host_files_once() {
        let mut vm = Vm::lock();
        let mut files = BTreeMap::new();
        files.insert("story.lua".to_string(), b"n = (n or 0) + 1 return { hero = 'ROBO' }".to_vec());
        files.insert("data/items.lua".to_string(), b"return 7".to_vec());
        files.insert("bad.lua".to_string(), b"error('oops')".to_vec());
        vm.set_files(files);
        vm.load(
            "local s = require('story') local s2 = require('story') log('%s %d %d %s', s.hero, n, require('data.items'), tostring(s == s2))",
            "main.lua",
        )
        .unwrap();
        assert_eq!(vm.drain_log(), vec!["ROBO 1 7 true"]);
        for (src, want) in [
            ("require('nope')", "module 'nope' not found (nope.lua)"),
            ("require('../x')", "bad module name"),
            ("require('bad')", "bad.lua:1: oops"),
        ] {
            let e = vm.load(src, "main.lua").unwrap_err();
            assert!(e.contains(want), "{src}: {e}");
        }
        vm.set_files(BTreeMap::new());
    }

    #[test]
    fn save_roundtrip() {
        let mut vm = Vm::lock();
        vm.set_save(None);
        // 쓰기 · 읽기 (스냅숏: 나중에 표를 고쳐도 저장은 그대로), 기본값, 지우기
        vm.load(
            r#"
            local inv = { "key", "map", gold = 12, pos = { x = 3, y = -4.5 } }
            save.set("best", 120)
            save.set("name", "기어 \"1\"\n")
            save.set("inv", inv)
            inv.gold = 99
            save.set("tmp", true) save.set("tmp", nil)
            local g = save.get("inv")
            log("%d %s %d %s %s %s %s", save.get("best"), save.get("name"), g.gold, g[2], tostring(g.pos.y),
                tostring(save.get("tmp")), save.get("none", "dflt"))
            log(table.concat(save.keys(), ","))
            "#,
            "main.lua",
        )
        .unwrap();
        assert_eq!(vm.drain_log(), vec!["120 기어 \"1\"\n 12 map -4.5 nil dflt", "best,inv,name"]);
        let file = String::from_utf8(vm.take_save().expect("written after init")).unwrap();
        assert!(file.contains("  best = 120,\n"), "{file}");
        assert!(file.contains(r#"inv = {[1] = "key", [2] = "map", gold = 12, pos = {x = 3, y = -4.5}},"#), "{file}");
        assert!(file.contains(r#"name = "기어 \"1\"\n","#), "{file}");
        assert_eq!(vm.take_save(), None, "only once");

        // 다시 불러오면 파일에서 읽는다 (정수 · 실수 · 배열 꼴 · 큰 정수 · 아무 열쇠)
        vm.load(
            r#"log("%d %s", save.get("best"), save.get("inv").pos.x)
               save.set("arr", {1, 2.0, math.mininteger}) save.set("odd key", 1)"#,
            "main.lua",
        )
        .unwrap();
        assert_eq!(vm.drain_log(), vec!["120 3"]);
        let file = String::from_utf8(vm.take_save().unwrap()).unwrap();
        assert!(file.contains("arr = {1, 2.0, (-9223372036854775807-1)},"), "{file}");
        assert!(file.contains(r#"["odd key"] = 1,"#), "{file}");
        vm.load(
            r#"local a = save.get("arr") log("%s %s", math.type(a[2]), tostring(a[3] == math.mininteger))"#,
            "main.lua",
        )
        .unwrap();
        assert_eq!(vm.drain_log(), vec!["float true"]);

        // 쓰기 간격: 매 프레임 set 해도 30 프레임에 한 번
        vm.load("function update() save.set('f', frame()) end", "main.lua").unwrap();
        let mut writes = 0;
        for _ in 0..90 {
            vm.frame(0).unwrap();
            writes += vm.take_save().is_some() as u32;
        }
        assert_eq!(writes, 3);
        // 닫을 때 남은 것
        vm.load("", "main.lua").unwrap();
        let file = String::from_utf8(vm.take_save().unwrap()).unwrap();
        assert!(file.contains("f = 90,"), "{file}");

        // 안 되는 값은 그 줄에서 오류
        for (src, want) in [
            ("save.set('f', print)", "save.set('f'): can't save a function"),
            ("local t = {} t.me = t save.set('t', t)", "too deep"),
            ("save.set('n', 0/0)", "inf or nan"),
            ("save.set('k', {[1.5] = 1})", "keys must be strings or integers"),
            ("save.set('', 1)", "key must be"),
            ("save.set('big', string.rep('x', 20000))", "too big"),
        ] {
            let e = vm.load(src, "main.lua").unwrap_err();
            assert!(e.contains(want), "{src}: {e}");
        }

        // 깨진 파일 · 위험한 파일은 빈 저장으로 (파일을 덮어쓰지 않는다)
        for bad in ["return {", "os.exit() return {}", "return { [1] = 2 }", "while true do end"] {
            vm.set_save(Some(bad.as_bytes().to_vec()));
            vm.load("log(tostring(save.get('best')))", "main.lua").unwrap();
            let log = vm.drain_log();
            assert!(log.iter().any(|l| l.starts_with("save.m42: ")), "{bad}: {log:?}");
            assert_eq!(log.last().map(String::as_str), Some("nil"), "{bad}");
            vm.load("", "main.lua").unwrap();
            assert_eq!(vm.take_save(), None, "{bad}");
        }
        vm.set_save(None);
    }

    const A: u8 = 1 << 4;
    const B: u8 = 1 << 5;
    const DOWN: u8 = 1 << 1;

    #[test]
    fn map_draw_and_collide() {
        let mut vm = Vm::lock();
        vm.set_save(None);
        vm.load(
            r#####"
            sprite("wall", {"####", "####", "####", "####"})
            room = map.new({
              "WWWWW",
              "W..~W",
              "W.o.W",
              "WWWWW",
            }, { W = { spr = "wall", solid = true }, ["~"] = { fill = 1 }, o = {} }, { tile = 4 })
            log("%s %d %d %d", tostring(room), room.w, room.h, room.tile)
            log("%s %s %s %s", room:get(0, 0), room:get(3, 1), tostring(room:get(9, 9)), tostring(room:solid(9, 9)))
            log("%s %s %s", tostring(room:solid(0, 0)), tostring(room:solid(1, 1)), tostring(room:solid(3, 1)))
            -- 픽셀 상자: (4,4) 4x4 는 빈 칸, (3,4) 은 벽에 걸침
            log("%s %s", tostring(room:hit(4, 4, 4, 4)), tostring(room:hit(3, 4, 4, 4)))
            log("%d %d", room:cell(9, 13))
            local fx, fy = room:find("o")
            log("%d %d %d %s", fx, fy, #room:all("W"), tostring(room:find("Z")))
            room:set(1, 1, "W")
            log(tostring(room:solid(1, 1)))
            open = map.new({ "..", ".." }, {}, { solid_edges = false })
            log(tostring(open:solid(-1, 0)))
            function draw() cls(0) room:draw(100, 50) end
            "#####,
            "main.lua",
        )
        .unwrap();
        assert_eq!(
            vm.drain_log(),
            vec![
                "map 5x4 (tile 4) 5 4 4",
                "W ~ nil true",
                "true false false",
                "false true",
                "2 3",
                "2 2 14 nil",
                "true",
                "false",
            ]
        );
        vm.frame(0).unwrap();
        assert_eq!(vm.pixel(100, 50), 1, "wall sprite");
        assert_eq!(vm.pixel(112, 54), 1, "~ fill");
        assert_eq!(vm.pixel(108, 58), 0, "o is empty");
        assert_eq!(vm.pixel(104, 54), 1, "set to W");
        for (src, want) in [
            ("map.new({'ab', 'a'}, {a = {}, b = {}})", "row 2 must be a string of 2"),
            ("map.new({'aX'}, {a = {}})", "no legend for 'X'"),
            ("map.new({'a'}, {a = {spr = 'none'}})", "no sprite 'none'"),
            ("map.new({'가'}, {})", "only ASCII"),
            ("map.new({'a'}, {ab = {}})", "one ASCII character"),
            ("map.new({'a'}, {a = {}}):set(5, 0, 'a')", "outside"),
        ] {
            let e = vm.load(src, "main.lua").unwrap_err();
            assert!(e.contains(want), "{src}: {e}");
        }
    }

    /// 16비트 모노 PCM WAV.
    fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let mut w = Vec::new();
        let data = samples.len() as u32 * 2;
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&(36 + data).to_le_bytes());
        w.extend_from_slice(b"WAVEfmt ");
        w.extend_from_slice(&16u32.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&1u16.to_le_bytes());
        w.extend_from_slice(&rate.to_le_bytes());
        w.extend_from_slice(&(rate * 2).to_le_bytes());
        w.extend_from_slice(&2u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.extend_from_slice(b"data");
        w.extend_from_slice(&data.to_le_bytes());
        for s in samples {
            w.extend_from_slice(&s.to_le_bytes());
        }
        w
    }

    /// 부호가 바뀐 횟수 (주파수 확인용).
    fn crossings(a: &[i16]) -> usize {
        a.windows(2).filter(|w| (w[0] >= 0) != (w[1] >= 0)).count()
    }

    #[test]
    fn instruments_note_on_off() {
        let mut vm = Vm::lock();
        let mut buf = vec![0i16; SND_RATE as usize / 10]; // 0.1 초
        let lg = |vm: &mut Vm, code: &str| {
            vm.load(code, "t.lua").unwrap();
            vm.drain_log()
        };
        let loud = |b: &[i16]| b.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        // 악기 목록 · 파트 (10 = 드럼) · 이름 또는 MIDI 악기 번호
        assert_eq!(
            lg(&mut vm, "local t = snd.insts() log(#t, t[1], t[#t]) log(snd.inst(1, 'bell')) log(snd.inst(1)) log(snd.inst(10))"),
            vec!["12 piano drums", "piano", "bell", "drums"]
        );
        assert_eq!(lg(&mut vm, "snd.inst(1, 41) log(snd.inst(2, 0)) log(snd.inst(1))"), vec!["piano", "strings"]);
        // 누르는 동안 울리고 (organ: S = 255), 떼면 R 뒤 조용. A4 = 440 Hz
        lg(&mut vm, "snd.inst(1, 'organ') snd.note_on(1, 69, 1) log(snd.busy('notes'))");
        for _ in 0..3 {
            vm.audio(&mut buf);
        }
        let c = crossings(&buf);
        assert!((86..=90).contains(&c), "A4 crossings {c}");
        assert!(loud(&buf) > 1000);
        lg(&mut vm, "snd.note_off(1, 'A4')");
        vm.audio(&mut buf);
        vm.audio(&mut buf);
        assert_eq!(loud(&buf), 0, "released");
        assert_eq!(lg(&mut vm, "log(snd.busy('notes'), snd.busy())"), vec!["false false"]);
        // 피아노 (S = 0) 는 누르고 있어도 D 뒤에 사라진다
        lg(&mut vm, "snd.inst(1, 'piano') snd.note_on(1, 'C4')");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 500);
        for _ in 0..20 {
            vm.audio(&mut buf); // D 1.5 초 (지수 감쇠라 -54 dB 까지 약 1.9 초)
        }
        assert_eq!(loud(&buf), 0, "piano decayed");
        // 화음: 여덟보다 많이 눌러도 된다 (오래된 것을 끊음), snd.stop('notes')
        lg(&mut vm, "snd.inst(2, 'strings') for k = 60, 70 do snd.note_on(2, k, 0.5) end");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 0);
        assert_eq!(lg(&mut vm, "snd.stop('notes') log(snd.busy('notes'))"), vec!["false"]);
        // 드럼 (파트 10): 북 · 스네어 · 심벌이 소리 난다
        lg(&mut vm, "snd.note_on(10, 36) snd.note_on(10, 38) snd.note_on(10, 42)");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 1000, "drums");
        // snd.play · snd.tone 에도 악기
        lg(&mut vm, "snd.stop() snd.play('C5 E5', {inst = 'bell', len = 100})");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 500, "play with inst");
        lg(&mut vm, "snd.stop() snd.play('C2 D2', {inst = 'drums', len = 100})");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 500, "play drums by note name");
        lg(&mut vm, "snd.stop() snd.tone(440, 100, {inst = 'flute'})");
        vm.audio(&mut buf);
        assert!(loud(&buf) > 500, "tone with inst");
        // 잘못 쓰면
        assert!(vm.load("snd.inst(1, 'kazoo')", "t.lua").unwrap_err().contains("no instrument 'kazoo'"));
        assert!(vm.load("snd.note_on(17, 60)", "t.lua").unwrap_err().contains("part must be"));
        assert!(vm.load("snd.note_on(1, 200)", "t.lua").unwrap_err().contains("0 ~ 127"));
        assert!(vm.load("snd.note_on(1, 'H4')", "t.lua").unwrap_err().contains("bad note"));
        vm.load("snd.stop()", "t.lua").unwrap();
    }

    /// 시험용 작은 MIDI 파일 (형식 1, ppq 96): 0 번 트랙 = 템포 120 bpm, 1 번 트랙 = 오르간 (GM 19) A4 반 박 둘.
    /// 두 번째 음은 running status (상태 바이트 없이) 와 세기 0 note_on 으로 뗀다.
    fn tiny_midi() -> Vec<u8> {
        let trk = |ev: &[u8]| {
            let mut v = b"MTrk".to_vec();
            v.extend((ev.len() as u32).to_be_bytes());
            v.extend(ev);
            v
        };
        let mut f = b"MThd\0\0\0\x06\0\x01\0\x02\0\x60".to_vec();
        f.extend(trk(&[0, 0xFF, 0x51, 3, 0x07, 0xA1, 0x20, 0, 0xFF, 0x2F, 0]));
        f.extend(trk(&[
            0, 0xC0, 19, // 오르간
            0, 0x90, 69, 100, // A4 켬
            48, 0x80, 69, 0, // 반 박 뒤 끔
            0, 0x90, 69, 100, // 다시 켬
            48, 69, 0, // running status: 세기 0 = 끔
            0, 0xFF, 0x2F, 0,
        ]));
        f
    }

    #[test]
    fn midi_file_play() {
        let mut vm = Vm::lock();
        let mut buf = vec![0i16; SND_RATE as usize / 10]; // 0.1 초
        let loud = |b: &[i16]| b.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        let mut bad = tiny_midi();
        bad[9] = 2; // 형식 2
        vm.set_files(BTreeMap::from([
            ("a.mid".to_string(), tiny_midi()),
            ("f2.mid".to_string(), bad),
            ("x.mid".to_string(), b"RIFF....".to_vec()),
        ]));
        // load 는 소리를 처음으로 돌리니 한 번만: 프레임마다 다음 단계
        vm.load(
            r#"
            local steps = {
              function() log(snd.midi('a.mid')) log(snd.busy('midi'), snd.busy()) end,
              function() log(snd.inst(1)) log(string.format('%.1f', snd.midi_time())) end,
              function() log(snd.busy('midi'), snd.midi_time()) end,
              function() snd.midi('a.mid', { tempo = 2 }) end,
              function() log(snd.busy('midi')) end,
              function() snd.midi('a.mid', { loop = true, vol = 0.5 }) end,
              function() log(snd.busy('midi')) snd.stop('midi') end,
              function()
                log(snd.busy())
                log(snd.midi('none.mid')) log(snd.midi('x.mid')) log(snd.midi('f2.mid'))
                snd.midi('a.mid', { tempo = 9 })
              end,
            }
            local n = 0
            function update() n = n + 1 steps[n]() end
            "#,
            "t.lua",
        )
        .unwrap();
        let step = |vm: &mut Vm| {
            let r = vm.frame(0);
            (r, vm.drain_log())
        };
        // 길이 (템포 120, 반 박 둘 = 0.5 초) 를 돌려주고 바로 울린다. A4 = 440 Hz, 프로그램 19 = 오르간
        assert_eq!(step(&mut vm).1, vec!["true 0.5", "true true"]);
        vm.audio(&mut buf);
        let c = crossings(&buf);
        assert!((86..=90).contains(&c), "A4 crossings {c}");
        assert!(loud(&buf) > 1000);
        assert_eq!(step(&mut vm).1, vec!["organ", "0.1"]);
        // 끝나면 (0.5 초 + R) 조용 · busy 아님 · midi_time nil
        for _ in 0..8 {
            vm.audio(&mut buf);
        }
        assert_eq!(loud(&buf), 0, "song ended");
        assert_eq!(step(&mut vm).1, vec!["false nil"]);
        // 빠르기 2 배 = 0.25 초에 끝
        step(&mut vm).0.unwrap();
        for _ in 0..3 {
            vm.audio(&mut buf);
        }
        assert_eq!(step(&mut vm).1, vec!["false"], "tempo 2");
        // 반복: 1 초 뒤에도 울리고, snd.stop('midi') 로 멈춤
        step(&mut vm).0.unwrap();
        for _ in 0..10 {
            vm.audio(&mut buf);
        }
        assert!(loud(&buf) > 0, "loop");
        assert_eq!(step(&mut vm).1, vec!["true"], "loop");
        vm.audio(&mut buf);
        vm.audio(&mut buf);
        assert_eq!(loud(&buf), 0, "stopped");
        // 못 여는 파일은 false, 까닭. 빠르기가 범위 밖이면 오류
        let (r, log) = step(&mut vm);
        assert_eq!(log[..4], ["false", "false no file", "false not a MIDI file", "false only MIDI format 0 or 1"]);
        assert!(r.is_err() || log[4].contains("tempo must be"), "{r:?} {log:?}");
        assert!(log.last().unwrap().contains("tempo must be"));
        vm.set_files(BTreeMap::new());
        vm.load("snd.stop()", "t.lua").unwrap();
    }

    #[test]
    fn sound_tone_play_voice() {
        let mut vm = Vm::lock();
        let mut buf = vec![0i16; SND_RATE as usize / 10]; // 0.1 초
        let lg = |vm: &mut Vm, code: &str| {
            vm.load(code, "t.lua").unwrap();
            vm.drain_log()
        };
        // 조용할 때는 0
        lg(&mut vm, "");
        vm.audio(&mut buf);
        assert!(buf.iter().all(|&s| s == 0));
        // 440 Hz 네모파 100 ms: 0.1 초에 약 88 번 부호가 바뀐다, 끝나면 조용
        assert_eq!(lg(&mut vm, "log(snd.tone(440, 100)) log(snd.busy()) log(snd.rate)"), vec!["1", "true", "16000"]);
        vm.audio(&mut buf);
        let c = crossings(&buf);
        assert!((84..=92).contains(&c), "440 Hz crossings {c}");
        assert!(buf.iter().any(|&s| s > 2000));
        vm.audio(&mut buf);
        assert!(buf.iter().all(|&s| s == 0), "tone ended");
        vm.load("log(snd.busy())", "t.lua").unwrap();
        // 채널 고르기: 빈 채널 차례로, ch 지정
        assert_eq!(
            lg(&mut vm, "log(snd.tone(100, 500)) log(snd.tone(200, 500)) log(snd.tone(300, 500, {ch = 4}))"),
            vec!["1", "2", "4"]
        );
        // 음표: A4 = 440, A5 = 880 (옥타브는 앞 음표를 따른다), 쉼표
        lg(&mut vm, "snd.play('A5:100 - A', {len = 100})");
        vm.audio(&mut buf);
        let c = crossings(&buf);
        assert!((170..=182).contains(&c), "A5 crossings {c}");
        vm.audio(&mut buf);
        assert!(buf.iter().all(|&s| s == 0), "rest");
        vm.audio(&mut buf);
        assert!(crossings(&buf) > 150, "A (octave 5 kept)");
        // 되풀이 · 멈춤 · 소리 크기
        lg(&mut vm, "snd.play('C4 E4', {loop = true, len = 20})");
        for _ in 0..5 {
            vm.audio(&mut buf);
        }
        assert!(buf.iter().any(|&s| s != 0), "loop keeps playing");
        assert_eq!(lg(&mut vm, "snd.play('C4', {loop = true}) snd.stop() log(snd.busy())"), vec!["false"]);
        lg(&mut vm, "snd.volume(0) snd.tone(440, 100)");
        vm.audio(&mut buf);
        assert!(buf.iter().all(|&s| s == 0), "volume 0");
        // 잘못 쓰면 알기 쉬운 오류
        let e = vm.load("snd.play('C4 H9')", "t.lua").unwrap_err();
        assert!(e.contains("bad note 'H9'"), "{e}");
        assert!(vm.load("snd.tone(440, 100, {wave = 'organ'})", "t.lua").unwrap_err().contains("wave must be"));
        assert!(vm.load("snd.stop(9)", "t.lua").unwrap_err().contains("channel must be"));

        // 음성: 8 kHz WAV 를 16 kHz 로 (표본마다 두 번), 끝나면 조용. 없는 파일 · 깨진 파일은 false, 까닭
        let samples: Vec<i16> = (0..800).map(|i| if i % 2 == 0 { 8000 } else { -8000 }).collect();
        let mut files = BTreeMap::new();
        files.insert("v/a.wav".to_string(), wav(8000, &samples));
        files.insert("bad.wav".to_string(), b"hello".to_vec());
        vm.set_files(files);
        assert_eq!(
            lg(&mut vm, "log(snd.voice('v/a.wav')) log(snd.busy('voice')) log(snd.voice('none.wav')) log(select(2, snd.voice('bad.wav')))"),
            vec!["true", "true", "false no file", "not a WAV file"]
        );
        lg(&mut vm, "snd.voice('v/a.wav')");
        vm.audio(&mut buf); // 1600 샘플 = 원본 800 표본
        assert_eq!(&buf[..6], &[8000, 8000, -8000, -8000, 8000, 8000]);
        vm.audio(&mut buf);
        assert!(buf.iter().all(|&s| s == 0), "voice ended");
        vm.load("log(snd.busy('voice'))", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["false"]);
        vm.set_files(BTreeMap::new());
    }

    #[test]
    fn date_and_clock() {
        let mut vm = Vm::lock();
        vm.set_save(None);
        let show = "local d = date() log('%04d-%02d-%02d %02d:%02d:%02d w%d y%d', d.year, d.month, d.day, d.hour, d.min, d.sec, d.wday, d.yday)";
        vm.set_clock(1_709_251_199); // 2024-02-29 (목, 윤일) 23:59:59
        vm.load(show, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["2024-02-29 23:59:59 w5 y60"]);
        vm.set_clock(978_264_000); // 2000-12-31 (일) 12:00 — 윤년 마지막 날
        vm.load(show, "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["2000-12-31 12:00:00 w1 y366"]);
        // 프레임마다 1/fps 초씩 이어 센다: 27 프레임 = 1 초 (프레임 n 의 update 는 n-1 프레임 뒤)
        vm.set_fps(27);
        vm.set_clock(1_767_258_059); // 2026-01-01 (목) 09:00:59
        vm.load(&format!("function update() if frame() == 28 then {show} end end"), "t.lua").unwrap();
        for _ in 0..28 {
            vm.frame(0).unwrap();
        }
        assert_eq!(vm.drain_log(), vec!["2026-01-01 09:01:00 w5 y1"]);
    }

    #[test]
    fn vibrate_and_tilt() {
        let mut vm = Vm::lock();
        vm.set_fps(27);
        vm.load("log('%d %.1f', fps(), time())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["27 0.0"]);
        vm.set_save(None);
        vm.set_tilt(0.0, 0.0);
        vm.load(
            r#"
            function update()
              local f = frame()
              if f == 1 then vibrate(100) end           -- 27 fps: 37 ms 씩
              if f == 10 then vibrate({100, 100, 100}, 0.5) end
              if f == 20 then vibrate(2000) end
              if f == 22 then vibrate(0) end
              log("%d %s", f, tostring(vibrating()))
            end
            "#,
            "main.lua",
        )
        .unwrap();
        let mut on = Vec::new();
        for _ in 0..24 {
            vm.frame(0).unwrap();
            on.push(vm.vibe());
        }
        let ix = |v: &[u8]| v.iter().enumerate().filter(|(_, b)| **b > 0).map(|(i, _)| i + 1).collect::<Vec<_>>();
        // 다음 프레임 처음에 37 ms 씩 줄이므로 켠 칸은 ceil(ms / 37) 프레임: 100 ms = 1 ~ 3, 무늬 100 켬 · 100 끔 · 100 켬 (반 세기) = 10 ~ 12 · 16 ~ 18,
        // 2000 → 20 · 21 (22 에서 멈춤)
        assert_eq!(ix(&on), vec![1, 2, 3, 10, 11, 12, 16, 17, 18, 20, 21]);
        assert_eq!((on[0], on[9]), (255, 128));
        assert!(vm.drain_log().contains(&"2 true".to_string()));
        assert!(vm.load("vibrate({1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17})", "t.lua").is_err());

        vm.load("log('%.2f %.2f %.2f', tilt())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["0.00 0.00 1.00"]);
        vm.load("snd.tone(123.6, 40.2, { to = 200.5 })", "t.lua").expect("tone takes fractional hz · ms");
        vm.set_tilt(0.6, -0.8);
        vm.load("log('%.2f %.2f %.2f', tilt())", "t.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["0.60 -0.80 0.00"]);
        vm.set_tilt(0.0, 0.0);
    }

    #[test]
    fn touch_api_and_ui() {
        let mut vm = Vm::lock();
        vm.set_save(None);
        vm.load(
            r#"
            local function s(x, y) return x and (x .. "," .. y) or "-" end
            function update() log("%s %s %s", s(touch()), s(touchp()), s(touchr())) end
            "#,
            "main.lua",
        )
        .unwrap();
        for t in [None, Some((10, 20)), Some((15, 25)), None, Some((-5, 999))] {
            vm.set_touch(t);
            vm.frame(0).unwrap();
        }
        assert_eq!(
            vm.drain_log(),
            vec!["- - -", "10,20 10,20 -", "15,25 - -", "- - 15,25", "0,299 0,299 -"],
            "held · just touched · just released (last spot) · clamped to the screen"
        );

        // 대화창: 화면 어디든 톡 = A. 메뉴: 항목을 톡 = 그것을 고름 (그린 뒤부터)
        vm.load(
            r#"
            ui.run(function()
              ui.dialog(nil, {"one", "two"})
              log("dialog closed")
              log("menu %s", tostring(ui.menu({"a", "b", "c"}, { x = 10, y = 10 })))
              log("lh %d", font_height())
            end)
            "#,
            "main.lua",
        )
        .unwrap();
        for t in [None, Some((200, 100)), None, Some((5, 5)), None] {
            vm.set_touch(t);
            vm.frame(0).unwrap();
        }
        assert_eq!(vm.drain_log(), vec!["dialog closed"], "two taps close two pages");
        vm.set_touch(Some((1, 1))); // 메뉴 밖: 아무 일 없음
        vm.frame(0).unwrap();
        vm.set_touch(None);
        vm.frame(0).unwrap();
        assert!(vm.drain_log().is_empty());
        vm.load("log('%d', font_height())", "t.lua").unwrap();
        let lh: i32 = vm.drain_log()[0].parse().unwrap();
        vm.load(
            r#"ui.run(function() log("menu %s", tostring(ui.menu({"a", "b", "c"}, { x = 10, y = 10 }))) end)"#,
            "main.lua",
        )
        .unwrap();
        vm.set_touch(Some((30, 10 + 8 + lh + 2))); // 아직 안 그렸다: 무시
        vm.frame(0).unwrap();
        vm.set_touch(None);
        vm.frame(0).unwrap();
        vm.set_touch(Some((30, 10 + 8 + lh + 2))); // 둘째 줄
        vm.frame(0).unwrap();
        assert_eq!(vm.drain_log(), vec!["menu 2"]);
        vm.set_touch(None);
    }

    #[test]
    fn ui_dialog_page_callback() {
        let mut vm = Vm::lock();
        vm.load(
            "ui.dialog('a', {'one', 'two'}, { page = function(i, t) log('page %d %s', i, t) end })",
            "t.lua",
        )
        .unwrap();
        assert_eq!(vm.drain_log(), vec!["page 1 one"], "first page at once");
        vm.frame(0).unwrap();
        vm.frame(1 << 4).unwrap(); // A
        assert_eq!(vm.drain_log(), vec!["page 2 two"]);
        vm.frame(0).unwrap();
        vm.frame(1 << 4).unwrap(); // 닫기: 더 부르지 않는다
        assert!(vm.drain_log().is_empty());
        assert!(vm.load("ui.dialog(nil, 'x', { page = 3 })", "t.lua").is_err());
    }

    #[test]
    fn ui_dialog_menu_run() {
        let mut vm = Vm::lock();
        vm.set_save(None);
        // 띄우기 · 닫을 때 함수 · 그동안 update 쉼
        vm.load(
            r#"
            n = 0
            function update() n = n + 1 end
            ui.dialog("기어", {"첫 쪽", "둘째 쪽"}, function() log("done %d", n) end)
            "#,
            "main.lua",
        )
        .unwrap();
        vm.frame(0).unwrap();
        vm.frame(A).unwrap(); // 둘째 쪽
        vm.frame(0).unwrap();
        vm.frame(A).unwrap(); // 닫힘 → done (update 는 아직 0번)
        vm.frame(A).unwrap(); // 이제 update
        assert_eq!(vm.drain_log(), vec!["done 0"]);

        // 대화창이 화면 아래에 그려진다 (테두리), 열려 있지 않으면 없다
        vm.load("ui.dialog(nil, 'hi') function draw() cls(0) end", "main.lua").unwrap();
        vm.frame(0).unwrap();
        assert_eq!(vm.pixel(8, 299 - 8), 1, "dialog border");
        vm.frame(A).unwrap();
        vm.frame(0).unwrap();
        assert_eq!(vm.pixel(8, 299 - 8), 0, "closed");

        // ui.run: 차례대로, ask · menu 결과, wait, 그만두기(B)
        vm.load(
            r#"
            ui.run(function()
              ui.dialog("선배", "커피?")
              local i, item = ui.ask("선배", "몇 잔?", {"한 잔", "두 잔", "세 잔"})
              log("ask %s %s", i, item)
              ui.wait(3)
              log("menu %s", tostring(ui.menu({"a", "b"})))
              log("end %s", tostring(ui.busy()))
            end)
            log("started %s", tostring(ui.busy()))
            "#,
            "main.lua",
        )
        .unwrap();
        for b in [A, DOWN, 0, A, 0, 0, 0, B, 0] {
            vm.frame(b).unwrap();
        }
        assert_eq!(vm.drain_log(), vec!["started true", "ask 2 두 잔", "menu nil", "end true"]);
        vm.frame(0).unwrap();
        vm.load("log(tostring(ui.busy()))", "main.lua").unwrap();
        assert_eq!(vm.drain_log(), vec!["false"]);

        // 오류: 겹쳐 열기, 스크립트 안 오류 (줄 번호), 기다리지 않는 yield
        for (src, frames, want) in [
            ("ui.dialog(nil, 'a') ui.dialog(nil, 'b')", 0, "already open"),
            ("ui.wait(3)", 0, "only inside ui.run"),
            ("ui.run(function() ui.dialog(nil, 'x') error('boom') end)", 2, "main.lua:1: boom"),
            ("ui.run(function() coroutine.yield() end)", 0, "yielded without waiting"),
            ("ui.menu({})", 0, "must not be empty"),
        ] {
            let r = vm.load(src, "main.lua");
            let e = match r {
                Err(e) => e,
                Ok(()) => {
                    let mut e = String::new();
                    for _ in 0..frames {
                        if let Err(x) = vm.frame(A) {
                            e = x;
                            break;
                        }
                    }
                    e
                }
            };
            assert!(e.contains(want), "{src}: {e}");
        }
    }
}
