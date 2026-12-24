//! 새 보드 세팅: 부트로더 → 펌웨어 · 글꼴 → 공장 설정 → 무선 모듈 → 부품 점검 (docs/14-device-update.md 「새 보드 세팅」).
//!
//! 부트로더만 길이 다르다: RP2350 롬이 만드는 드라이브 (BOOT 를 누른 채 RESET, 또는 1200 bps 터치) 에 UF2 를 쓴다.
//! 나머지는 업데이트 창과 같은 코드 (`device::update_now`) 를 쓴다.

use crate::device::{self, Board, BoardPorts, Job, Link, Msg};
use mono42_proto as p;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 세팅의 단계 (하는 차례).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Boot,
    Firmware,
    Fonts,
    Factory,
    Module,
    Parts,
}

impl Step {
    pub const ALL: [Step; 6] = [Step::Boot, Step::Firmware, Step::Fonts, Step::Factory, Step::Module, Step::Parts];

    pub fn name(self) -> &'static str {
        ["Bootloader", "Firmware", "Fonts", "Factory", "Wireless", "Parts check"][self as usize]
    }
}

/// 공장 설정 (플래시 끝 4 KB, 펌웨어 66 7절).
#[derive(Debug, Clone)]
pub struct Factory {
    pub model: u16,
    pub rev: u8,
    pub serial: String,
    /// 이미 있는 기록도 바꾼다 (아니면 있는 것을 둔다)
    pub replace: bool,
}

/// 할 일. None 인 단계는 건너뛴다.
#[derive(Default)]
pub struct Plan {
    /// 부트로더 UF2 파일 그대로
    pub boot: Option<Vec<u8>>,
    pub app: Option<Vec<u8>>,
    pub fonts: Option<Vec<u8>>,
    pub factory: Option<Factory>,
    pub module: Option<Vec<u8>>,
    pub unlock: bool,
    pub parts: bool,
}

pub enum Out {
    /// 단계 시작
    Run(Step),
    /// 단계 끝: Ok(짧은 글) / Err(까닭)
    Step(Step, Result<String, String>),
    Dev(Msg),
}

/// 지금 PC 에 보이는 것.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    None,
    /// 둘 넘게 보인다 — 어느 것에 쓸지 알 수 없어 하지 않는다
    Many,
    /// RP2350 롬의 드라이브 (BOOTSEL)
    Drive(PathBuf),
    Port(BoardPorts),
}

/// 기기에서 읽은 것 (앱이 돌 때 모두).
#[derive(Debug, Clone)]
pub struct State {
    pub board: Board,
    /// 앱이 돌 때만
    pub info: Option<p::DevInfo>,
    /// 부트로더가 릴리스 것과 같은가 (이미지를 주었을 때)
    pub boot_same: Option<bool>,
}

/// 시리얼 포트를 한 번에 하나만 쓴다 (살펴보는 스레드와 세팅).
pub static BUS: Mutex<()> = Mutex::new(());

const SEC: Duration = Duration::from_secs(1);

/// RP2350 의 BOOTSEL 드라이브들. 이름은 바뀔 수 있어 `INFO_UF2.TXT` 로 본다.
fn drives() -> Vec<PathBuf> {
    let dirs = |base: &str| -> Vec<PathBuf> { std::fs::read_dir(base).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default() };
    let mounts: Vec<PathBuf> = if cfg!(target_os = "macos") {
        dirs("/Volumes")
    } else if cfg!(windows) {
        ('D'..='Z').map(|c| PathBuf::from(format!("{c}:\\"))).collect()
    } else {
        ["/media", "/run/media"].iter().flat_map(|b| dirs(b)).flat_map(|d| {
            let sub = dirs(&d.to_string_lossy());
            std::iter::once(d).chain(sub)
        }).collect()
    };
    mounts.into_iter().filter(|m| std::fs::read_to_string(m.join("INFO_UF2.TXT")).is_ok_and(|s| is_rp2350(&s))).collect()
}

fn is_rp2350(info: &str) -> bool {
    info.lines().any(|l| l.strip_prefix("Board-ID:").is_some_and(|v| v.trim().eq_ignore_ascii_case("RP2350")))
}

