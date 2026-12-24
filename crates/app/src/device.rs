//! 기기 연결 (USB CDC 1 = DATA 채널 또는 BLE, cmd 패킷) 과 업데이트 (펌웨어 · 자산 = 글꼴).
//!
//! 흐름은 펌웨어 `firmware/mono42-fw/tools/download.py` 와 같다 (docs/14-device-update.md):
//! 1. 64 KB 블록마다 FW_CRC 로 견준다 (앱이 돌고 있으면 앱에서). 모두 같으면 리셋 없이 끝.
//! 2. 앱이면 FW_UPDATE → 부트로더 (CAFE:4D43) 로 다시 나타나길 기다려 붙는다.
//! 3. 대상마다 FW_BEGIN → 바뀐 블록만 FW_ERASE · FW_WRITE (4 KB, 0xFF 뿐인 조각은 건너뜀, FW 의 TAG 조각은 맨 끝) → FW_END 의 CRC 확인.
//! 4. FW_JUMP → 앱 (4D42) 이 다시 보이면 버전 확인.
//!
//! 일은 따로 스레드에서 하고, 화면에는 `Msg` 로 알린다.

use mono42_proto as p;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// 화면으로 보내는 소식.
#[derive(Debug, Clone)]
pub enum Msg {
    Log(String),
    /// 진행 (0 ~ 1) 과 지금 하는 일
    Progress(f32, String),
    /// 기기 상태 (INFO · VERSION)
    Board(Board),
    /// 끝: Ok(요약) / Err(까닭)
    Done(Result<String, String>),
    /// 무선 모듈에 보호가 걸려 있다 (뒤이어 Done(Err))
    ModuleLocked,
}

#[derive(Debug, Clone)]
pub struct Board {
    pub port: String,
    pub info: p::Info,
    pub version: p::Version,
    /// 무선 모듈 (앱이 돌고 있고 기기가 모듈 굽기를 알 때만)
    pub module: Option<p::RfInfo>,
    /// 기기에 든 글꼴 자산의 crc (앱이 돌 때만)
    pub asset_crc: Option<u32>,
}

/// 보낼 것.
#[derive(Debug, Clone, Default)]
pub struct Job {
    /// 펌웨어 묶음 (TAG 4 KB + 이미지, mono42-fw-app.bin)
    pub app: Option<Vec<u8>>,
    /// 자산 (M42A, 글꼴)
    pub asset: Option<Vec<u8>>,
    /// 무선 모듈 이미지 (nRF52840 .bin) — 펌웨어 · 글꼴 뒤에, 앱을 거쳐 굽는다
    pub module: Option<Vec<u8>>,
    /// 모듈에 보호가 걸렸으면 전체를 지우고 굽는다
    pub unlock: bool,
    /// 견주지 않고 모두 쓴다
    pub full: bool,
    /// 견주기만 (쓰지 않는다)
    pub check_only: bool,
}

/// MONO42 의 CDC 1 (DATA) 포트. 같은 보드의 두 포트 중 번호가 큰 쪽 (macOS 는 인터페이스 이름을 주지 않는다).
pub fn find_data_port(pids: &[u16]) -> Option<String> {
    board_ports(pids).get(1).cloned()
}

/// MONO42 의 CDC 0 (CLI) 포트: 같은 보드의 두 포트 중 번호가 작은 쪽. 앱 · 부트로더 둘 다.
pub fn find_cli_port() -> Option<String> {
    let ports = board_ports(&[p::PID_APP, p::PID_BOOT]);
    if ports.len() >= 2 {
        ports.first().cloned()
    } else {
        None
    }
}

/// USB 에 꽂힌 보드 하나 (같은 일련번호의 두 포트).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardPorts {
    pub serial: String,
    /// CDC 1 (DATA) — 연결 · 고르기 열쇠
    pub data: String,
    pub cli: Option<String>,
    /// 부트로더 (CAFE:4D43) 로 떠 있다
    pub boot: bool,
}

/// 꽂힌 MONO42 보드들 (일련번호로 묶음, 데이터 포트 이름순).
pub fn boards() -> Vec<BoardPorts> {
    let mut by: std::collections::BTreeMap<String, (Vec<String>, bool)> = Default::default();
    for pi in serialport::available_ports().unwrap_or_default() {
        let serialport::SerialPortType::UsbPort(u) = &pi.port_type else { continue };
        if u.vid != p::VID || !(u.pid == p::PID_APP || u.pid == p::PID_BOOT) || pi.port_name.starts_with("/dev/tty.") {
            continue;
        }
        // 일련번호가 없으면 이름에서 끝 두 글자 (macOS 의 인터페이스 번호) 를 뗀 것으로 묶는다
        let key = u.serial_number.clone().unwrap_or_else(|| pi.port_name[..pi.port_name.len().saturating_sub(2)].to_string());
        let e = by.entry(key).or_default();
        if !e.0.contains(&pi.port_name) {
            e.0.push(pi.port_name.clone());
        }
        e.1 |= u.pid == p::PID_BOOT;
    }
    let mut out: Vec<BoardPorts> = by
        .into_iter()
        .filter_map(|(serial, (mut ports, boot))| {
            ports.sort();
            let data = ports.get(1).or(ports.first())?.clone();
            let cli = (ports.len() >= 2).then(|| ports[0].clone());
            Some(BoardPorts { serial, data, cli, boot })
        })
        .collect();
    out.sort_by(|a, b| a.data.cmp(&b.data));
    out
}

fn board_ports(pids: &[u16]) -> Vec<String> {
    let mut ports: Vec<String> = serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter(|pi| matches!(&pi.port_type, serialport::SerialPortType::UsbPort(u) if u.vid == p::VID && pids.contains(&u.pid)))
        .map(|pi| pi.port_name)
        // macOS 는 같은 포트가 /dev/tty.* 와 /dev/cu.* 로 둘 — cu 만
        .filter(|n| !n.starts_with("/dev/tty."))
        .collect();
    ports.sort();
    ports.dedup();
    ports
}

