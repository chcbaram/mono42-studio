//! 기기 연결 (USB CDC 1 또는 BLE 를 열어 둔다): 1 초마다 PING (런처 상단 Studio 아이콘), 기기 알림 (게임 시작 · 끝 · 목록 바뀜 · SD),
//! 붙을 때 시계 맞추기, 화면이 부탁한 일 (게임 넣기 · 지우기 · 저장) 을 차례로. 펌웨어 60 · 61, docs/14-device-update.md.
//!
//! 포트는 한 프로그램만 열 수 있어서, 업데이트 창이 열려 있는 동안은 놓는다 (`pause`).
//! 펌웨어 PC 도구 (download.py · files.py) 를 쓰려면 Device ▸ Disconnect.

use crate::ble;
use crate::device::{boards, port_label, BoardPorts, Link};
use crate::devfiles as f;
use eframe::egui;
use mono42_proto as p;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// 연결을 꺼 두었다
    Off,
    /// 업데이트 창이 포트를 쓰는 중
    Paused,
    /// 기기를 찾는 중 (USB 에 없음)
    Looking,
    Connected,
    /// 붙었지만 쓸 수 없다 (옛 펌웨어 · 다른 프로그램이 포트를 쥠 등)
    Error(String),
}

/// 일의 결과.
#[derive(Default)]
pub struct JobOut {
    pub msg: String,
    /// 받은 저장 (게임 id, 내용)
    pub save: Option<(String, Vec<u8>)>,
    /// 받은 화면
    pub shot: Option<Vec<u8>>,
}

/// 화면과 나누는 상태.
#[derive(Default)]
pub struct Shared {
    pub status: Option<Status>,
    pub port: String,
    pub info: Option<p::DevInfo>,
    pub games: Vec<p::GameEntry>,
    pub games_err: Option<String>,
    /// 플래시 · RAM 자리 (펌웨어 64 STORE_INFO, 목록과 같이 다시 읽음)
    pub store: Option<p::StoreInfo>,
    /// 모델 · 판 · 부품 (펌웨어 66 DEV_HW, flags HW_INFO 일 때 — 목록과 같이 다시 읽음)
    pub hw: Option<p::DevHw>,
    /// 하는 일 (이름, 진행 0 ~ 1, 지금)
    pub job: Option<(String, f32, String)>,
    /// 마지막 일의 결과
    pub last: Option<Result<String, String>>,
    /// 받은 저장 — 화면이 가져간다
    pub got_save: Option<(String, Vec<u8>)>,
    /// 기기 알림 기록 (최근 것 아래)
    pub log: Vec<String>,
    /// 꽂힌 보드들 (도구 줄 DEVICE 고르기)
    pub boards: Vec<BoardPorts>,
    /// 근처의 BLE 기기 · 블루투스 오류 (Scan 을 누르거나 BLE 기기를 고른 뒤에만 찾는다)
    pub ble: Vec<ble::Found>,
    pub ble_err: Option<String>,
    /// 고른 보드 (데이터 포트 · `ble:<id>`). None = 처음 찾은 것
    pub want: Option<String>,
    /// 기기 게임의 로그 · 오류 (CONSOLE 로 — 화면이 가져간다), (글, 오류인가)
    pub game_log: Vec<(String, bool)>,
    /// 받은 화면 (400×300 1비트, 한 줄 50 B, 1 = 검정) — 화면이 가져간다
    pub shot: Option<Vec<u8>>,
    /// 원격 터치 · 기울기로 기기에 넣을 값 (화면이 매 프레임 쓴다). None = 풀기.
    /// 연결 스레드가 바뀐 것만, 마지막 값만 보낸다 (기기에서 게임이 새로 시작하면 다시)
    pub remote_touch: Option<(i16, i16)>,
    pub remote_tilt: Option<(i16, i16, i16)>,
    /// 컨트롤러 모드 (화면이 매 프레임 쓴다): 기기 버튼 · 터치 · 기울기를 받고 (INPUT_EVENT), 기기에서는 GRAB 으로 뺀다
    pub controller: bool,
    /// 받은 기기 입력 (컨트롤러 모드일 때만, 끊기면 None)
    pub input: Option<p::Input>,
    /// 화면 미러 (화면이 매 프레임 쓴다): 기기가 다 그린 프레임의 바뀐 줄을 보낸다 (MIRROR)
    pub mirror: bool,
    /// 미러로 맞춘 기기 화면 (400×300 1비트, 한 줄 50 B) — END 를 받을 때마다 `mirror_seq` +1
    pub mirror_fb: Option<Vec<u8>>,
    pub mirror_seq: u64,
    /// 받은 프레임 수 / 초 (1 초마다)
    pub mirror_fps: f32,
    /// 기기 게임 실측 (STAT_EVENT 500 ms, 연결 동안 늘) — STATS 의 REAL 줄
    pub dev_stat: Option<DevStat>,
}

