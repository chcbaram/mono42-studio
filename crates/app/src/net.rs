//! 시뮬레이터 두 개를 잇는다 (게임 `net`, docs/15-net.md).
//!
//! 런타임은 전역 상태라 한 프로세스에 하나뿐이다. 그래서 두 번째 사람은 **같은 실행 파일을 하나 더** 띄우고
//! 127.0.0.1 로 잇는다. 프레임 맞추기는 기기와 같은 C (`m42_net.c`) 가 하고, 여기는 메시지만 나른다.
//! BLE 처럼 늦게 · 고르지 않게 오는 것을 흉내 낸다 ([`Lag`]). BLE 연결은 잃은 것을 다시 보내므로 빠지는 대신
//! 그 메시지와 뒤의 것이 함께 늦는다.
//!
//! - `run DIR --link SPEC`: 창 없이 둘을 돌려 어긋나는지 본다 (SPEC = 두 번째 사람의 입력).
//! - Studio 창: 게임이 `net.start` 를 부르면 두 번째 창이 뜬다.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use mono42_runtime_sys as rt;
use serde::{Deserialize, Serialize};

use crate::cli::{self, Press};
use crate::project::Project;
use crate::shell::{self, Buttons};
use crate::sim::Sim;

/// 두 번째 프로세스에 비밀 값을 넘기는 환경 변수 (명령줄은 다른 사용자에게도 보인다).
const TOKEN_ENV: &str = "MONO42_PEER_TOKEN";
const JOIN_TIMEOUT: Duration = Duration::from_secs(20);
/// 두 번째 프로세스가 끝나기 전에 상대가 닫기를 기다리는 시간.
const LINGER: Duration = Duration::from_secs(5);
/// 메시지 하나 상한 (첫 묶음에 게임 파일이 모두 들어간다).
const FRAME_MAX: usize = 64 * 1024 * 1024;

/// 빠르기가 정해진 난수 (입력 · 늦음 흉내). 같은 씨앗이면 같은 결과.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
}

/// 켤 때마다 다른 값 (씨앗 · 비밀 값).
fn fresh() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    h.finish()
}

/// 무선 흉내: 받는 쪽에서 늦춘다.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Lag {
    /// 편도 ms
    pub ms: u32,
    /// 0 ~ 이만큼 더 (ms)
    pub jitter: u32,
    /// 이만큼 (%) 은 다시 보내느라 `STALL` 만큼 더 늦는다
    pub loss: u32,
}
/// 다시 보내기 한 번에 더 늦는 시간.
const STALL: Duration = Duration::from_millis(60);

// ── 줄 ──

fn write_frame(s: &mut TcpStream, d: &[u8]) -> std::io::Result<()> {
    let mut b = Vec::with_capacity(4 + d.len());
    b.extend((d.len() as u32).to_le_bytes());
    b.extend(d);
    s.write_all(&b)
}

fn read_frame(s: &mut TcpStream) -> std::io::Result<Vec<u8>> {
    let mut l = [0; 4];
    s.read_exact(&mut l)?;
    let n = u32::from_le_bytes(l) as usize;
    if n > FRAME_MAX {
        return Err(std::io::Error::other("message too long"));
    }
    let mut d = vec![0; n];
    s.read_exact(&mut d)?;
    Ok(d)
}

type Item = (Instant, Option<Vec<u8>>); // 줄 시각 · 메시지 (None = 끊김)

/// 상대와 이어진 줄. 버리면 내가 보낸 것까지 보내고 닫는다.
pub struct Wire {
    s: TcpStream,
    rx: Receiver<Item>,
    next: Option<Item>,
    lost: bool,
    /// 부모 쪽: 두 번째 프로세스
    child: Option<Child>,
    /// 내가 두 번째 프로세스다
    peer: bool,
}

impl Wire {
    fn new(s: TcpStream, lag: Lag, child: Option<Child>, peer: bool) -> std::io::Result<Self> {
        s.set_nodelay(true)?;
        s.set_read_timeout(None)?;
        let mut r = s.try_clone()?;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new().name("net-wire".into()).spawn(move || {
            let mut rng = Rng::new(fresh());
            let mut due = Instant::now();
            loop {
                let m = read_frame(&mut r).ok();
                let mut at = Instant::now() + Duration::from_millis(lag.ms as u64);
                if lag.jitter > 0 {
                    at += Duration::from_micros((rng.next() % (lag.jitter * 1000)) as u64);
                }
                if lag.loss > 0 && rng.next() % 100 < lag.loss {
                    at += STALL;
                }
                due = due.max(at); // 차례는 지킨다
                let end = m.is_none();
                let _ = tx.send((due, m)); // 받는 쪽이 끝났어도 상대가 닫을 때까지 읽는다 (Drop 의 까닭과 같다)
                if end {
                    return;
                }
            }
        })?;
        Ok(Self { s, rx, next: None, lost: false, child, peer })
    }

