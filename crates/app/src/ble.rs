//! 기기 BLE 연결 (펌웨어 35, mono42 `firmware/docs/35-ble.md` 14절): 찾기 · 붙기 · 바이트 주고받기.
//!
//! CDC 1 과 똑같은 `02 FD` 패킷이 특성 둘 (쓰기 · 알림) 로 오간다. 여기는 바이트만 나르고, 패킷은 `device::Link` 가 만든다.
//! btleplug 은 비동기라 tokio 를 뒤에서 하나 돌리고, 밖으로는 직렬 포트처럼 막히는 read · write 로 보인다.
//!
//! macOS 는 처음 쓸 때 블루투스 권한을 묻는다 (Studio 를 켠 터미널 · 편집기 이름으로). 그래서 **사용자가 찾기를 누르거나
//! BLE 기기를 고르기 전에는 블루투스를 건드리지 않는다.**

use btleplug::api::{Central, CentralEvent, CentralState, Characteristic, Manager as _, Peripheral as _, ScanFilter, WriteType};
use btleplug::platform::{Adapter, Manager, Peripheral, PeripheralId};
use futures::StreamExt;
use std::io;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// MONO42 서비스 (광고에 실림) · 쓰기 (PC → 기기) · 알림 (기기 → PC). 모듈 펌웨어 `pc.c` 와 같다.
const SVC: Uuid = Uuid::from_u128(0x6d6f6e6f_3432_4c4b_8000_35a7c10e0001);
const RX: Uuid = Uuid::from_u128(0x6d6f6e6f_3432_4c4b_8000_35a7c10e0002);
const TX: Uuid = Uuid::from_u128(0x6d6f6e6f_3432_4c4b_8000_35a7c10e0003);

/// 광고의 제조사 자료 (회사 번호 0xFFFF): `M42A` + MAC 6 B. 모듈 N261224R14 부터 —
/// macOS 는 앱에 BLE 주소를 알려 주지 않아 기기가 실어 보낸다.
const MFG_ID: u16 = 0xFFFF;
const MFG_TAG: &[u8] = b"M42A";

/// 연결 이름 앞머리: `ble:<id>`. id 없이 `ble:` 이면 처음 찾은 기기.
pub const PREFIX: &str = "ble:";
/// 특성에 한 번에 쓰는 최대 (MTU 247 − 3).
const CHUNK: usize = 244;
/// 이만큼 광고가 안 들리면 목록에서 뺀다.
const STALE: Duration = Duration::from_secs(6);

pub fn is_ble(port: &str) -> bool {
    port.starts_with(PREFIX)
}

/// 근처의 기기 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `ble:<id>` — 연결 · 고르기 열쇠 (macOS 의 id 는 이 PC 에서만 통하는 UUID)
    pub port: String,
    pub name: String,
    pub rssi: Option<i16>,
}

/// `AA:BB:CC:DD:EE:FF`.
pub fn mac_text(m: &[u8; 6]) -> String {
    m.map(|b| format!("{b:02X}")).join(":")
}

/// 광고의 제조사 자료에서 MAC.
fn mfg_mac(d: &[u8]) -> Option<[u8; 6]> {
    d.strip_prefix(MFG_TAG)?.get(..6)?.try_into().ok()
}

/// 이 기기의 MAC (광고에서 봤거나 붙어서 물어본 것). 모르면 None.
pub fn mac(port: &str) -> Option<[u8; 6]> {
    state().macs.get(port).copied()
}

/// 붙어서 알아낸 MAC 을 적어 둔다 (광고에 싣지 않는 옛 모듈).
pub fn set_mac(port: &str, m: [u8; 6]) {
    state().macs.insert(port.into(), m);
}

struct Seen {
    id: PeripheralId,
    found: Found,
    at: Instant,
}

#[derive(Default)]
struct State {
    adapter: Option<Adapter>,
    seen: Vec<Seen>,
    /// 연결 이름 → MAC. 붙은 기기는 광고를 멈추므로 `seen` 과 따로 남긴다
    macs: std::collections::HashMap<String, [u8; 6]>,
    /// 이때까지 찾는다
    until: Option<Instant>,
    running: bool,
    err: Option<String>,
}

fn state() -> MutexGuard<'static, State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}

fn rt() -> &'static tokio::runtime::Runtime {
    static R: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    R.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("ble").enable_time().build().expect("tokio"))
}

fn err_text(e: btleplug::Error) -> String {
    match e {
        btleplug::Error::PermissionDenied => "블루투스 권한이 없다 — 시스템 설정 ▸ 개인정보 보호 및 보안 ▸ 블루투스에서 Studio 를 켠 앱 (터미널 등) 을 허용".into(),
        e => format!("BLE: {e}"),
    }
}