/// 기기 실측 한 번 + 앞 것과의 차이로 본 최근 값.
#[derive(Debug, Clone)]
pub struct DevStat {
    pub stat: p::GameStat,
    /// 받은 때 (오래되면 화면이 감춘다)
    pub at: Instant,
    /// 앞 알림부터 지금까지: 평균 프레임 ms · fps (첫 것 · 새 게임이면 시작부터 값)
    pub recent_ms: f32,
    pub recent_fps: f32,
}

/// Scan 을 누르면 BLE 기기를 찾는 시간.
const BLE_SCAN: Duration = Duration::from_secs(5);
/// 기기 통계 알림 주기.
const STAT_MS: u16 = 500;

impl Shared {
    pub fn status(&self) -> Status {
        self.status.clone().unwrap_or(Status::Off)
    }
}

type JobFn = Box<dyn FnOnce(&mut Link, &mut dyn FnMut(f32, String)) -> Result<JobOut, String> + Send>;

enum Req {
    /// Studio 를 닫는다: 원격 값을 풀고 대답
    Shutdown(Sender<()>),
    Enable(bool),
    Select(Option<String>),
    Scan,
    Pause(bool),
    Refresh,
    Job(String, JobFn),
}

pub struct Conn {
    pub shared: Arc<Mutex<Shared>>,
    tx: Sender<Req>,
    enabled: bool,
}

impl Conn {
    pub fn new(ctx: &egui::Context, enabled: bool) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = channel();
        let (sh, c) = (shared.clone(), ctx.clone());
        std::thread::Builder::new().name("device-conn".into()).spawn(move || worker(rx, sh, c, enabled)).ok();
        Conn { shared, tx, enabled }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        let _ = self.tx.send(Req::Enable(on));
    }

    /// 업데이트 창이 포트를 쓰는 동안 놓기 (true) · 다시 잡기 (false).
    pub fn pause(&self, on: bool) {
        let _ = self.tx.send(Req::Pause(on));
    }

    /// 보드 고르기 (데이터 포트 · `ble:<id>`). 연결도 켠다.
    pub fn select(&mut self, port: Option<String>) {
        self.lock().want = port.clone();
        let _ = self.tx.send(Req::Select(port));
        if !self.enabled {
            self.set_enabled(true);
        }
    }

    /// 꽂힌 보드 · 근처의 BLE 기기 다시 찾기.
    pub fn scan(&self) {
        let _ = self.tx.send(Req::Scan);
    }

    pub fn connected(&self) -> bool {
        self.lock().status() == Status::Connected
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(Req::Refresh);
    }

    pub fn job(&self, name: impl Into<String>, f: JobFn) {
        let name = name.into();
        if let Ok(mut s) = self.shared.lock() {
            s.job = Some((name.clone(), 0.0, String::new()));
            s.last = None;
        }
        let _ = self.tx.send(Req::Job(name, f));
    }

    pub fn lock(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 상태 줄 글: "MONO42 V261219R2 · SD 3.1 GB free" 같은.
    pub fn status_line(&self) -> (String, bool) {
        let s = self.lock();
        match (s.status(), &s.info) {
            (Status::Connected, Some(i)) => {
                let run = if i.cur_game.is_empty() { String::new() } else { format!(" · ▶ {}", i.cur_game) };
                let way = if ble::is_ble(&s.port) { "[BLE]" } else { "[USB]" };
                (format!("DEVICE {way} {} {}{run}", i.model, i.version), true)
            }
            (Status::Connected, None) => ("DEVICE connected".into(), true),
            (Status::Looking, _) => ("DEVICE looking…".into(), false),
            (Status::Paused, _) => ("DEVICE paused (update)".into(), false),
            (Status::Error(_), _) => ("DEVICE error".into(), false),
            (Status::Off, _) => ("DEVICE off".into(), false),
        }
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        let (tx, rx) = channel();
        if self.tx.send(Req::Shutdown(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(800));
        }
    }
}