pub fn find() -> Found {
    let (mut d, mut b) = (drives(), device::boards());
    match (d.len(), b.len()) {
        (0, 0) => Found::None,
        (1, 0) => Found::Drive(d.remove(0)),
        (0, 1) => Found::Port(b.remove(0)),
        _ => Found::Many,
    }
}

/// 붙어 있는 보드의 상태. `boot` = 견줄 부트로더 (UF2 를 편 것).
pub fn read(port: &str, boot: Option<&[u8]>) -> Result<State, String> {
    let mut l = Link::open(port)?;
    let mut board = l.board()?;
    device::app_state(&mut l, &mut board)?;
    let info = if board.info.is_boot() { None } else { Some(dev_info(&mut l)?) };
    let boot_same = match boot {
        Some(b) => device::boot_same(&mut l, b)?,
        None => None,
    };
    Ok(State { board, info, boot_same })
}

fn dev_info(l: &mut Link) -> Result<p::DevInfo, String> {
    p::DevInfo::parse(&l.ok(p::CMD_DEV_INFO, &[], 2 * SEC, "DEV_INFO")?)
}

/// 세팅을 차례로 한다. 한 단계가 실패하면 거기서 멈춘다 (다시 하면 남은 것부터 하면 된다).
pub fn run(plan: &Plan, out: &dyn Fn(Out)) -> Result<String, String> {
    let _bus = BUS.lock().unwrap_or_else(|e| e.into_inner());
    let t0 = Instant::now();
    // 파일이 틀렸으면 아무것도 쓰기 전에 멈춘다
    if let Some(b) = &plan.boot {
        p::boot_uf2(b)?;
    }
    if let Some(a) = &plan.app {
        p::AppTag::parse(a)?;
    }
    if let Some(a) = &plan.fonts {
        p::AssetHead::parse(a)?;
    }
    if let Some(m) = &plan.module {
        p::rf_image_version(m)?;
    }
    if let Some(f) = &plan.factory {
        p::factory_record(f.model, f.rev, &f.serial, 0)?;
    }
    if find() == Found::Many {
        return Err("RP2350 보드가 둘 넘게 보인다 — 세팅할 것 하나만 꽂는다".into());
    }
    let sink = |m: Msg| out(Out::Dev(m));
    let step = |s: Step, f: &dyn Fn() -> Result<String, String>| -> Result<(), String> {
        out(Out::Run(s));
        let r = f();
        out(Out::Step(s, r.clone()));
        r.map(|_| ()).map_err(|e| format!("{}: {e}", s.name()))
    };

    if let Some(b) = &plan.boot {
        step(Step::Boot, &|| put_boot(b, &sink))?;
    }
    // 펌웨어와 글꼴은 한 번에 (부트로더에 한 번만 들어간다)
    let fw: Vec<Step> = [(Step::Firmware, plan.app.is_some()), (Step::Fonts, plan.fonts.is_some())].into_iter().filter(|x| x.1).map(|x| x.0).collect();
    if let Some(&last) = fw.last() {
        let job = Job { app: plan.app.clone(), asset: plan.fonts.clone(), ..Default::default() };
        if fw.len() > 1 {
            out(Out::Run(fw[0]));
        }
        step(last, &|| {
            let r = device::update_now(&job, &sink).map(|_| "ok".to_string());
            if fw.len() > 1 {
                out(Out::Step(fw[0], r.clone()));
            }
            r
        })?;
    }
    if let Some(f) = &plan.factory {
        step(Step::Factory, &|| put_factory(f, &sink))?;
    }
    if let Some(m) = &plan.module {
        let job = Job { module: Some(m.clone()), unlock: plan.unlock, ..Default::default() };
        step(Step::Module, &|| device::update_now(&job, &sink).map(|_| "ok".into()))?;
    }
    if plan.parts {
        step(Step::Parts, &|| parts(&sink))?;
    }
    Ok(format!("끝 ({:.1} s)", t0.elapsed().as_secs_f32()))
}