fn wait_port(pids: &[u16], timeout: Duration) -> Option<String> {
    let t0 = Instant::now();
    while t0.elapsed() < timeout {
        if let Some(port) = find_data_port(pids) {
            return Some(port);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    None
}

/// 바이트가 오가는 길.
enum Wire {
    Usb(Box<dyn serialport::SerialPort>),
    Ble(crate::ble::Port),
}

/// 읽기 한 번이 기다리는 시간.
const READ_WAIT: Duration = Duration::from_millis(20);

impl Wire {
    fn write_all(&mut self, b: &[u8]) -> std::io::Result<()> {
        use std::io::Write;
        match self {
            Wire::Usb(p) => {
                p.write_all(b)?;
                let _ = p.flush();
                Ok(())
            }
            Wire::Ble(p) => p.write_all(b),
        }
    }

    /// 온 것이 없으면 TimedOut.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        use std::io::Read;
        match self {
            Wire::Usb(p) => p.read(buf),
            Wire::Ble(p) => p.read(buf, READ_WAIT),
        }
    }
}

/// 기기 이름을 화면 글로 — 붙은 길을 맨 앞에: `[USB] MONO42  cu.usbmodem…` · `[BLE] MONO42  AA:BB:…` (MAC 을 알면).
pub fn port_label(port: &str, name: &str) -> String {
    if crate::ble::is_ble(port) {
        let mac = crate::ble::mac(port).map_or(String::new(), |m| format!("  {}", crate::ble::mac_text(&m)));
        format!("[BLE] {name}{mac}")
    } else {
        format!("[USB] {name}  {}", port.trim_start_matches("/dev/"))
    }
}

/// 열린 cmd 채널 하나.
pub struct Link {
    pub port_name: String,
    port: Wire,
    ps: p::Parser,
    /// 응답을 기다리다 받은 기기 알림 (DEV_EVENT) — `take_events` 로 가져간다
    events: Vec<p::Event>,
}

impl Link {
    /// 포트를 연다 (다시 나타난 직후엔 잠깐 못 열 수 있어 몇 초 다시 해 본다).
    pub fn open(name: &str) -> Result<Self, String> {
        Self::open_within(name, Duration::from_secs(5))
    }

    /// `open` 인데 다시 해 보는 시간을 정한다 (0 이면 한 번만 — 연결 스레드가 막힌 포트를 바로 알리게).
    /// `ble:<id>` 면 BLE 로 붙는다 (`ble:` 은 처음 찾은 기기).
    pub fn open_within(name: &str, wait: Duration) -> Result<Self, String> {
        if crate::ble::is_ble(name) {
            let (port_name, port) = crate::ble::open(name, wait)?;
            return Ok(Link { port_name, port: Wire::Ble(port), ps: p::Parser::default(), events: Vec::new() });
        }
        let t0 = Instant::now();
        loop {
            match serialport::new(name, 115_200).timeout(READ_WAIT).open() {
                Ok(mut port) => {
                    // 기기 런처가 CDC 1 의 DTR 로 Studio 연결 아이콘을 켠다 (펌웨어 53)
                    let _ = port.write_data_terminal_ready(true);
                    return Ok(Link { port_name: name.into(), port: Wire::Usb(port), ps: p::Parser::default(), events: Vec::new() });
                }
                Err(e) if t0.elapsed() >= wait => return Err(format!("{name}: {e}")),
                Err(_) => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }

    /// 명령 하나를 보내고 같은 cmd 의 응답을 기다린다 (LOG 패킷은 건너뜀).
    pub fn request(&mut self, cmd: u16, data: &[u8], timeout: Duration) -> Result<p::Packet, String> {
        self.send(cmd, data)?;
        self.wait(cmd, timeout)
    }

    fn send(&mut self, cmd: u16, data: &[u8]) -> Result<(), String> {
        self.port.write_all(&p::build(cmd, data)).map_err(|e| format!("보내기: {e}"))
    }

    /// 같은 명령 `n` 개 (`make(i)` 가 데이터) 의 응답을 차례로 `on(i, 데이터)` 에 준다.
    /// BLE 는 왕복이 30 ms 라 답을 기다리지 않고 몇 개 먼저 보낸다 (기기는 온 차례대로 답한다). `on` 이 준 오류 · 기기 오류에서 멈춘다.
    pub fn pipe(
        &mut self,
        cmd: u16,
        n: usize,
        timeout: Duration,
        make: &mut dyn FnMut(usize) -> Vec<u8>,
        on: &mut dyn FnMut(usize, p::Packet) -> Result<(), String>,
    ) -> Result<(), String> {
        let ahead = match self.port {
            Wire::Usb(_) => 1,
            Wire::Ble(_) => BLE_AHEAD,
        };
        let (mut sent, mut got) = (0, 0);
        let mut bad = None;
        // 오류가 나면 더 보내지 않고, 먼저 보낸 것의 답은 마저 받는다 (뒤 명령의 답과 섞이지 않게)
        while got < sent || (bad.is_none() && got < n) {
            while bad.is_none() && sent < n && sent - got < ahead {
                self.send(cmd, &make(sent))?;
                sent += 1;
            }
            let r = self.wait(cmd, timeout)?;
            if bad.is_none() {
                bad = on(got, r).err();
            }
            got += 1;
        }
        bad.map_or(Ok(()), Err)
    }

    fn wait(&mut self, cmd: u16, timeout: Duration) -> Result<p::Packet, String> {
        // 한 번에 여러 답이 왔을 수 있다 — 먼저 받아 둔 것부터
        if let Some(pk) = self.take_resp(cmd) {
            return Ok(pk);
        }
        let t0 = Instant::now();
        let mut buf = [0u8; 4096];
        while t0.elapsed() < timeout {
            match self.port.read(&mut buf) {
                Ok(n) if n > 0 => self.ps.push(&buf[..n]),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(format!("받기: {e}")),
            }
            if let Some(pk) = self.take_resp(cmd) {
                return Ok(pk);
            }
        }
        Err(format!("cmd 0x{cmd:04X} 응답 없음"))
    }

    fn take_resp(&mut self, cmd: u16) -> Option<p::Packet> {
        while let Some(pk) = self.ps.next_packet() {
            if pk.typ == p::TYPE_RESP && pk.cmd == cmd {
                return Some(pk);
            }
            self.keep_event(pk);
        }
        None
    }

    fn keep_event(&mut self, pk: p::Packet) {
        if pk.typ == p::TYPE_EVENT && pk.cmd == p::CMD_DEV_EVENT {
            if let Some(e) = p::Event::parse(&pk.data) {
                self.events.push(e);
            }
        }
    }

    /// 들어와 있는 알림을 읽는다 (`wait` 동안 기다림).
    pub fn poll_events(&mut self, wait: Duration) -> Result<Vec<p::Event>, String> {
        let t0 = Instant::now();
        let mut buf = [0u8; 4096];
        loop {
            match self.port.read(&mut buf) {
                Ok(n) if n > 0 => self.ps.push(&buf[..n]),
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(format!("받기: {e}")),
            }
            while let Some(pk) = self.ps.next_packet() {
                self.keep_event(pk);
            }
            if t0.elapsed() >= wait {
                break;
            }
        }
        Ok(std::mem::take(&mut self.events))
    }

    /// 오류가 없어야 하는 명령. 응답 데이터.
    pub fn ok(&mut self, cmd: u16, data: &[u8], timeout: Duration, what: &str) -> Result<Vec<u8>, String> {
        let r = self.request(cmd, data, timeout)?;
        if r.err != 0 {
            return Err(format!("{what} 실패: err 0x{:04X} ({})", r.err, p::err_name(r.err)));
        }
        Ok(r.data)
    }

    pub fn board(&mut self) -> Result<Board, String> {
        let info = p::Info::parse(&self.ok(p::CMD_INFO, &[], Duration::from_secs(2), "INFO")?)?;
        let version = p::Version::parse(&self.ok(p::CMD_VERSION, &[], Duration::from_secs(2), "VERSION")?)?;
        Ok(Board { port: self.port_name.clone(), info, version, module: None, asset_crc: None })
    }
}

const SEC: Duration = Duration::from_secs(1);
/// BLE 로 답을 기다리지 않고 먼저 보내는 명령 수 (1000 B 조각이면 8 KB — 기기가 받아 두는 12 KB 아래, tools/files.py 와 같다).
const BLE_AHEAD: usize = 8;
/// BLE 로 붙을 때 기기를 찾는 시간 (명령줄).
const BLE_FIND: Duration = Duration::from_secs(8);
const USB_NEEDED: &str = "기기를 찾지 못했다 (USB CAFE:4D42 / 4D43 — 업데이트는 USB 케이블로만)";

/// 기기 상태만 읽는다 (USB).
pub fn probe_now() -> Result<Board, String> {
    let port = find_data_port(&[p::PID_APP, p::PID_BOOT]).ok_or(USB_NEEDED)?;
    let mut l = Link::open(&port)?;
    let mut b = l.board()?;
    app_state(&mut l, &mut b)?;
    Ok(b)
}

/// 앱이 돌 때만 알 수 있는 것 (글꼴 · 무선 모듈) 을 채운다. 막 켜졌으면 모듈을 찾을 때까지 조금 기다린다.
pub fn app_state(l: &mut Link, b: &mut Board) -> Result<(), String> {
    if b.info.is_boot() {
        return Ok(());
    }
    let r = l.request(p::CMD_DEV_INFO, &[], 2 * SEC)?;
    if r.err != 0 {
        return Ok(()); // 펌웨어 60 전
    }
    let d = p::DevInfo::parse(&r.data)?;
    b.asset_crc = Some(d.asset_crc);
    if !d.has(p::DEV_FLAG_RF_UPDATE) {
        return Ok(());
    }
    let t0 = Instant::now();
    loop {
        let i = p::RfInfo::parse(&l.ok(p::CMD_RF_INFO, &[], 2 * SEC, "RF_INFO")?)?;
        if i.state != 0 || t0.elapsed() > 3 * SEC {
            b.module = Some(i);
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// 모듈 상태 한 줄: `N261224R12 · nRF52840 · AA:BB:…`.
pub fn module_text(i: &p::RfInfo) -> String {
    match i.state {
        p::RfInfo::READY => {
            let chip = if i.chip == p::RF_CHIP_NRF52840 { "nRF52840".to_string() } else { format!("chip {}", i.chip) };
            format!("{} · {chip} · {}", i.version, crate::ble::mac_text(&i.mac))
        }
        0 => "looking…".into(),
        3 => "writing…".into(),
        _ => "no answer (비었거나 다른 펌웨어 — 구우면 된다)".into(),
    }
}

/// 모듈 이미지 한 줄 설명.
pub fn module_desc(b: &[u8]) -> Result<String, String> {
    let v = p::rf_image_version(b)?;
    Ok(format!("{} · {} KB · crc {:08X}", if v.is_empty() { "판 모름" } else { &v }, b.len() / 1024, p::crc32(b)))
}

fn chan_sink(tx: &Sender<Msg>, ctx: &eframe::egui::Context) -> impl Fn(Msg) {
    let (tx, ctx) = (tx.clone(), ctx.clone());
    move |m| {
        let _ = tx.send(m);
        ctx.request_repaint();
    }
}

/// 기기 상태만 읽는다 (스레드).
pub fn probe(tx: Sender<Msg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let sink = chan_sink(&tx, &ctx);
        let r = probe_now().map(|b| {
            let s = format!("{} {} [{}]", b.info.name, b.info.version, if b.info.is_boot() { "BOOT" } else { "APP" });
            sink(Msg::Board(b));
            s
        });
        sink(Msg::Done(r));
    });
}

/// 업데이트 (또는 견주기만) 를 스레드에서.
pub fn update(job: Job, tx: Sender<Msg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let sink = chan_sink(&tx, &ctx);
        let r = update_now(&job, &sink);
        sink(Msg::Done(r));
    });
}

/// 업데이트 (또는 견주기만). 끝나면 요약 (걸린 시간 포함).
pub fn update_now(job: &Job, sink: Sink) -> Result<String, String> {
    let t0 = Instant::now();
    run(job, sink).map(|s| format!("{s} ({:.1} s)", t0.elapsed().as_secs_f32()))
}

/// 소식을 받는 곳 (창이면 채널 + 다시 그리기, 명령이면 출력).
pub type Sink<'a> = &'a dyn Fn(Msg);

struct Ctx<'a> {
    sink: Sink<'a>,
    /// 전체 진행 막대에서 이 일의 몫 (시작, 폭)
    part: (f32, f32),
}

impl Ctx<'_> {
    fn log(&self, s: impl Into<String>) {
        (self.sink)(Msg::Log(s.into()));
    }
    fn progress(&self, f: f32, s: impl Into<String>) {
        (self.sink)(Msg::Progress(self.part.0 + self.part.1 * f, s.into()));
    }
    fn board(&self, b: Board) {
        (self.sink)(Msg::Board(b));
    }
}