fn worker(rx: Receiver<Req>, sh: Arc<Mutex<Shared>>, ctx: egui::Context, mut enabled: bool) {
    let set = |f: &mut dyn FnMut(&mut Shared)| {
        let mut s = sh.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
        drop(s);
        ctx.request_repaint();
    };
    let log = |s: &mut Shared, line: String| {
        s.log.push(format!("{} {line}", chrono::Local::now().format("%H:%M:%S")));
        if s.log.len() > 200 {
            s.log.remove(0);
        }
    };
    let mut paused = false;
    let mut link: Option<Link> = None;
    let mut next_ping = Instant::now();
    let mut next_look = Instant::now();
    let mut seq: Option<u32> = None;
    let mut want: Option<String> = None;
    // 마지막으로 보낸 원격 값 (None = 아직 모름 → 보낸다)
    let mut sent_touch: Option<Option<(i16, i16)>> = None;
    let mut sent_tilt: Option<Option<(i16, i16, i16)>> = None;
    let mut sent_ctrl: Option<bool> = None;
    let mut sent_mirror: Option<bool> = None;
    // 기기 통계 알림을 켰나 · 앞 통계 (최근 값 계산)
    let mut stat_on = false;
    let mut prev_stat: Option<p::GameStat> = None;
    // 미러 맞추는 화면 · 1 초 동안 받은 프레임 수
    let mut mfb = vec![0u8; p::SHOT_BYTES];
    let mut mcount = (Instant::now(), 0u32);
    let mut next_scan = Instant::now();
    let mut ble_until = Instant::now();
    // BLE 는 못 붙은 뒤 다시 찾는 동안에도 까닭 (다른 PC 가 쓰는 중 등) 을 보여 둔다
    let mut hold_err = Instant::now();
    let scan = |s: &Arc<Mutex<Shared>>| {
        let b = boards();
        let (near, err) = ble::list();
        let mut g = s.lock().unwrap_or_else(|e| e.into_inner());
        if g.boards != b || g.ble != near || g.ble_err != err {
            g.boards = b;
            g.ble = near;
            g.ble_err = err;
            drop(g);
            ctx.request_repaint();
        }
    };
    loop {
        // 부탁 받기 (붙어 있으면 알림을 읽으며 짧게, 아니면 길게 기다림)
        let wait = if link.is_some() { Duration::from_millis(20) } else { Duration::from_millis(300) };
        let req = match rx.recv_timeout(wait) {
            Ok(r) => Some(r),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => {
                // Studio 를 닫는다: 넣어 둔 터치 · 기울기를 풀고 놓는다
                if let Some(l) = &mut link {
                    release(l, sent_touch, sent_tilt, sent_ctrl, sent_mirror, stat_on);
                }
                return;
            }
        };
        match req {
            Some(Req::Shutdown(ack)) => {
                if let Some(l) = &mut link {
                    release(l, sent_touch, sent_tilt, sent_ctrl, sent_mirror, stat_on);
                }
                let _ = ack.send(());
                return;
            }
            Some(Req::Enable(on)) => {
                enabled = on;
                next_look = Instant::now();
            }
            Some(Req::Select(port)) => {
                if link.as_ref().is_some_and(|l| Some(&l.port_name) != port.as_ref()) && port.is_some() {
                    link = None;
                    set(&mut |s| {
                        s.status = Some(Status::Looking);
                        s.info = None;
                        s.games.clear();
                    });
                }
                want = port;
                hold_err = Instant::now();
                next_look = Instant::now();
            }
            Some(Req::Scan) => {
                ble::scan(BLE_SCAN);
                ble_until = Instant::now() + BLE_SCAN;
                next_scan = Instant::now();
                next_look = Instant::now();
            }
            Some(Req::Pause(on)) => {
                paused = on;
                next_look = Instant::now();
            }
            Some(Req::Refresh) => {
                if let Some(l) = &mut link {
                    refresh(l, &set);
                }
            }
            Some(Req::Job(name, job)) => {
                let r = match &mut link {
                    Some(l) => {
                        let mut prog = |x: f32, now: String| set(&mut |s| s.job = Some((name.clone(), x, now.clone())));
                        job(l, &mut prog)
                    }
                    None => Err("기기가 연결되어 있지 않다".into()),
                };
                set(&mut |s| {
                    s.job = None;
                    match &r {
                        Ok(o) => {
                            log(s, format!("{name}: {}", o.msg));
                            s.last = Some(Ok(o.msg.clone()));
                        }
                        Err(e) => {
                            log(s, format!("{name}: {e}"));
                            s.last = Some(Err(e.clone()));
                        }
                    }
                });
                if let Ok(JobOut { save, shot, .. }) = r {
                    set(&mut |s| {
                        if save.is_some() {
                            s.got_save = save.clone();
                        }
                        if shot.is_some() {
                            s.shot = shot.clone();
                        }
                    });
                }
                if let Some(l) = &mut link {
                    refresh(l, &set);
                }
            }
            None => {}
        }

        if Instant::now() >= next_scan {
            // BLE 를 찾는 동안은 나타나는 대로 보이게 자주
            next_scan = Instant::now() + Duration::from_millis(if Instant::now() < ble_until { 300 } else { 2000 });
            scan(&sh);
        }
        if !enabled || paused {
            if let Some(l) = &mut link {
                release(l, sent_touch, sent_tilt, sent_ctrl, sent_mirror, stat_on);
            }
            if link.take().is_some() || !matches!(sh.lock().map(|s| s.status()).ok(), Some(Status::Off | Status::Paused)) {
                set(&mut |s| {
                    s.status = Some(if paused && enabled { Status::Paused } else { Status::Off });
                    s.info = None;
                });
            }
            continue;
        }

        // 붙기
        if link.is_none() {
            if Instant::now() < next_look {
                continue;
            }
            next_look = Instant::now() + Duration::from_secs(1);
            let pick = match &want {
                Some(w) if ble::is_ble(w) => {
                    ble::scan(Duration::from_secs(3)); // 고른 기기가 들릴 때까지 이어서 찾는다
                    if let (false, Some(e)) = (ble::find(w).is_some(), ble::list().1) {
                        set(&mut |s| s.status = Some(Status::Error(e.clone())));
                        continue;
                    }
                    ble::find(w).map(|f| f.port)
                }
                Some(w) => boards().iter().find(|b| &b.data == w && !b.boot).map(|b| b.data.clone()),
                None => boards().iter().find(|b| !b.boot).map(|b| b.data.clone()),
            };
            let Some(port) = pick else {
                if Instant::now() < hold_err {
                    continue;
                }
                set(&mut |s| {
                    if s.status() != Status::Looking {
                        s.status = Some(Status::Looking);
                        s.info = None;
                        s.games.clear();
                    }
                });
                continue;
            };
            match open(&port) {
                Ok((mut l, info)) => {
                    let _ = f::time_set(&mut l);
                    // 광고에 MAC 이 없는 옛 모듈은 붙은 뒤에 물어 둔다 (목록 · 상태 줄에 보인다)
                    if ble::is_ble(&port) && ble::mac(&port).is_none() && info.has(p::DEV_FLAG_RF_UPDATE) {
                        let r = l.ok(p::CMD_RF_INFO, &[], Duration::from_secs(2), "RF_INFO").and_then(|d| p::RfInfo::parse(&d));
                        if let Some(i) = r.ok().filter(|i| i.state == p::RfInfo::READY) {
                            ble::set_mac(&port, i.mac);
                        }
                    }
                    set(&mut |s| {
                        s.status = Some(Status::Connected);
                        s.port = port.clone();
                        log(s, format!("연결: {}", port_label(&port, &format!("{} {}", info.model, info.version))));
                        s.info = Some(info.clone());
                    });
                    refresh(&mut l, &set);
                    seq = None;
                    sent_touch = None;
                    sent_tilt = None;
                    sent_ctrl = None;
                    sent_mirror = None;
                    prev_stat = None;
                    // 기기 실측 (STATS 의 REAL) — 게임 명령이 있으면 연결 동안 늘 켠다 (500 ms, 기기 몫은 작다)
                    stat_on = info.has(p::DEV_FLAG_GAME) && f::stat_event(&mut l, STAT_MS).is_ok_and(|e| e == 0);
                    next_ping = Instant::now();
                    link = Some(l);
                }
                Err(e) => {
                    next_look = Instant::now() + Duration::from_secs(3);
                    if ble::is_ble(&port) {
                        hold_err = Instant::now() + Duration::from_secs(8);
                    }
                    set(&mut |s| {
                        if s.status() != Status::Error(e.clone()) {
                            log(s, e.clone());
                        }
                        s.status = Some(Status::Error(e.clone()));
                    });
                }
            }
            continue;
        }

        // 붙어 있음: 알림 · PING
        let l = link.as_mut().unwrap();
        let mut lost = false;
        let mut again = false;
        match l.poll_events(Duration::from_millis(30)) {
            Ok(evs) => {
                for e in evs {
                    match &e {
                        // 게임 로그는 CONSOLE 로 (목록을 다시 읽을 일은 아니다)
                        p::Event::GameLog(t) => {
                            set(&mut |s| {
                                for line in t.lines().filter(|l| !l.is_empty()) {
                                    s.game_log.push((line.to_string(), false));
                                }
                            });
                            continue;
                        }
                        p::Event::GameStat(d) => {
                            if let Ok(g) = p::GameStat::parse(d) {
                                // 최근 값: 앞 통계와 같은 게임이고 프레임이 늘었으면 그 사이 평균 (avg_us 는 시작부터라 곱해서 뺀다)
                                let (ms, fps) = match &prev_stat {
                                    Some(q) if q.id == g.id && g.frames > q.frames && g.run_ms > q.run_ms => {
                                        let df = (g.frames - q.frames) as f64;
                                        let us = (g.avg_us as f64 * g.frames as f64 - q.avg_us as f64 * q.frames as f64) / df;
                                        ((us / 1000.0) as f32, (df * 1000.0 / (g.run_ms - q.run_ms) as f64) as f32)
                                    }
                                    _ => (g.avg_us as f32 / 1000.0, g.fps_x10 as f32 / 10.0),
                                };
                                prev_stat = Some(g.clone());
                                set(&mut |s| s.dev_stat = Some(DevStat { stat: g.clone(), at: Instant::now(), recent_ms: ms, recent_fps: fps }));
                            }
                            continue;
                        }
                        p::Event::Mirror { y, n, flags, packed, .. } => {
                            // 조각을 화면에 덮고, END 면 내보낸다 (END 없이 끊긴 프레임은 다음 프레임이 마저 채운다)
                            let (y, n) = (*y as usize, *n as usize);
                            let row = p::SCREEN_W / 8;
                            if let Some(rows) = p::unpack_bits(packed, n * row) {
                                if (y + n) * row <= mfb.len() {
                                    mfb[y * row..(y + n) * row].copy_from_slice(&rows);
                                }
                            }
                            if flags & p::MIRROR_END != 0 {
                                mcount.1 += 1;
                                let el = mcount.0.elapsed().as_secs_f32();
                                let fps = if el >= 1.0 {
                                    let f = mcount.1 as f32 / el;
                                    mcount = (Instant::now(), 0);
                                    Some(f)
                                } else {
                                    None
                                };
                                let fb = mfb.clone();
                                set(&mut |s| {
                                    if s.mirror {
                                        s.mirror_fb = Some(fb.clone());
                                        s.mirror_seq += 1;
                                        if let Some(f) = fps {
                                            s.mirror_fps = f;
                                        }
                                    }
                                });
                            }
                            continue;
                        }
                        p::Event::Input(i) => {
                            let i = *i;
                            set(&mut |s| s.input = s.controller.then_some(i));
                            continue;
                        }
                        p::Event::GameStart { id } => {
                            // 기기는 게임을 새로 시작하면 넣은 값을 푼다 — 다시 보낸다
                            sent_touch = None;
                            sent_tilt = None;
                            set(&mut |s| s.game_log.push((format!("[device] ▶ {id}"), false)))
                        }
                        p::Event::GameEnd { id, reason, error } => set(&mut |s| {
                            let why = ["exit", "error", "stop"].get(*reason as usize).copied().unwrap_or("?");
                            s.game_log.push((format!("[device] ■ {id} {why}"), *reason == 1));
                            for line in error.lines().filter(|l| !l.is_empty()) {
                                s.game_log.push((line.to_string(), true));
                            }
                        }),
                        _ => {}
                    }
                    again = true;
                    set(&mut |s| log(s, event_text(&e)));
                }
            }
            Err(_) => lost = true,
        }
        // 원격 터치 · 기울기 (바뀐 것만, 꺼져 있으면 한 번 풀기)
        if !lost {
            let (wt, wl, wc, wm) = {
                let s = sh.lock().unwrap_or_else(|e| e.into_inner());
                (s.remote_touch, s.remote_tilt, s.controller, s.mirror)
            };
            // 미러: 켜면 기기가 전체 한 장부터 보낸다
            if sent_mirror != Some(wm) {
                if !(sent_mirror.is_none() && !wm) {
                    match f::mirror(l, wm) {
                        Err(_) => lost = true,
                        Ok(0) => set(&mut |s| log(s, if wm { "mirror on".into() } else { "mirror off".into() })),
                        Ok(e) => set(&mut |s| log(s, format!("MIRROR: {}", p::err_name(e)))),
                    }
                }
                mcount = (Instant::now(), 0);
                set(&mut |s| {
                    s.mirror_fb = None;
                    s.mirror_fps = 0.0;
                });
                sent_mirror = Some(wm);
            }
            // 컨트롤러: 16 ms 마다 보되 바뀔 때만 (버튼 지연 16 ms 안), 기기에서는 GRAB
            if sent_ctrl != Some(wc) {
                if !(sent_ctrl.is_none() && !wc) {
                    let r = if wc { f::input_event(l, 16, p::INPUT_GRAB | p::INPUT_CHANGES) } else { f::input_event(l, 0, 0) };
                    match r {
                        Err(_) => lost = true,
                        Ok(0) => set(&mut |s| log(s, if wc { "controller on (grab)".into() } else { "controller off".into() })),
                        Ok(e) => set(&mut |s| log(s, format!("INPUT_EVENT: {}", p::err_name(e)))),
                    }
                }
                if !wc {
                    set(&mut |s| s.input = None);
                }
                sent_ctrl = Some(wc);
            }
            if sent_touch != Some(wt) {
                // 처음 (모름) 이고 풀기면 보낼 것 없음
                if !(sent_touch.is_none() && wt.is_none()) && f::touch(l, wt).is_err() {
                    lost = true;
                }
                sent_touch = Some(wt);
            }
            if !lost && sent_tilt != Some(wl) {
                if !(sent_tilt.is_none() && wl.is_none()) && f::tilt(l, wl).is_err() {
                    lost = true;
                }
                sent_tilt = Some(wl);
            }
        }
        if !lost && Instant::now() >= next_ping {
            next_ping = Instant::now() + Duration::from_secs(1);
            match f::ping(l) {
                Ok(pg) => {
                    // 놓친 알림이 있으면 (포트가 바빴던 사이) 다시 읽는다
                    if seq.is_some_and(|q| q != pg.event_seq) {
                        again = true;
                    }
                    seq = Some(pg.event_seq);
                }
                Err(_) => lost = true,
            }
        }
        if lost {
            link = None;
            next_look = Instant::now() + Duration::from_millis(500);
            set(&mut |s| {
                log(s, "끊김".into());
                s.status = Some(Status::Looking);
                s.info = None;
                s.games.clear();
                s.input = None;
                s.mirror_fb = None;
                s.dev_stat = None;
            });
        } else if again {
            let l = link.as_mut().unwrap();
            // 알림 뒤 seq 는 맞춰 둔다
            if let Ok(pg) = f::ping(l) {
                seq = Some(pg.event_seq);
            }
            refresh(l, &set);
        }
    }
}