    /// 지금까지 온 것 (끊겼으면 `lost`).
    fn poll(&mut self) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        while !self.lost {
            if self.next.is_none() {
                self.next = self.rx.try_recv().ok();
            }
            if self.next.as_ref().is_none_or(|(at, _)| *at > Instant::now()) {
                break;
            }
            match self.next.take() {
                Some((_, Some(m))) => out.push(m),
                _ => self.lost = true,
            }
        }
        out
    }

    /// 다음 메시지가 올 때까지 (창 없이 돌릴 때). 길어도 `max`.
    fn wait(&mut self, max: Duration) {
        if self.lost {
            return std::thread::sleep(max);
        }
        if self.next.is_none() {
            match self.rx.recv_timeout(max) {
                Ok(i) => self.next = Some(i),
                Err(RecvTimeoutError::Timeout) => return,
                Err(RecvTimeoutError::Disconnected) => return std::thread::sleep(max),
            }
        }
        if let Some((at, _)) = &self.next {
            std::thread::sleep(at.saturating_duration_since(Instant::now()).min(max));
        }
    }

    fn send(&mut self, m: &[u8]) {
        if write_frame(&mut self.s, m).is_err() {
            self.lost = true;
        }
    }
}

impl Drop for Wire {
    fn drop(&mut self) {
        // 읽는 쪽까지 닫으면 상대가 아직 못 읽은 마지막 메시지가 사라질 수 있다
        let _ = self.s.shutdown(std::net::Shutdown::Write);
        if let Some(mut c) = self.child.take() {
            // 상대는 까닭을 보이고 스스로 닫는다. 좀비가 남지 않게 기다려 준다
            let _ = std::thread::Builder::new().name("net-reap".into()).spawn(move || c.wait());
        } else if self.peer && !self.lost {
            // 두 번째 프로세스는 곧 끝난다. 안 읽은 것이 있는 채로 끝나면 운영체제가 줄을 끊어 버려 (RST) 상대가 아직 못 읽은
            // 마지막 버튼까지 사라진다 → 상대가 닫을 때까지 읽어 준다
            let until = Instant::now() + LINGER;
            while let Ok((_, Some(_))) = self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {}
        }
    }
}

// ── 만나기 ──

/// 방 주인이 두 번째 프로세스에 주는 것: 연결 정보와 게임 전체 (편집기의 저장 안 한 내용도 같게).
#[derive(Serialize, Deserialize, Clone)]
pub struct Start {
    mode: u8,
    seed: u32,
    delay: u8,
    data: Vec<u8>,
    lag: Lag,
    title: String,
    entry: String,
    fps: u32,
    root: Option<PathBuf>,
    files: BTreeMap<String, Vec<u8>>,
}

impl Start {
    pub fn new(p: &Project, override_file: Option<(&str, &str)>, mode: u8, data: Vec<u8>, delay: u8, lag: Lag) -> Self {
        let b = cli::bundle(p, override_file);
        Self {
            mode,
            seed: fresh() as u32,
            delay,
            data,
            lag,
            title: p.cart.title.clone(),
            entry: b.entry,
            fps: b.fps,
            root: p.dir.clone(),
            files: b.files,
        }
    }

    fn cfg(&self, me: u8) -> rt::NetCfg {
        rt::NetCfg {
            mode: self.mode,
            me,
            delay: self.delay,
            seed: self.seed,
            data: self.data.clone(),
            peer: if me == 1 { "SIM 2" } else { "SIM 1" }.into(),
        }
    }

    /// 두 번째 쪽: 받은 게임을 이어진 채로 불러온다.
    fn load(&self, sim: &mut Sim, me: u8, wire: Wire) {
        sim.net_start(&self.cfg(me), wire);
        sim.set_sound_root(self.root.clone());
        sim.fps = self.fps;
        let src = self.files.get(&self.entry).map(|d| String::from_utf8_lossy(d).into_owned()).unwrap_or_default();
        sim.load_files(self.files.clone(), None, &src, &self.entry);
    }

    /// 방 주인 쪽. mode INPUT 은 처음부터 다시 불러오고, MSG 는 하던 게임에 연결만 더한다.
    pub fn host(&self, sim: &mut Sim, wire: Wire) {
        if self.mode == rt::NET_INPUT {
            self.load(sim, 1, wire);
        } else {
            sim.net_start(&self.cfg(1), wire);
            sim.net_loaded();
        }
    }
}