/// BOOTSEL 드라이브로 보내고 (필요하면 1200 bps 터치) UF2 를 쓴 뒤, 다시 뜨면 읽어서 견준다.
fn put_boot(uf2: &[u8], sink: device::Sink) -> Result<String, String> {
    let (image, ver) = p::boot_uf2(uf2)?;
    let prog = |f: f32, s: &str| sink(Msg::Progress(f, s.into()));
    let drive = match find() {
        Found::Drive(d) => d,
        Found::Port(b) => {
            prog(0.1, "BOOTSEL 로 바꾸는 중");
            touch_1200(b.cli.as_ref().unwrap_or(&b.data));
            wait(15 * SEC, || match find() {
                Found::Drive(d) => Some(d),
                _ => None,
            })
            .ok_or("RP2350 드라이브가 나타나지 않았다 — BOOT 를 누른 채 RESET 을 누른다")?
        }
        Found::None => return Err("보드가 보이지 않는다 — USB 를 꽂고 BOOT 를 누른 채 RESET 을 누른다".into()),
        Found::Many => return Err("RP2350 보드가 둘 넘게 보인다 — 하나만 꽂는다".into()),
    };
    sink(Msg::Log(format!("bootloader: {ver} → {}", drive.display())));
    prog(0.3, "부트로더 쓰는 중");
    // 롬은 마지막 블록을 받자마자 다시 켠다 → 쓰기 · 닫기의 오류는 정상일 수 있다. 다시 떴는지로 판단한다
    let wrote = write_file(&drive.join("MONO42.UF2"), uf2);
    prog(0.6, "다시 켜지기를 기다리는 중");
    let port = wait(20 * SEC, || match find() {
        Found::Port(b) => Some(b.data),
        _ => None,
    })
    .ok_or_else(|| match wrote {
        Err(e) => format!("드라이브에 쓰지 못했다: {e}"),
        Ok(()) => "쓴 뒤 보드가 다시 나타나지 않았다 — RESET 을 누르거나 USB 를 다시 꽂는다".into(),
    })?;
    prog(0.9, "확인하는 중");
    let s = read(&port, Some(&image))?;
    sink(Msg::Board(s.board));
    match s.boot_same {
        Some(true) => Ok(ver),
        Some(false) => Err("기기에 든 부트로더가 보낸 것과 다르다 — 다시 한다".into()),
        None => Ok(format!("{ver} (확인 못 함)")), // 옛 앱
    }
}

fn write_file(path: &Path, d: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(d)?;
    f.sync_all()
}

/// 1200 bps 로 열고 DTR 을 내리면 펌웨어 · 부트로더가 BOOTSEL 로 간다. 포트가 사라지며 나는 오류는 정상이다.
fn touch_1200(port: &str) {
    if let Ok(mut s) = serialport::new(port, 1200).timeout(Duration::from_millis(200)).open() {
        let _ = s.write_data_terminal_ready(true);
        std::thread::sleep(Duration::from_millis(50));
        let _ = s.write_data_terminal_ready(false);
    }
}