/// 넣어 둔 원격 터치 · 기울기를 푼다 (끊기 전 — 기기는 풀 때까지 그 값을 쓴다).
#[allow(clippy::too_many_arguments)]
fn release(l: &mut Link, touch: Option<Option<(i16, i16)>>, tilt: Option<Option<(i16, i16, i16)>>, ctrl: Option<bool>, mirror: Option<bool>, stat: bool) {
    if stat {
        let _ = f::stat_event(l, 0);
    }
    if mirror == Some(true) {
        let _ = f::mirror(l, false);
    }
    if ctrl == Some(true) {
        let _ = f::input_event(l, 0, 0);
    }
    if matches!(touch, Some(Some(_))) {
        let _ = f::touch(l, None);
    }
    if matches!(tilt, Some(Some(_))) {
        let _ = f::tilt(l, None);
    }
}

/// 포트를 열고 DEV_INFO 를 받는다.
fn open(port: &str) -> Result<(Link, p::DevInfo), String> {
    let mut l = Link::open_within(port, Duration::from_millis(300))
        .map_err(|e| if ble::is_ble(port) { e } else { format!("port busy — {e} (다른 Studio 창 · download.py · files.py 등이 쥐고 있으면 놓는다)") })?;
    let r = l.request(p::CMD_DEV_INFO, &[], Duration::from_secs(2))?;
    if r.err == p::ERR_CMD_NO_CMD {
        return Err("기기 펌웨어가 장치 프로토콜 (펌웨어 60) 전이다 — Device update 로 올린다".into());
    }
    if r.err == p::ERR_CH_BUSY {
        return Err("busy — 다른 PC 가 쓰는 중 (USB 우선)".into());
    }
    if r.err != 0 {
        return Err(format!("DEV_INFO: err 0x{:04X}", r.err));
    }
    Ok((l, p::DevInfo::parse(&r.data)?))
}