struct Target<'a> {
    name: &'static str,
    target: u8,
    image: &'a [u8],
}

/// 기기의 부트로더가 이 이미지와 같은가 (읽어서 견줌). 옛 앱이라 모르면 None.
pub fn boot_same(l: &mut Link, image: &[u8]) -> Result<Option<bool>, String> {
    let t = Target { name: "bootloader", target: p::TARGET_BOOT, image };
    Ok(changed_blocks(l, &t, false)?.map(|b| b.is_empty()))
}

/// 바뀐 64 KB 블록 (오프셋). 상대가 FW_CRC 를 모르면 None (옛 앱).
fn changed_blocks(l: &mut Link, t: &Target, full: bool) -> Result<Option<Vec<usize>>, String> {
    let mut out = Vec::new();
    for off in (0..t.image.len()).step_by(p::BLOCK) {
        let part = &t.image[off..(off + p::BLOCK).min(t.image.len())];
        if !full {
            let mut d = Vec::with_capacity(9);
            d.extend_from_slice(&(off as u32).to_le_bytes());
            d.extend_from_slice(&(part.len() as u32).to_le_bytes());
            d.push(t.target);
            let r = l.request(p::CMD_FW_CRC, &d, 5 * SEC)?;
            // 옛 앱 (V261224R17 까지) 은 부트로더 자리를 WRONG_CMD 로 거절한다
            if r.err == p::ERR_CMD_NO_CMD || (t.target == p::TARGET_BOOT && r.err == 0x000A) {
                return Ok(None);
            }
            if r.err != 0 {
                return Err(format!("CRC 실패: err 0x{:04X} ({})", r.err, p::err_name(r.err)));
            }
            if r.data.len() >= 4 && u32::from_le_bytes([r.data[0], r.data[1], r.data[2], r.data[3]]) == p::crc32(part) {
                continue;
            }
        }
        out.push(off);
    }
    Ok(Some(out))
}