/// 두 번째 프로세스를 띄우고 붙을 때까지 (막힌다 — 창에서는 스레드로).
/// `args` 는 `peer PORT` 뒤에 붙일 것, `out` 이면 표준 출력을 받아 둔다.
pub fn spawn(start: &Start, args: &[String], out: bool) -> Result<Wire, String> {
    let l = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = l.local_addr().map_err(|e| e.to_string())?.port();
    let token = format!("{:016x}{:016x}", fresh(), fresh());
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .arg("peer")
        .arg(port.to_string())
        .args(args)
        .env(TOKEN_ENV, &token)
        .stdin(Stdio::null())
        .stdout(if out { Stdio::piped() } else { Stdio::null() })
        .spawn()
        .map_err(|e| format!("second simulator: {e}"))?;
    let mut join = || -> Result<TcpStream, String> {
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let until = Instant::now() + JOIN_TIMEOUT;
        while Instant::now() < until {
            match l.accept() {
                Ok((mut s, _)) => {
                    let _ = s.set_nonblocking(false);
                    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                    if read_frame(&mut s).is_ok_and(|t| t == token.as_bytes()) {
                        let json = serde_json::to_vec(start).map_err(|e| e.to_string())?;
                        write_frame(&mut s, &json).map_err(|e| e.to_string())?;
                        return Ok(s);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if let Ok(Some(st)) = child.try_wait() {
                        return Err(format!("second simulator ended ({st})"));
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("second simulator did not connect".into())
    };
    match join() {
        Ok(s) => Wire::new(s, start.lag, Some(child), false).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            Err(e)
        }
    }
}

fn join(port: u16) -> Result<(TcpStream, Start), String> {
    let token = std::env::var(TOKEN_ENV).map_err(|_| "started by MONO42 Studio only")?;
    let mut s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(JOIN_TIMEOUT));
    write_frame(&mut s, token.as_bytes()).map_err(|e| e.to_string())?;
    let d = read_frame(&mut s).map_err(|e| e.to_string())?;
    Ok((s, serde_json::from_slice(&d).map_err(|e| e.to_string())?))
}

// ── 시뮬레이터에 붙이기 ──

impl Sim {
    /// 온 것을 런타임에, 보낼 것을 줄에.
    pub fn net_pump(&mut self) {
        let Some(w) = &mut self.net else { return };
        for m in w.poll() {
            self.vm_net().net_recv(&m);
        }
        let out = self.vm_net().net_take_out();
        let Some(w) = &mut self.net else { return };
        for m in out {
            w.send(&m);
        }
        if w.lost {
            self.vm_net().net_lost();
        }
    }

    /// 연결된 채로 한 프레임. 상대를 기다리면 false.
    pub(crate) fn net_frame(&mut self, buttons: Buttons) -> bool {
        self.net_pump();
        let now = self.net_t0.elapsed().as_millis() as u32;
        let step = self.vm_net().net_step(buttons.0, now);
        self.net_pump(); // 내 버튼은 기다리지 않고 바로
        match step {
            rt::NetStep::Ready => {
                self.frame_now(buttons, true);
                self.net_pump();
                true
            }
            rt::NetStep::Wait => false,
            rt::NetStep::Ended | rt::NetStep::Off => {
                self.net_finish();
                false
            }
        }
    }

    /// 끝났다: 까닭을 남기고 줄을 놓는다. 다시 불러오는 것은 부른 쪽 (`net_ended`).
    fn net_finish(&mut self) {
        let st = self.vm().net_stat();
        self.note(format!("net: {} (frame {})", end_text(st.ended), st.frame), st.ended >= rt::NET_END_LOST);
        self.vm_net().net_end();
        self.net = None;
        self.net_ended = Some((st.mode, st.ended));
    }

    /// 내가 나간다 (다시 불러오기 · 프로젝트 바꾸기 · 끝내기).
    pub fn net_leave(&mut self) {
        if self.net.is_some() {
            self.vm_net().net_quit(rt::NET_END_LEFT);
            self.net_pump();
            self.net_finish();
            self.net_ended = None;
        }
    }

    /// 상태 줄에 보일 글.
    pub fn net_status(&self) -> Option<String> {
        self.net.as_ref()?;
        let s = self.vm().net_stat();
        let what = if s.peer_paused != 0 {
            "peer paused".to_string()
        } else if s.syncing != 0 {
            "syncing again".to_string()
        } else if s.wait_ms > 500 {
            format!("waiting for peer {:.1}s", s.wait_ms as f32 / 1000.0)
        } else {
            format!("late {}", s.late)
        };
        Some(format!("P{} LINKED · {what}", s.me))
    }
}

pub fn end_text(why: u8) -> &'static str {
    match why {
        rt::NET_END_STOP => "stopped by the game",
        rt::NET_END_LEFT => "peer left",
        rt::NET_END_LOST => "connection lost",
        rt::NET_END_DESYNC => "the two games no longer match",
        rt::NET_END_ERROR => "game error on one side",
        _ => "ended",
    }
}

// ── 창 없이 둘 (`run --link`) ──

/// 한 사람의 입력: `random[:씨앗]` 또는 `--press` 꼴.
pub enum Input {
    Press(Press),
    Random(Rng, Buttons, u32),
}

impl Input {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.split_once(':') {
            Some(("random", n)) => {
                Ok(Self::Random(Rng::new(n.parse().map_err(|_| "bad random seed")?), Buttons::default(), 0))
            }
            _ if s == "random" => Ok(Self::Random(Rng::new(fresh()), Buttons::default(), 0)),
            _ => cli::parse_press(s).map(Self::Press),
        }
    }

    fn at(&mut self, f: u32) -> Buttons {
        match self {
            Self::Press(p) => p.held(f),
            Self::Random(r, b, left) => {
                if *left == 0 {
                    *b = Buttons((r.next() & r.next()) as u8); // 여덟 단추가 저마다 1/4
                    *left = 1 + r.next() % 20;
                }
                *left -= 1;
                *b
            }
        }
    }
}

/// 한 쪽의 결과.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Side {
    pub frames: u32,
    pub check: u16,
    /// 마지막 화면 (해시)
    pub screen: u64,
    pub late: u32,
    pub resyncs: u32,
    pub ended: u8,
    pub error: Option<String>,
    pub log: Vec<String>,
}