/// 기기 정보 · 게임 목록 다시 읽기.
fn refresh(l: &mut Link, set: &dyn Fn(&mut dyn FnMut(&mut Shared))) {
    let info = f::dev_info(l);
    let games = match &info {
        Ok(i) if i.has(p::DEV_FLAG_FILES) => Some(f::game_list(l)),
        _ => None,
    };
    let store = match &info {
        Ok(i) if i.has(p::DEV_FLAG_FLASH_GAMES) || i.has(p::DEV_FLAG_RAM_RUN) => f::store_info(l).ok(),
        _ => None,
    };
    let hw = match &info {
        Ok(i) if i.has(p::DEV_FLAG_HW_INFO) => f::dev_hw(l).ok(),
        _ => None,
    };
    set(&mut |s| {
        if let Ok(i) = &info {
            s.info = Some(i.clone());
        }
        s.store = store.clone();
        s.hw = hw.clone();
        match &games {
            Some(Ok(g)) => {
                s.games = g.clone();
                s.games_err = None;
            }
            Some(Err(e)) => s.games_err = Some(e.clone()),
            None => s.games_err = Some("기기 펌웨어가 파일 명령 (펌웨어 61) 전이다".into()),
        }
    });
}

fn event_text(e: &p::Event) -> String {
    match e {
        p::Event::GameStart { id } => format!("▶ {id} 시작"),
        p::Event::GameEnd { id, reason, error } => {
            let why = match reason {
                0 => "끝",
                1 => "오류",
                2 => "멈춤",
                _ => "?",
            };
            if error.is_empty() {
                format!("■ {id} {why}")
            } else {
                format!("■ {id} {why}: {error}")
            }
        }
        p::Event::SdIn => "SD 카드 넣음".into(),
        p::Event::SdOut => "SD 카드 뺌".into(),
        p::Event::ListChanged { count, .. } => format!("게임 목록 바뀜 ({count} 개)"),
        p::Event::GameLog(s) => s.clone(),
        p::Event::GameStat(_) => "stat".into(),
        p::Event::Input(_) => "input".into(),
        p::Event::Mirror { .. } => "mirror".into(),
        p::Event::Unknown(c) => format!("알림 {c}"),
    }
}