fn write_target(l: &mut Link, t: &Target, blocks: &[usize], c: &Ctx, base: f32, span: f32) -> Result<(), String> {
    let mut d = (t.image.len() as u32).to_le_bytes().to_vec();
    d.push(t.target);
    l.ok(p::CMD_FW_BEGIN, &d, 5 * SEC, "BEGIN")?;
    let is_fw = t.target == p::TARGET_FW;
    let mut tag: Option<usize> = None;
    let mut sent = 0usize;
    for (bi, &off) in blocks.iter().enumerate() {
        let mut e = (off as u32).to_le_bytes().to_vec();
        e.extend_from_slice(&(p::BLOCK as u32).to_le_bytes());
        l.ok(p::CMD_FW_ERASE, &e, 10 * SEC, "ERASE")?;
        let end = (off + p::BLOCK).min(t.image.len());
        for ch in (off..end).step_by(p::CHUNK) {
            let data = &t.image[ch..(ch + p::CHUNK).min(end)];
            if is_fw && ch < p::TAG_SIZE {
                tag = Some(ch); // TAG 는 맨 끝에
                continue;
            }
            if data.iter().all(|&b| b == 0xFF) {
                continue; // 지운 상태 그대로
            }
            let mut w = (ch as u32).to_le_bytes().to_vec();
            w.extend_from_slice(data);
            l.ok(p::CMD_FW_WRITE, &w, 5 * SEC, "WRITE")?;
            sent += data.len();
        }
        c.progress(base + span * (bi + 1) as f32 / blocks.len() as f32, format!("{} 쓰기 {}/{} 블록", t.name, bi + 1, blocks.len()));
    }
    if is_fw {
        // BEGIN 이 TAG 섹터를 지웠다. 블록 0 이 같아 건너뛰었어도 TAG 는 다시 쓴다
        let ch = tag.unwrap_or(0);
        let mut w = (ch as u32).to_le_bytes().to_vec();
        w.extend_from_slice(&t.image[ch..(ch + p::CHUNK).min(t.image.len())]);
        l.ok(p::CMD_FW_WRITE, &w, 5 * SEC, "WRITE TAG")?;
        sent += p::CHUNK;
    }
    let r = l.ok(p::CMD_FW_END, &[], 10 * SEC, "END")?;
    if r.len() < 8 {
        return Err("END 응답이 짧다".into());
    }
    let size = u32::from_le_bytes([r[0], r[1], r[2], r[3]]) as usize;
    let crc = u32::from_le_bytes([r[4], r[5], r[6], r[7]]);
    let host = if is_fw {
        p::crc32(&t.image[p::TAG_SIZE..(p::TAG_SIZE + size).min(t.image.len())])
    } else {
        p::crc32(&t.image[..size.min(t.image.len())])
    };
    c.log(format!(
        "{}: {} KB 보냄, 확인 {size} B crc {crc:08X} (PC {host:08X}) {}",
        t.name,
        sent / 1024,
        if crc == host { "OK" } else { "FAIL" }
    ));
    if crc != host {
        return Err(format!("{}: CRC 가 다르다", t.name));
    }
    Ok(())
}

/// 펌웨어 · 글꼴 (부트로더) 다음에 무선 모듈 (앱).
fn run(job: &Job, sink: Sink) -> Result<String, String> {
    if let Some(m) = &job.module {
        p::rf_image_version(m)?; // 잘못 고른 파일이면 아무것도 시작하기 전에 멈춘다
    }
    let fw = job.app.is_some() || job.asset.is_some();
    let mut out = Vec::new();
    if fw || job.module.is_none() {
        out.push(run_fw(job, &Ctx { sink, part: (0.0, if job.module.is_some() { 0.5 } else { 1.0 }) })?);
    }
    if let Some(m) = &job.module {
        let part = if fw { (0.5, 0.5) } else { (0.0, 1.0) };
        out.push(run_module(m, job, &Ctx { sink, part }).map_err(|e| match out.first() {
            Some(done) => format!("{e}  (펌웨어 · 글꼴은 됐다: {done})"),
            None => e,
        })?);
    }
    Ok(out.join(" · "))
}