fn play(sim: &mut Sim, frames: u32, input: &mut Input, pace: bool) -> Side {
    let mut st = sim.vm().net_stat();
    let mut asked = u32::MAX;
    let mut held = Buttons::default();
    let step = Duration::from_secs(1) / sim.fps.max(1);
    let mut due = Instant::now();
    while st.frame < frames && sim.error.is_none() && sim.net.is_some() {
        if asked != st.frame {
            asked = st.frame;
            held = input.at(asked);
            if pace {
                // 화면 박자: 늦었으면 거기서부터 다시
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                due = due.max(Instant::now() - step) + step;
            }
        }
        if !sim.frame(held) {
            if let Some(w) = &mut sim.net {
                w.wait(Duration::from_millis(20));
            }
            if sim.net.is_none() {
                break;
            }
        }
        st = sim.vm().net_stat();
    }
    let ended = sim.net_ended.map_or(0, |e| e.1);
    let screen = sim
        .vm()
        .framebuffer()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3));
    Side {
        frames: st.frame,
        check: st.check,
        screen,
        late: st.late,
        resyncs: st.resyncs,
        ended,
        error: sim.error.clone(),
        log: sim.log.iter().map(|l| l.text.clone()).collect(),
    }
}

pub struct LinkRun {
    pub a: Side,
    pub b: Side,
    pub fb: Vec<u8>,
    pub secs: f32,
}

impl LinkRun {
    /// 끝까지 갔고 두 계산이 같다.
    pub fn ok(&self, frames: u32) -> bool {
        self.a.frames == frames && self.b.frames == frames && self.a.check == self.b.check && self.a.error.is_none() && self.b.error.is_none()
    }
}

/// 둘을 `frames` 프레임 돌린다. `pace` 면 게임 빠르기로, 아니면 되는 대로 빨리.
pub fn run_linked(start: &Start, frames: u32, mut mine: Input, theirs: &str, pace: bool) -> Result<LinkRun, String> {
    let args: Vec<String> =
        ["--frames", &frames.to_string(), "--press", theirs, "--pace", if pace { "1" } else { "0" }].map(String::from).into();
    let mut wire = spawn(start, &args, true)?;
    let mut child = wire.child.take().ok_or("no child")?;
    let mut sim = Sim::new();
    start.host(&mut sim, wire);
    let t = Instant::now();
    let a = play(&mut sim, frames, &mut mine, pace);
    let secs = t.elapsed().as_secs_f32();
    let fb = sim.vm().framebuffer().to_vec();
    if a.error.is_some() || a.frames < frames {
        sim.net_leave();
    }
    sim.net = None; // 두 번째 쪽은 내가 닫아야 끝난다
    let mut json = String::new();
    if let Some(mut o) = child.stdout.take() {
        o.read_to_string(&mut json).map_err(|e| e.to_string())?;
    }
    let _ = child.wait();
    let b = serde_json::from_str(&json).map_err(|e| format!("second simulator: {e}: {json}"))?;
    Ok(LinkRun { a, b, fb, secs })
}