fn wait<T>(timeout: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let t0 = Instant::now();
    while t0.elapsed() < timeout {
        if let Some(v) = f() {
            return Some(v);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

/// 앱에 붙는다 (부트로더면 오류).
fn open_app() -> Result<Link, String> {
    let port = device::find_data_port(&[p::PID_APP]).ok_or("앱이 돌고 있지 않다 — 펌웨어를 같이 고른다")?;
    Link::open(&port)
}

fn put_factory(f: &Factory, sink: device::Sink) -> Result<String, String> {
    let mut l = open_app()?;
    let i = dev_info(&mut l)?;
    if i.hw_rev_src == 3 && !f.replace {
        sink(Msg::Log(format!("factory: 있는 기록을 둔다 (model {} rev {} '{}')", i.model_id, i.hw_rev, i.serial)));
        return Ok("kept".into());
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
    l.ok(p::CMD_DEV_HW_SET, &p::factory_record(f.model, f.rev, &f.serial, now)?, 3 * SEC, "DEV_HW_SET")?;
    let i = dev_info(&mut l)?;
    if (i.hw_rev_src, i.model_id, i.hw_rev, i.serial.as_str()) != (3, f.model, f.rev, f.serial.as_str()) {
        return Err("쓴 뒤 읽은 값이 다르다".into());
    }
    sink(Msg::Log(format!("factory: model {} rev {} '{}'", f.model, f.rev, f.serial)));
    Ok("ok".into())
}

/// 부품이 답하는지. SD 는 카드가 없어도 fail 로 오므로 알리기만 한다.
fn parts(sink: device::Sink) -> Result<String, String> {
    const SD: u8 = 9;
    let mut l = open_app()?;
    let mut b = l.board()?;
    device::app_state(&mut l, &mut b)?; // 무선 모듈을 찾을 때까지 기다린다
    let h = p::DevHw::parse(&l.ok(p::CMD_DEV_HW, &[], 2 * SEC, "DEV_HW")?)?;
    for x in &h.parts {
        sink(Msg::Log(format!("parts: {:9} {:14} {} {}", x.kind_name(), x.name, x.state_name(), x.attr_text())));
    }
    let failed = |sd: bool| h.parts.iter().filter(move |x| x.state == p::HW_STATE_FAIL && (x.kind == SD) == sd);
    let bad: Vec<String> = failed(false).map(|x| format!("{} ({})", x.kind_name(), x.name)).collect();
    if !bad.is_empty() {
        return Err(format!("답이 없는 부품: {}", bad.join(" · ")));
    }
    Ok(if failed(true).next().is_some() { "ok · no SD card" } else { "ok" }.into())
}

/// `mono42-studio device setup [--only boot,firmware,fonts,factory,module,parts] [--serial S] [--model N] [--rev N] [--replace] [--unlock]`
pub fn cli(args: &[String]) -> Result<String, String> {
    let usage = "device setup [--only boot,firmware,fonts,factory,module,parts] [--model 1] [--rev 1] [--serial S] [--replace] [--unlock]";
    let mut only: Option<String> = None;
    let mut fac = Factory { model: 1, rev: 1, serial: String::new(), replace: false };
    let mut unlock = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or(usage);
        match a.as_str() {
            "--only" => only = Some(val()?),
            "--model" => fac.model = val()?.parse().map_err(|_| usage)?,
            "--rev" => fac.rev = val()?.parse().map_err(|_| usage)?,
            "--serial" => fac.serial = val()?,
            "--replace" => fac.replace = true,
            "--unlock" => unlock = true,
            _ => return Err(usage.into()),
        }
    }
    const NAMES: [&str; 6] = ["boot", "firmware", "fonts", "factory", "module", "parts"];
    if only.as_ref().is_some_and(|o| o.split(',').any(|x| !NAMES.contains(&x))) {
        return Err(usage.into());
    }
    let on = |n: &str| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == n));
    let r = crate::release::latest()?;
    println!("GitHub {} ({})", r.version, r.date);
    let load = |kind: &str| -> Result<Option<Vec<u8>>, String> {
        if !on(kind) {
            return Ok(None);
        }
        let f = r.file(kind).ok_or(format!("릴리스에 {kind} 이 없다"))?;
        let path = crate::release::get(&r, f)?;
        std::fs::read(&path).map(Some).map_err(|e| format!("{}: {e}", path.display()))
    };
    let plan = Plan {
        boot: load("boot")?,
        app: load("firmware")?,
        fonts: load("fonts")?,
        factory: on("factory").then_some(fac),
        module: load("module")?,
        unlock,
        parts: on("parts"),
    };
    run(&plan, &|o| match o {
        Out::Run(s) => println!("[{}]", s.name()),
        Out::Step(s, Ok(t)) => println!("[{}] {t}", s.name()),
        Out::Dev(Msg::Log(s)) => println!("  {s}"),
        _ => {}
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn drive_is_rp2350_only() {
        assert!(super::is_rp2350("UF2 Bootloader v1.0\r\nModel: Raspberry Pi RP2350\r\nBoard-ID: RP2350\r\n"));
        assert!(!super::is_rp2350("UF2 Bootloader v3.0\r\nModel: Raspberry Pi RP2\r\nBoard-ID: RPI-RP2\r\n"));
        assert!(!super::is_rp2350(""));
    }
}