/// 무선 모듈 굽기 (펌웨어 `tools/rf.py flash` 와 같음): 이미지를 앱에 모두 보내면 앱이 SWD 로 다른 4 KB 만 쓴다.
fn run_module(img: &[u8], job: &Job, c: &Ctx) -> Result<String, String> {
    let port = find_data_port(&[p::PID_APP, p::PID_BOOT]).ok_or(USB_NEEDED)?;
    let mut l = Link::open(&port)?;
    let mut b = l.board()?;
    if b.info.is_boot() {
        return Err("무선 모듈은 앱이 돌 때만 굽는다 — 기기가 부트로더에 있다 (펌웨어를 같이 보내거나 RESET)".into());
    }
    app_state(&mut l, &mut b)?;
    let Some(now) = b.module.clone() else {
        return Err("기기 펌웨어가 무선 모듈 굽기 (V261224R12) 전이다 — 펌웨어부터 올린다".into());
    };
    c.board(b.clone());
    let ver = p::rf_image_version(img)?;
    let ver = if ver.is_empty() { "판 모름".to_string() } else { ver };
    let old = if now.state == p::RfInfo::READY { now.version.clone() } else { "답 없음".into() };
    c.log(format!("module: 기기 {old} · 파일 {ver} ({} KB)", img.len() / 1024));
    if job.check_only {
        c.progress(1.0, "견주기 끝");
        let same = if old == ver { "판이 같다" } else { "판이 다르다" };
        return Ok(format!("module {old} → {ver}: {same} (내용은 구울 때 4 KB 마다 견준다)"));
    }

    let fail = |e: u16| {
        let hint = match e {
            0x0070 => " — 모듈이 답하지 않는다 (SWD)",
            p::ERR_RF_LOCKED => " — 모듈에 보호가 걸려 있다. 전체를 지우고 굽기를 켜야 한다",
            0x0072 => " — nRF52840 이미지가 아니다",
            0x0073 => " — 이미 굽는 중이다. 잠시 뒤 다시",
            0x0074 => " — 쓰기 실패. 다시 구우면 된다",
            0x0075 => " — 구웠지만 모듈이 답하지 않는다 (다른 펌웨어인가)",
            _ => "",
        };
        if e == p::ERR_RF_LOCKED {
            (c.sink)(Msg::ModuleLocked);
        }
        Err(format!("무선 모듈: err 0x{e:04X} {}{hint}", p::err_name(e)))
    };
    // 1. 보내기 (기기 PSRAM 에 모은다)
    let max = p::DevInfo::parse(&l.ok(p::CMD_DEV_INFO, &[], 2 * SEC, "DEV_INFO")?)?.max_data as usize;
    let piece = max.clamp(68, 1024) - 4;
    let mut d = (img.len() as u32).to_le_bytes().to_vec();
    d.extend_from_slice(&p::crc32(img).to_le_bytes());
    d.extend_from_slice(&p::RF_CHIP_NRF52840.to_le_bytes());
    d.extend_from_slice(&(if job.unlock { p::RF_UNLOCK } else { 0 }).to_le_bytes());
    let r = l.request(p::CMD_RF_BEGIN, &d, 5 * SEC)?;
    if r.err != 0 {
        return fail(r.err);
    }
    let n = img.len().div_ceil(piece);
    let mut err = 0u16;
    let r = l.pipe(
        p::CMD_RF_DATA,
        n,
        5 * SEC,
        &mut |i| {
            let off = i * piece;
            let mut d = (off as u32).to_le_bytes().to_vec();
            d.extend_from_slice(&img[off..(off + piece).min(img.len())]);
            d
        },
        &mut |i, r| {
            if r.err != 0 {
                err = r.err;
                return Err(String::new());
            }
            if i % 16 == 0 {
                c.progress(0.15 * (i + 1) as f32 / n as f32, "module 보내기");
            }
            Ok(())
        },
    );
    if let Err(e) = r {
        let _ = l.request(p::CMD_RF_ABORT, &[], 2 * SEC);
        return if err != 0 { fail(err) } else { Err(e) };
    }
    // 2. 굽기 — 여기부터는 선이 빠져도 기기가 끝까지 한다
    let r = l.request(p::CMD_RF_END, &[], 10 * SEC)?;
    if r.err != 0 {
        return fail(r.err);
    }
    let t0 = Instant::now();
    let st = loop {
        let s = p::RfStat::parse(&l.ok(p::CMD_RF_STAT, &[], 10 * SEC, "RF_STAT")?)?;
        match s.phase {
            p::RfStat::WRITE => c.progress(0.15 + 0.8 * s.percent as f32 / 100.0, format!("module 쓰기 {} % ({} / {} 페이지 다름)", s.percent, s.written, s.pages)),
            p::RfStat::BOOT => c.progress(0.96, "모듈이 다시 뜨기를 기다리는 중"),
            _ => break s,
        }
        if t0.elapsed() > 120 * SEC {
            return Err("무선 모듈: 120 초가 지나도 끝나지 않았다".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    app_state(&mut l, &mut b)?;
    if st.phase != p::RfStat::DONE {
        c.board(b);
        return fail(st.err);
    }
    let new = b.module.as_ref().map(|i| i.version.clone()).unwrap_or_default();
    c.board(b);
    c.log(format!("module: {} / {} 페이지 씀, {:.1} s, 지금 {new}", st.written, st.pages, st.ms as f32 / 1000.0));
    c.progress(1.0, "끝");
    Ok(if st.written == 0 { "무선 모듈도 같다".into() } else { format!("무선 모듈 {new} 됨") })
}

fn run_fw(job: &Job, c: &Ctx) -> Result<String, String> {
    let mut targets = Vec::new();
    if let Some(img) = &job.app {
        p::AppTag::parse(img)?;
        targets.push(Target { name: "firmware", target: p::TARGET_FW, image: img });
    }
    if let Some(img) = &job.asset {
        p::AssetHead::parse(img)?;
        targets.push(Target { name: "fonts", target: p::TARGET_ASSET, image: img });
    }
    if targets.is_empty() {
        return Err("보낼 파일이 없다".into());
    }

    let port = find_data_port(&[p::PID_APP, p::PID_BOOT]).ok_or(USB_NEEDED)?;
    let mut l = Link::open(&port)?;
    let mut b = l.board()?;
    app_state(&mut l, &mut b)?;
    c.log(format!("연결: {port}  {} {} [{}]", b.info.name, b.info.version, if b.info.is_boot() { "BOOT" } else { "APP" }));
    c.board(b.clone());

    // 1. 견주기 (앱이 돌고 있으면 앱에서)
    c.progress(0.02, "견주는 중");
    let mut todo: Option<Vec<(usize, Vec<usize>)>> = Some(Vec::new());
    for (i, t) in targets.iter().enumerate() {
        match changed_blocks(&mut l, t, job.full)? {
            None => {
                todo = None;
                break;
            }
            Some(bl) => {
                c.log(format!("{}: 바뀐 블록 {}/{}", t.name, bl.len(), t.image.len().div_ceil(p::BLOCK)));
                if !bl.is_empty() {
                    todo.as_mut().unwrap().push((i, bl));
                }
            }
        }
    }
    if todo.as_ref().is_some_and(|t| t.is_empty()) {
        c.progress(1.0, "바뀐 것이 없다");
        return Ok("펌웨어 · 글꼴은 이미 같다".into());
    }
    if job.check_only {
        c.progress(1.0, "견주기 끝");
        return Ok(match &todo {
            Some(t) => format!("바뀐 것: {}", t.iter().map(|(i, bl)| format!("{} {} 블록", targets[*i].name, bl.len())).collect::<Vec<_>>().join(" · ")),
            None => "앱이 블록 견주기를 모른다 — 업데이트하면 부트로더에서 견준다".into(),
        });
    }

    // 2. 부트로더로
    if !b.info.is_boot() {
        c.progress(0.05, "부트로더로 바꾸는 중");
        l.ok(p::CMD_FW_UPDATE, &[], 2 * SEC, "FW_UPDATE")?;
        drop(l);
        std::thread::sleep(Duration::from_millis(300));
        let port = wait_port(&[p::PID_BOOT], Duration::from_secs(20)).ok_or("부트로더 포트 (CAFE:4D43) 가 나타나지 않았다")?;
        l = Link::open(&port)?;
        let bb = l.board()?;
        if !bb.info.is_boot() {
            return Err("부트로더로 넘어가지 않았다".into());
        }
        c.log(format!("부트로더: {} {}", bb.info.name, bb.info.version));
        c.board(bb);
    }
    let todo = match todo {
        Some(t) => t,
        None => {
            let mut t = Vec::new();
            for (i, tg) in targets.iter().enumerate() {
                let bl = changed_blocks(&mut l, tg, job.full)?.unwrap_or_default();
                if !bl.is_empty() {
                    t.push((i, bl));
                }
            }
            t
        }
    };

    // 3. 쓰기
    let total: usize = todo.iter().map(|(_, bl)| bl.len()).sum::<usize>().max(1);
    let mut done = 0usize;
    for (i, bl) in &todo {
        let base = 0.08 + 0.82 * done as f32 / total as f32;
        let span = 0.82 * bl.len() as f32 / total as f32;
        write_target(&mut l, &targets[*i], bl, c, base, span)?;
        done += bl.len();
    }

    // 4. 앱으로
    c.progress(0.92, "앱으로 돌아가는 중");
    l.ok(p::CMD_FW_JUMP, &[], 2 * SEC, "JUMP")?;
    drop(l);
    std::thread::sleep(Duration::from_millis(300));
    let port = wait_port(&[p::PID_APP], Duration::from_secs(20)).ok_or("앱 포트 (CAFE:4D42) 가 나타나지 않았다")?;
    let mut l = Link::open(&port)?;
    let mut b = l.board()?;
    app_state(&mut l, &mut b)?;
    let s = format!("{} {}", b.info.name, b.info.version);
    c.log(format!("앱: {s}"));
    c.board(b);
    c.progress(1.0, "끝");
    Ok(format!("업데이트 끝 — {s}"))
}

/// 61 파일 · 게임 명령 (창 없이 시험). 해당 없으면 None.
fn files_cli(sub: &str, args: &[String], ble: bool) -> Option<Result<String, String>> {
    use crate::devfiles as f;
    if !matches!(sub, "hw" | "games" | "install" | "game-rm" | "save-get" | "save-put" | "save-del" | "get" | "store" | "run" | "shot") {
        return None;
    }
    let run = || -> Result<String, String> {
        let mut l = if ble {
            Link::open_within(crate::ble::PREFIX, BLE_FIND)?
        } else {
            Link::open(&find_data_port(&[p::PID_APP]).ok_or("기기 (앱) 를 찾지 못했다 (무선이면 --ble)")?)?
        };
        let i = f::dev_info(&mut l)?;
        let arg = |n: usize| args.get(n).cloned().ok_or_else(|| format!("{sub}: 인자가 모자란다"));
        // --to sd | flash | ram (펌웨어 64, 없으면 SD · 실행은 자리 지정 없음)
        let to = match args.iter().position(|a| a == "--to") {
            Some(k) => Some(args.get(k + 1).and_then(|v| f::Target::parse(&v.to_ascii_uppercase())).ok_or("--to sd | flash | ram")?),
            None => None,
        };
        match sub {
            "games" => {
                let g = f::game_list(&mut l)?;
                let mut s = format!("{} {} · SD {} KB free · {} games\n", i.model, i.version, i.sd_free_kb, g.len());
                for g in g {
                    s += &format!(
                        "{:8} {:12} {:10} {:>9} B  save {:>6}  {}{}\n",
                        if g.builtin {
                            "builtin"
                        } else if matches!(g.version.as_str(), "GB" | "GBC") {
                            "gb-rom"
                        } else if g.place == p::WHERE_FLASH {
                            "flash"
                        } else {
                            "sd"
                        },
                        g.id,
                        g.version,
                        g.size,
                        if g.has_save { g.save_size.to_string() } else { "-".into() },
                        g.title,
                        if g.running { "  (running)" } else { "" }
                    );
                }
                Ok(s)
            }
            "install" => {
                let pr = crate::project::Project::open(std::path::Path::new(&arg(0)?))?;
                let files = f::project_files(&pr);
                let t = to.unwrap_or(f::Target::Sd);
                let sizes: Vec<(String, u64)> = files.iter().map(|(r, d)| (r.clone(), d.len() as u64)).collect();
                let store = if t == f::Target::Sd { None } else { Some(f::store_info(&mut l)?) };
                if let Some(w) = f::fit(t, &pr.cart.id, &sizes, store.as_ref()) {
                    return Err(format!("넣을 수 없다: {w}"));
                }
                let dir = t.path(&pr.cart.id);
                let t0 = Instant::now();
                let mut last = 0.0f32;
                let r = f::install(&mut l, &dir, &files, &mut |x, s| {
                    if x - last >= 0.1 || x >= 1.0 {
                        last = x;
                        println!("  {:3.0}% {s}", x * 100.0);
                    }
                })?;
                Ok(format!(
                    "{dir}: 보냄 {} ({} B), 같음 {}, 지움 {} — {:.1} s",
                    r.sent,
                    r.bytes,
                    r.same,
                    r.removed,
                    t0.elapsed().as_secs_f32()
                ))
            }
            "game-rm" => {
                let id = arg(0)?;
                f::game_rm(&mut l, &id, args.iter().any(|a| a == "--keep-save"), to.map(|t| t.place()))?;
                Ok(format!("{id} 지움"))
            }
            "hw" => {
                let mut s = format!(
                    "{} {} · model {} · board rev {} ({}) · serial {} · flags 0x{:08X} [{}]\n",
                    i.model,
                    i.version,
                    i.model_id,
                    i.hw_rev,
                    p::hw_rev_src_name(i.hw_rev_src),
                    if i.serial.is_empty() { "-" } else { &i.serial },
                    i.flags,
                    crate::info_ui::features(&i).join(" ")
                );
                if !i.has(p::DEV_FLAG_HW_INFO) {
                    return Ok(s + "기기 펌웨어가 DEV_HW (펌웨어 66) 전이다");
                }
                let h = f::dev_hw(&mut l)?;
                for pt in &h.parts {
                    s += &format!("{:9} {:8} {:14} chip {:<3} {}\n", pt.kind_name(), pt.state_name(), pt.name, pt.chip, pt.attr_text());
                }
                Ok(s)
            }
            "shot" => {
                let out = arg(0)?;
                let fb = f::shot(&mut l)?;
                std::fs::write(&out, f::shot_png(&fb)?).map_err(|e| e.to_string())?;
                Ok(format!("화면 → {out}"))
            }
            "store" => {
                let s = f::store_info(&mut l)?;
                Ok(format!(
                    "flash {} free of {} (largest {}) · {} games · stage max {} · ram {} / {}{}",
                    f::mb(s.flash_free as u64),
                    f::mb(s.flash_total as u64),
                    f::mb(s.flash_max as u64),
                    s.flash_games,
                    f::mb(s.stage_max as u64),
                    f::mb(s.ram_used as u64),
                    f::mb(s.ram_max as u64),
                    if s.ram_loaded { format!(" ({})", s.ram_dir) } else { String::new() }
                ))
            }
            "run" => {
                let id = args.first().filter(|a| !a.starts_with("--")).cloned().unwrap_or_default();
                f::run(&mut l, &id, to.map(|t| t.place()))?;
                Ok(format!("▶ {id}"))
            }
            "save-get" => {
                let (id, out) = (arg(0)?, arg(1)?);
                let d = f::save_get(&mut l, &id)?.ok_or("저장이 없다")?;
                std::fs::write(&out, &d).map_err(|e| e.to_string())?;
                Ok(format!("{id}: {} B → {out}", d.len()))
            }
            "save-put" => {
                let (id, file) = (arg(0)?, arg(1)?);
                let d = std::fs::read(&file).map_err(|e| format!("{file}: {e}"))?;
                f::save_put(&mut l, &id, &d)?;
                Ok(format!("{id}: {} B 보냄", d.len()))
            }
            "save-del" => {
                let id = arg(0)?;
                f::save_del(&mut l, &id)?;
                Ok(format!("{id}: 저장 지움"))
            }
            _ => {
                let (path, out) = (arg(0)?, arg(1)?);
                let d = f::get(&mut l, &path)?;
                std::fs::write(&out, &d).map_err(|e| e.to_string())?;
                Ok(format!("{path}: {} B → {out}", d.len()))
            }
        }
    };
    Some(run())
}

/// 글꼴 자산 묶음의 버전 · 꼬리표 (mkasset.py 기본과 같게 — 같은 글꼴이면 펌웨어 빌드의 asset.bin 과 같은 바이트).
pub const ASSET_VER: u32 = 1;
pub const ASSET_TAG: &str = "fonts";

/// Studio 에 든 글꼴 (`runtime/fonts`, 시뮬레이터가 쓰는 것과 같은 파일) 로 M42A 를 만든다.
/// 펌웨어는 이 이름들 (galmuri9 · galmuri11 · galmuri11b · neodgm) 을 자산에서 찾는다.
pub fn builtin_asset() -> Result<Vec<u8>, String> {
    p::build_asset(mono42_runtime_sys::BUILTIN_FONTS, ASSET_VER, ASSET_TAG)
}

/// 묶음 한 줄 설명: "M42A fonts · 4 items · 1556 KB · ver 1 · crc …".
pub fn asset_desc(b: &[u8]) -> Result<String, String> {
    let h = p::AssetHead::parse(b)?;
    Ok(format!("M42A {} · {} items · {} KB · ver {} · crc {:08X}", h.tag, h.count, b.len() / 1024, h.ver, h.crc))
}

/// `mono42-studio asset OUT.bin [FONT.m42f ...] [--ver N] [--tag T]` — 항목 이름은 파일 이름에서 확장자를 뺀 것.
pub fn asset_cli(args: &[String]) -> Result<String, String> {
    let usage = "asset OUT.bin [FONT.m42f ...] [--ver N] [--tag TEXT]   (파일이 없으면 Studio 내장 글꼴)";
    let mut out = None;
    let mut files = Vec::new();
    let (mut ver, mut tag) = (ASSET_VER, ASSET_TAG.to_string());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--ver" => ver = it.next().and_then(|v| v.parse().ok()).ok_or(usage)?,
            "--tag" => tag = it.next().ok_or(usage)?.clone(),
            _ if out.is_none() => out = Some(a.clone()),
            _ => files.push(a.clone()),
        }
    }
    let out = out.ok_or(usage)?;
    let b = if files.is_empty() && ver == ASSET_VER && tag == ASSET_TAG {
        builtin_asset()?
    } else if files.is_empty() {
        p::build_asset(mono42_runtime_sys::BUILTIN_FONTS, ver, &tag)?
    } else {
        let mut items = Vec::new();
        for f in &files {
            let path = std::path::Path::new(f);
            let name = path.file_stem().and_then(|s| s.to_str()).ok_or(format!("{f}: 이름"))?.to_string();
            items.push((name, std::fs::read(path).map_err(|e| format!("{f}: {e}"))?));
        }
        let refs: Vec<(&str, &[u8])> = items.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
        p::build_asset(&refs, ver, &tag)?
    };
    std::fs::write(&out, &b).map_err(|e| format!("{out}: {e}"))?;
    let names: Vec<String> = p::asset_items(&b).into_iter().map(|(n, l)| format!("{n} {l}")).collect();
    Ok(format!("{} -> {out}\n  {}", asset_desc(&b)?, names.join("\n  ")))
}

/// 근처의 BLE 기기 (4 초 찾기).
fn ble_cli() -> Result<String, String> {
    crate::ble::scan(4 * SEC);
    std::thread::sleep(Duration::from_millis(3800));
    let (v, err) = crate::ble::list();
    if let Some(e) = err {
        return Err(e);
    }
    if v.is_empty() {
        return Err("BLE 로 보이는 MONO42 가 없다 — 기기의 무선을 켠다 (런처 위에서 쓸어내리기 ▸ 무선)".into());
    }
    Ok(v.iter().map(|f| {
        let mac = crate::ble::mac(&f.port).map_or("-".into(), |m| crate::ble::mac_text(&m));
        format!("{}  {mac}  {}  {}", f.name, f.port, f.rssi.map_or("-".into(), |r| format!("{r} dBm")))
    }).collect::<Vec<_>>().join("\n"))
}

/// `mono42-studio device info | check | update [--fw FILE] [--fonts FILE|builtin] [--full]`.
pub fn cli(args: &[String]) -> Result<String, String> {
    let usage = "device info | check | update [--fw mono42-fw-app.bin] [--fonts asset.bin|builtin] [--full] [--module zephyr.bin [--unlock]]\n\
                 device update --latest   GitHub 의 최신 릴리스 (펌웨어 · 글꼴 · 무선 모듈) · device release   최신 릴리스 보기\n\
                 device setup             새 보드 세팅 (부트로더 → 펌웨어 → 글꼴 → 공장 설정 → 무선 모듈 → 부품 점검). 고르기: --only boot,…\n\
                 device hw | games | store | install PROJECT_DIR [--to sd|flash|ram] | run [ID] [--to …] | game-rm ID [--keep-save] [--to …] | save-get ID OUT | save-put ID FILE | save-del ID | get PATH OUT | shot OUT.png\n\
                 device ble            BLE 로 보이는 기기\n\
                 device --ble …        USB 대신 BLE 로 (check · update 는 USB 만)";
    let ble = args.iter().any(|a| a == "--ble");
    let args: Vec<String> = args.iter().filter(|a| *a != "--ble").cloned().collect();
    let sub = args.first().ok_or(usage)?.as_str();
    if let Some(r) = files_cli(sub, &args[1..], ble) {
        return r;
    }
    if sub == "ble" {
        return ble_cli();
    }
    if sub == "setup" {
        return if ble { Err("새 보드 세팅은 USB 케이블로만 된다".into()) } else { crate::setup::cli(&args[1..]) };
    }
    if sub == "release" {
        let r = crate::release::latest()?;
        let files: Vec<String> = r.files.iter().map(|f| format!("{:9} {:11} {:>8} B  {}", f.kind, f.version, f.size, f.name)).collect();
        return Ok(format!("{} ({})\n{}", r.version, r.date, files.join("\n")));
    }
    if ble && sub != "info" {
        return Err("펌웨어 · 글꼴 업데이트는 USB 케이블로만 된다".into());
    }
    let mut job = Job::default();
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--fw" => job.app = Some(std::fs::read(it.next().ok_or(usage)?).map_err(|e| format!("--fw: {e}"))?),
            "--fonts" => {
                let f = it.next().ok_or(usage)?;
                job.asset = Some(if f == "builtin" {
                    builtin_asset()?
                } else {
                    std::fs::read(f).map_err(|e| format!("--fonts: {e}"))?
                });
            }
            "--full" => job.full = true,
            "--module" => job.module = Some(std::fs::read(it.next().ok_or(usage)?).map_err(|e| format!("--module: {e}"))?),
            "--unlock" => job.unlock = true,
            "--latest" => {
                let r = crate::release::latest()?;
                println!("GitHub {} ({})", r.version, r.date);
                let load = |kind: &str| -> Result<Option<Vec<u8>>, String> {
                    let Some(f) = r.file(kind) else { return Ok(None) };
                    let path = crate::release::get(&r, f)?;
                    std::fs::read(&path).map(Some).map_err(|e| format!("{}: {e}", path.display()))
                };
                (job.app, job.asset, job.module) = (load("firmware")?, load("fonts")?, load("module")?);
            }
            _ => return Err(usage.into()),
        }
    }
    let last = std::cell::RefCell::new(String::new());
    let print = |m: Msg| match m {
        Msg::Log(s) => println!("{s}"),
        Msg::Progress(f, s) => {
            let line = format!("  {:3.0}% {s}", f * 100.0);
            if *last.borrow() != line {
                println!("{line}");
                *last.borrow_mut() = line;
            }
        }
        _ => {}
    };
    match sub {
        "info" => {
            let b = if ble { Link::open_within(crate::ble::PREFIX, BLE_FIND)?.board()? } else { probe_now()? };
            let i = &b.info;
            Ok(format!(
                "port {}\n{} {} [{}] cmd_ver {}\nfirmware {} · {} B · crc {:08X}\nboot 0x{:08X} {} KB · app 0x{:08X} max {} KB · fonts 0x{:08X} {} KB\nmodule {}",
                b.port,
                i.name,
                i.version,
                if i.is_boot() { "BOOT" } else { "APP" },
                i.cmd_ver,
                if b.version.img_type == 0 { "none".to_string() } else { b.version.version.clone() },
                b.version.fw_size,
                b.version.fw_crc,
                i.boot_addr,
                i.boot_size / 1024,
                i.firm_addr,
                i.max_fw_size / 1024,
                i.data_addr,
                i.data_size / 1024,
                b.module.as_ref().map_or("-".into(), module_text)
            ))
        }
        "check" | "update" => {
            job.check_only = sub == "check";
            update_now(&job, &print)
        }
        _ => Err(usage.into()),
    }
}