/// `d` 동안 찾는다 (이미 찾는 중이면 늘린다). 바로 돌아온다 — 결과는 `list`.
pub fn scan(d: Duration) {
    let until = Instant::now() + d;
    let mut s = state();
    s.until = Some(s.until.map_or(until, |u| u.max(until)));
    if !s.running {
        s.running = true;
        rt().spawn(scan_task());
    }
}

/// 찾은 기기 (센 것 먼저) 와 블루투스 오류.
pub fn list() -> (Vec<Found>, Option<String>) {
    let s = state();
    let mut v: Vec<Found> = s.seen.iter().filter(|x| x.at.elapsed() < STALE).map(|x| x.found.clone()).collect();
    v.sort_by_key(|f| std::cmp::Reverse(f.rssi.unwrap_or(i16::MIN)));
    (v, s.err.clone())
}

/// 고른 이름 (`ble:` 이면 아무거나) 에 맞는, 지금 들리는 기기.
pub fn find(want: &str) -> Option<Found> {
    list().0.into_iter().find(|f| want == PREFIX || f.port == want)
}

async fn scan_task() {
    let r = scan_loop().await;
    let mut s = state();
    s.running = false;
    s.until = None;
    s.err = r.err();
}

async fn adapter() -> Result<Adapter, String> {
    let have = state().adapter.clone();
    let a = match have {
        Some(a) => a,
        None => {
            let m = Manager::new().await.map_err(err_text)?;
            let a = m.adapters().await.map_err(err_text)?.into_iter().next().ok_or("이 PC 에 블루투스가 없다")?;
            state().adapter = Some(a.clone());
            a
        }
    };
    // 권한 창이 떠 있는 동안 · 막 켠 뒤에는 잠깐 Unknown 이다
    for _ in 0..20 {
        match a.adapter_state().await.map_err(err_text)? {
            CentralState::PoweredOn => return Ok(a),
            CentralState::PoweredOff => return Err("PC 의 블루투스가 꺼져 있다".into()),
            CentralState::Unknown => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
    Err("블루투스를 쓸 수 없다 (권한을 허용했나)".into())
}

async fn scan_loop() -> Result<(), String> {
    let a = adapter().await?;
    state().err = None;
    let mut ev = a.events().await.map_err(err_text)?;
    a.start_scan(ScanFilter { services: vec![SVC] }).await.map_err(err_text)?;
    let r = loop {
        if state().until.is_none_or(|u| Instant::now() >= u) {
            break Ok(());
        }
        let id = match tokio::time::timeout(Duration::from_millis(200), ev.next()).await {
            Err(_) => continue,
            Ok(None) => break Err("블루투스가 멈췄다".to_string()),
            Ok(Some(CentralEvent::StateUpdate(CentralState::PoweredOff))) => break Err("PC 의 블루투스가 꺼져 있다".to_string()),
            Ok(Some(
                CentralEvent::DeviceDiscovered(id)
                | CentralEvent::DeviceUpdated(id)
                | CentralEvent::ServicesAdvertisement { id, .. }
                | CentralEvent::RssiUpdate { id, .. },
            )) => id,
            Ok(Some(_)) => continue,
        };
        let Ok(p) = a.peripheral(&id).await else { continue };
        let Ok(Some(pr)) = p.properties().await else { continue };
        // 거르개를 따르지 않는 플랫폼이 있어 다시 본다
        if !pr.services.contains(&SVC) {
            continue;
        }
        // 이름 · MAC 은 광고 응답에 실려, 처음 들었을 때는 아직 없을 수 있다
        let mac = pr.manufacturer_data.get(&MFG_ID).and_then(|d| mfg_mac(d));
        let found = Found { port: format!("{PREFIX}{id}"), name: pr.local_name.unwrap_or_else(|| "MONO42".into()), rssi: pr.rssi };
        let at = Instant::now();
        let mut s = state();
        if let Some(m) = mac {
            s.macs.insert(found.port.clone(), m);
        }
        s.seen.retain(|x| x.id != id && x.at.elapsed() < STALE);
        s.seen.push(Seen { id, found, at });
    };
    let _ = a.stop_scan().await;
    r
}

/// 붙은 기기 하나. 버리면 끊는다.
pub struct Port {
    p: Peripheral,
    rx: Characteristic,
    chunk: usize,
    /// 알림 조각 (끊기면 보내는 쪽이 사라진다)
    q: Receiver<Vec<u8>>,
    rest: Vec<u8>,
}

/// 붙는다. 아직 못 찾았으면 `wait` 동안 찾는다. 돌려줌: 실제 이름 (`ble:<id>`) 과 연결.
pub fn open(want: &str, wait: Duration) -> Result<(String, Port), String> {
    let t0 = Instant::now();
    let found = loop {
        if let Some(f) = find(want) {
            break f;
        }
        let (running, err) = {
            let s = state();
            (s.running, s.err.clone())
        };
        if let (false, Some(e)) = (running, err) {
            if t0.elapsed() > Duration::from_millis(100) {
                return Err(e);
            }
        }
        if t0.elapsed() >= wait {
            return Err("BLE 로 기기를 찾지 못했다 — 기기의 무선을 켠다 (런처 위에서 쓸어내리기 ▸ 무선)".into());
        }
        scan(Duration::from_secs(1));
        std::thread::sleep(Duration::from_millis(50));
    };
    let (id, adapter) = {
        let mut s = state();
        s.until = None; // 찾기와 붙기를 같이 하면 느리다
        let id = s.seen.iter().find(|x| x.found.port == found.port).map(|x| x.id.clone()).ok_or("BLE 기기가 사라졌다")?;
        (id, s.adapter.clone().ok_or("블루투스가 준비되지 않았다")?)
    };
    let port = rt().block_on(async {
        let p = adapter.peripheral(&id).await.map_err(err_text)?;
        match tokio::time::timeout(Duration::from_secs(8), connect(&adapter, &p)).await {
            Ok(Ok(x)) => Ok(x),
            r => {
                let _ = tokio::time::timeout(Duration::from_secs(1), p.disconnect()).await;
                Err(match r {
                    Ok(Err(e)) => e,
                    _ => "BLE: 붙지 못했다 (8 초)".into(),
                })
            }
        }
    })?;
    // 붙은 기기는 광고를 멈춘다 — 끊긴 뒤 옛 기록으로 다시 붙으려 하지 않게 지운다
    state().seen.retain(|x| x.id != id);
    Ok((found.port, port))
}

async fn connect(a: &Adapter, p: &Peripheral) -> Result<Port, String> {
    p.connect().await.map_err(err_text)?;
    p.discover_services().await.map_err(err_text)?;
    let ch = p.characteristics();
    let get = |u: Uuid| ch.iter().find(|c| c.uuid == u).cloned().ok_or("BLE: MONO42 서비스가 없다");
    let (rx, tx) = (get(RX)?, get(TX)?);
    let mut data = p.notifications().await.map_err(err_text)?;
    let mut ev = a.events().await.map_err(err_text)?;
    let (send, q) = channel();
    let id = p.id();
    rt().spawn(async move {
        loop {
            tokio::select! {
                n = data.next() => match n {
                    Some(n) if n.uuid == TX => if send.send(n.value).is_err() { break },
                    Some(_) => {}
                    None => break,
                },
                e = ev.next() => match e {
                    Some(CentralEvent::DeviceDisconnected(x)) if x == id => break,
                    Some(CentralEvent::StateUpdate(CentralState::PoweredOff)) | None => break,
                    Some(_) => {}
                },
            }
        }
    });
    p.subscribe(&tx).await.map_err(err_text)?; // 알림을 켜면 기기가 채널을 연다
    let chunk = (p.mtu() as usize).saturating_sub(3).clamp(20, CHUNK);
    Ok(Port { p: p.clone(), rx, chunk, q, rest: Vec::new() })
}

fn closed() -> io::Error {
    io::Error::new(io::ErrorKind::ConnectionAborted, "BLE 연결이 끊겼다")
}

impl Port {
    pub fn write_all(&mut self, b: &[u8]) -> io::Result<()> {
        rt().block_on(async {
            let send = async {
                for c in b.chunks(self.chunk) {
                    self.p.write(&self.rx, c, WriteType::WithoutResponse).await.map_err(io::Error::other)?;
                }
                Ok(())
            };
            tokio::time::timeout(Duration::from_secs(5), send).await.unwrap_or_else(|_| Err(closed()))
        })
    }

    /// 온 것을 읽는다. `wait` 동안 없으면 TimedOut (직렬 포트와 같게).
    pub fn read(&mut self, buf: &mut [u8], wait: Duration) -> io::Result<usize> {
        if self.rest.is_empty() {
            self.rest = self.q.recv_timeout(wait).map_err(|e| match e {
                RecvTimeoutError::Timeout => io::ErrorKind::TimedOut.into(),
                RecvTimeoutError::Disconnected => closed(),
            })?;
        }
        while self.rest.len() < buf.len() {
            let Ok(mut m) = self.q.try_recv() else { break };
            self.rest.append(&mut m);
        }
        let n = self.rest.len().min(buf.len());
        buf[..n].copy_from_slice(&self.rest[..n]);
        self.rest.drain(..n);
        Ok(n)
    }
}

impl Drop for Port {
    fn drop(&mut self) {
        let p = self.p.clone();
        let _ = rt().block_on(async move { tokio::time::timeout(Duration::from_secs(1), p.disconnect()).await });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_from_advert() {
        let m = mfg_mac(b"M42A\xE1\x02\x03\x04\xA9\xC2").unwrap();
        assert_eq!(mac_text(&m), "E1:02:03:04:A9:C2");
        assert_eq!(mfg_mac(b"M42A\xE1\x02"), None); // 짧다
        assert_eq!(mfg_mac(b"M42P\xE1\x02\x03\x04\xA9\xC2"), None); // 방 광고
    }
}