/// `peer PORT [--frames N --press SPEC --pace 0|1]`: 두 번째 쪽 (Studio 가 띄운다). 옵션이 없으면 창.
pub fn peer_cmd(args: &[String]) -> Result<(), String> {
    let port: u16 = args.first().and_then(|s| s.parse().ok()).ok_or("bad port")?;
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1));
    let (s, start) = join(port)?;
    let wire = Wire::new(s, start.lag, None, true).map_err(|e| e.to_string())?;
    let mut sim = Sim::new();
    start.load(&mut sim, 2, wire);
    if let Some(frames) = opt("--frames") {
        let frames = frames.parse().map_err(|_| "bad --frames")?;
        let mut input = Input::parse(opt("--press").map_or("", |s| s))?;
        let r = play(&mut sim, frames, &mut input, opt("--pace").is_some_and(|v| v == "1"));
        if r.error.is_some() || r.frames < frames {
            sim.net_leave();
        }
        println!("{}", serde_json::to_string(&r).map_err(|e| e.to_string())?);
        return Ok(());
    }
    window(sim, &start.title)
}

// ── 두 번째 창 ──

struct PeerApp {
    sim: Sim,
    tex: Option<eframe::egui::TextureHandle>,
    /// 끝나면 까닭을 잠깐 보이고 닫는다
    bye: Option<(Instant, String)>,
    /// 개발용 캡처
    shot: Option<crate::dev::Shot>,
}

fn window(sim: Sim, title: &str) -> Result<(), String> {
    use eframe::egui;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{title} — P2"))
            .with_inner_size([rt::SCREEN_W as f32, rt::SCREEN_H as f32 + 24.0])
            .with_resizable(false)
            .with_icon(egui::IconData { rgba: crate::icon::rgba(256), width: 256, height: 256 }),
        ..Default::default()
    };
    eframe::run_native(
        "mono42-studio-peer",
        options,
        Box::new(|_| Ok(Box::new(PeerApp { sim, tex: None, bye: None, shot: crate::dev::Shot::peer_from_env() }))),
    )
    .map_err(|e| e.to_string())
}

impl eframe::App for PeerApp {
    fn logic(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        use eframe::egui;
        if let Some(s) = &mut self.shot {
            s.tick(ctx);
        }
        let hold = self.shot.as_ref().map_or(Buttons::default(), |s| s.hold);
        self.sim.tick(shell::keyboard(ctx) | hold, Instant::now());
        let _ = self.sim.take_audio(usize::MAX); // 소리는 첫 창에서만
        if self.bye.is_none() {
            let why = match (&self.sim.error, self.sim.net_ended) {
                (Some(e), _) => Some(e.clone()),
                (_, Some((_, why))) => Some(end_text(why).to_string()),
                _ => None,
            };
            self.bye = why.map(|w| (Instant::now(), w));
        }
        if self.bye.as_ref().is_some_and(|(t, _)| t.elapsed() > Duration::from_millis(1500)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(self.sim.net_repaint());
    }

    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        use eframe::egui;
        let fb = self.sim.vm().framebuffer();
        let px = (0..rt::SCREEN_W * rt::SCREEN_H)
            .map(|i| {
                let (x, y) = (i % rt::SCREEN_W, i / rt::SCREEN_W);
                egui::Color32::from_gray(if fb[y * rt::FB_STRIDE + x / 8] & (0x80 >> (x % 8)) != 0 { 0 } else { 255 })
            })
            .collect();
        let img = egui::ColorImage::new([rt::SCREEN_W, rt::SCREEN_H], px);
        let tex = self.tex.get_or_insert_with(|| ui.ctx().load_texture("lcd", img.clone(), egui::TextureOptions::NEAREST));
        tex.set(img, egui::TextureOptions::NEAREST);
        let id = tex.id();
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.image((id, egui::vec2(rt::SCREEN_W as f32, rt::SCREEN_H as f32)));
            ui.add_space(4.0);
            let text = match &self.bye {
                Some((_, w)) => w.clone(),
                None => self.sim.net_status().unwrap_or_default(),
            };
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(text);
            });
        });
    }

    fn on_exit(&mut self) {
        self.sim.net_leave();
    }
}
