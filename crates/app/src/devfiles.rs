//! 기기 파일 · 게임 관리 (펌웨어 60 장치 · 61 파일, docs/14-device-update.md 「기기 게임 관리」).
//!
//! 열린 `Link` 위의 명령들. 설치 흐름은 펌웨어 `tools/files.py install` 과 같다:
//! 보낼 파일 고르기 (점 파일 · `*.md` · `*.py` · CLAUDE.md · `.mcp.json` · `save.m42` 빼기) → 파일마다 CRC 로 견줘
//! 같으면 건너뜀 → 다르면 PUT (BEGIN · DATA · END) → **cart.json 은 맨 끝** (기기는 cart.json 이 생길 때 게임으로 본다).

use crate::device::Link;
use crate::project::Project;
use mono42_proto as p;
use std::time::Duration;

const SEC: Duration = Duration::from_secs(1);
/// PUT_DATA · GET_DATA 한 조각 (files.py 와 같은 1000 B — 최대 1024 − offset 4).
const PIECE: usize = 1000;

/// 오류 응답을 글로.
fn err_text(what: &str, err: u16) -> String {
    let hint = match err {
        p::ERR_NO_SD => " — SD 카드가 없다",
        p::ERR_BUILTIN => " — 내장 게임은 지울 수 없다 (저장만)",
        p::ERR_GAME_RUNNING => " — 기기에서 그 게임이 돌고 있다. 런처로 나간 뒤 다시",
        0x0063 => " — SD 빈 곳이 모자란다",
        p::ERR_CH_BUSY => " — 다른 PC (USB 가 먼저) 가 이 기기를 쓰는 중",
        p::ERR_USB_ONLY => " — USB 케이블로만 된다",
        0x0069 => " — 파일이 4 MB 를 넘는다",
        _ => "",
    };
    format!("{what}: err 0x{err:04X} {}{hint}", p::err_name(err))
}

fn call(l: &mut Link, cmd: u16, data: &[u8], timeout: Duration, what: &str) -> Result<Vec<u8>, String> {
    let r = l.request(cmd, data, timeout)?;
    if r.err != 0 {
        return Err(err_text(what, r.err));
    }
    Ok(r.data)
}

fn u32le(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

pub fn dev_info(l: &mut Link) -> Result<p::DevInfo, String> {
    p::DevInfo::parse(&call(l, p::CMD_DEV_INFO, &[], 2 * SEC, "DEV_INFO")?)
}

/// DEV_HW (펌웨어 66): 모델 · 판 · 부품.
pub fn dev_hw(l: &mut Link) -> Result<p::DevHw, String> {
    p::DevHw::parse(&call(l, p::CMD_DEV_HW, &[], 2 * SEC, "DEV_HW")?)
}

pub fn ping(l: &mut Link) -> Result<p::Ping, String> {
    p::Ping::parse(&call(l, p::CMD_PING, &[], 2 * SEC, "PING")?)
}

/// PC 시각 (UTC) 과 시간대를 기기 RTC 로. 시간대는 15 분 단위로 맞춘다.
pub fn time_set(l: &mut Link) -> Result<(), String> {
    let now = chrono::Local::now();
    let tz_min = (now.offset().local_minus_utc() / 60) as i16;
    let tz_min = (tz_min as f32 / 15.0).round() as i16 * 15;
    let mut d = (now.timestamp() as u32).to_le_bytes().to_vec();
    d.extend_from_slice(&tz_min.to_le_bytes());
    call(l, p::CMD_TIME_SET, &d, 2 * SEC, "TIME_SET").map(|_| ())
}

/// 파일 크기 · crc. 없으면 None.
pub fn file_crc(l: &mut Link, path: &str) -> Result<Option<(u32, u32)>, String> {
    let r = l.request(p::CMD_CRC, &p::zstr(path), 10 * SEC)?;
    match r.err {
        0 if r.data.len() >= 8 => Ok(Some((u32le(&r.data, 0), u32le(&r.data, 4)))),
        p::ERR_NOT_FOUND => Ok(None),
        0 => Err("CRC 응답이 짧다".into()),
        e => Err(err_text(&format!("CRC {path}"), e)),
    }
}

/// 파일 하나 보내기. `on` 은 보낸 바이트 수를 받는다.
pub fn put(l: &mut Link, path: &str, data: &[u8], on: &mut dyn FnMut(usize)) -> Result<(), String> {
    if data.len() > p::PUT_MAX {
        return Err(format!("{path}: {} B — 한 파일 4 MB 까지", data.len()));
    }
    let crc = p::crc32(data);
    let mut b = (data.len() as u32).to_le_bytes().to_vec();
    b.extend_from_slice(&crc.to_le_bytes());
    b.extend_from_slice(&p::zstr(path));
    // 부팅 직후 큰 PUT 이 NO_MEM 을 한 번 낼 수 있다 (펌웨어 64) — 잠시 뒤 다시
    for k in 0.. {
        let r = l.request(p::CMD_PUT_BEGIN, &b, 5 * SEC)?;
        match r.err {
            0 => break,
            p::ERR_NO_MEM if k < 3 => std::thread::sleep(Duration::from_millis(1500)),
            e => return Err(err_text(&format!("PUT {path}"), e)),
        }
    }
    // 플래시 · RAM 게임 뿌리의 cart.json PUT_END = 확정 (모은 파일을 새 판으로 — 3.5 MB 에 22 s)
    let commit = staged(path) && path.ends_with("/cart.json");
    let end_wait = if commit { 180 * SEC } else { 20 * SEC };
    let r = (|| {
        l.pipe(
            p::CMD_PUT_DATA,
            data.len().div_ceil(PIECE),
            5 * SEC,
            &mut |i| {
                let off = i * PIECE;
                let mut d = (off as u32).to_le_bytes().to_vec();
                d.extend_from_slice(&data[off..(off + PIECE).min(data.len())]);
                d
            },
            &mut |i, r| {
                if r.err != 0 {
                    return Err(err_text(&format!("PUT {path}"), r.err));
                }
                on(((i + 1) * PIECE).min(data.len()));
                Ok(())
            },
        )?;
        let e = call(l, p::CMD_PUT_END, &[], end_wait, &format!("PUT {path}"))?;
        if e.len() >= 8 && (u32le(&e, 0) as usize != data.len() || u32le(&e, 4) != crc) {
            return Err(format!("{path}: 기기가 받은 것이 다르다"));
        }
        Ok(())
    })();
    if r.is_err() {
        let _ = l.request(p::CMD_PUT_ABORT, &[], 2 * SEC);
    }
    r
}

/// 플래시 · RAM 게임 경로 (`/flash/games/…` · `/ram/games/…`) — PSRAM 에 모았다가 cart.json 에서 확정.
pub fn staged(path: &str) -> bool {
    path.starts_with("/flash/") || path.starts_with("/ram/")
}

/// STORE_INFO (펌웨어 64): 플래시 게임 영역 · RAM 실행 자리.
pub fn store_info(l: &mut Link) -> Result<p::StoreInfo, String> {
    p::StoreInfo::parse(&call(l, p::CMD_STORE_INFO, &[], 2 * SEC, "STORE_INFO")?)
}

/// 파일 하나 받기.
pub fn get(l: &mut Link, path: &str) -> Result<Vec<u8>, String> {
    let h = call(l, p::CMD_GET_BEGIN, &p::zstr(path), 10 * SEC, &format!("GET {path}"))?;
    if h.len() < 8 {
        return Err("GET 응답이 짧다".into());
    }
    let (size, crc) = (u32le(&h, 0) as usize, u32le(&h, 4));
    let mut out = Vec::with_capacity(size);
    l.pipe(
        p::CMD_GET_DATA,
        size.div_ceil(PIECE),
        5 * SEC,
        &mut |i| {
            let off = i * PIECE;
            let mut d = (off as u32).to_le_bytes().to_vec();
            d.extend_from_slice(&(PIECE.min(size - off) as u16).to_le_bytes());
            d
        },
        &mut |i, r| {
            if r.err != 0 {
                return Err(err_text(&format!("GET {path}"), r.err));
            }
            if r.data.len() != PIECE.min(size - i * PIECE) {
                return Err(format!("GET {path}: 조각이 짧다"));
            }
            out.extend_from_slice(&r.data);
            Ok(())
        },
    )?;
    if out.len() != size || p::crc32(&out) != crc {
        return Err(format!("{path}: 받은 것의 CRC 가 다르다"));
    }
    Ok(out)
}

/// 폴더 안 (한 단계). 없으면 빈 목록.
pub fn ls(l: &mut Link, path: &str) -> Result<Vec<p::LsEntry>, String> {
    let mut out = Vec::new();
    loop {
        let mut d = (out.len() as u16).to_le_bytes().to_vec();
        d.extend_from_slice(&p::zstr(path));
        let r = l.request(p::CMD_LS, &d, 5 * SEC)?;
        if r.err == p::ERR_NOT_FOUND {
            return Ok(out);
        }
        if r.err != 0 {
            return Err(err_text(&format!("LS {path}"), r.err));
        }
        let (_, items, more) = p::parse_ls(&r.data)?;
        let none = items.is_empty();
        out.extend(items);
        if !more || none {
            return Ok(out);
        }
    }
}

/// 폴더 아래 모든 파일 (폴더 기준 상대 경로 · 크기).
pub fn ls_tree(l: &mut Link, root: &str) -> Result<Vec<(String, u32)>, String> {
    let mut out = Vec::new();
    let mut todo = vec![String::new()];
    while let Some(rel) = todo.pop() {
        let dir = if rel.is_empty() { root.to_string() } else { format!("{root}/{rel}") };
        for e in ls(l, &dir)? {
            let r = if rel.is_empty() { e.name.clone() } else { format!("{rel}/{}", e.name) };
            if e.dir {
                todo.push(r);
            } else {
                out.push((r, e.size));
            }
        }
    }
    out.sort();
    Ok(out)
}

pub fn rm(l: &mut Link, path: &str, recursive: bool) -> Result<(), String> {
    let mut d = vec![recursive as u8];
    d.extend_from_slice(&p::zstr(path));
    let r = l.request(p::CMD_RM, &d, 20 * SEC)?;
    match r.err {
        0 | p::ERR_NOT_FOUND => Ok(()),
        e => Err(err_text(&format!("RM {path}"), e)),
    }
}

/// 기기 게임 목록 전부 (쪽 사이에 목록이 바뀌면 처음부터).
pub fn game_list(l: &mut Link) -> Result<Vec<p::GameEntry>, String> {
    'again: for _ in 0..5 {
        let mut games = Vec::new();
        let mut gen = None;
        loop {
            let d = call(l, p::CMD_GAME_LIST, &(games.len() as u16).to_le_bytes(), 10 * SEC, "GAME_LIST")?; // R28: 다시 읽기가 걸려 있으면 5 초까지 기다린 뒤 답함
            let gl = p::GameList::parse(&d)?;
            if gen.is_some_and(|g| g != gl.gen) {
                continue 'again;
            }
            gen = Some(gl.gen);
            let none = gl.games.is_empty();
            games.extend(gl.games);
            if games.len() >= gl.total as usize || none {
                return Ok(games);
            }
        }
    }
    Err("GAME_LIST: 목록이 계속 바뀐다".into())
}

pub fn game_rm(l: &mut Link, id: &str, keep_save: bool, place: Option<u8>) -> Result<(), String> {
    let mut d = vec![keep_save as u8];
    d.extend_from_slice(&p::zstr(id));
    d.extend(place); // 펌웨어 64: 자리 (없으면 내장 → 플래시 → SD 의 첫 것)
    call(l, p::CMD_GAME_RM, &d, 20 * SEC, &format!("GAME_RM {id}")).map(|_| ())
}

/// 저장 (Lua 값 글자, Studio save.m42 와 같은 것). 없으면 None.
pub fn save_get(l: &mut Link, id: &str) -> Result<Option<Vec<u8>>, String> {
    let mut out: Vec<u8> = Vec::new();
    loop {
        let mut d = (out.len() as u32).to_le_bytes().to_vec();
        d.extend_from_slice(&p::zstr(id));
        let r = l.request(p::CMD_SAVE_GET, &d, 5 * SEC)?;
        if r.err == p::ERR_NOT_FOUND {
            return Ok(None);
        }
        if r.err != 0 {
            return Err(err_text(&format!("SAVE_GET {id}"), r.err));
        }
        if r.data.len() < 4 {
            return Err("SAVE_GET 응답이 짧다".into());
        }
        let total = u32le(&r.data, 0) as usize;
        out.extend_from_slice(&r.data[4..]);
        if out.len() >= total || r.data.len() == 4 {
            out.truncate(total);
            return Ok(Some(out));
        }
    }
}

pub fn save_put(l: &mut Link, id: &str, data: &[u8]) -> Result<(), String> {
    if data.len() > p::SAVE_MAX {
        return Err(format!("저장 {} B — 32 KB 까지", data.len()));
    }
    let head = 4 + 4 + 1 + id.len();
    let piece = PIECE.saturating_sub(head).max(64);
    let mut off = 0;
    loop {
        let part = &data[off..(off + piece).min(data.len())];
        let mut d = (data.len() as u32).to_le_bytes().to_vec();
        d.extend_from_slice(&(off as u32).to_le_bytes());
        d.push(id.len() as u8);
        d.extend_from_slice(id.as_bytes());
        d.extend_from_slice(part);
        call(l, p::CMD_SAVE_PUT, &d, 5 * SEC, &format!("SAVE_PUT {id}"))?;
        off += part.len();
        if off >= data.len() {
            return Ok(());
        }
    }
}

pub fn save_del(l: &mut Link, id: &str) -> Result<(), String> {
    call(l, p::CMD_SAVE_DEL, &p::zstr(id), 5 * SEC, &format!("SAVE_DEL {id}")).map(|_| ())
}

/// 기기에서 게임 실행 (펌웨어 62). 다른 게임이 돌고 있으면 먼저 멈춘다.
/// 실행. `place` = 자리 (펌웨어 64, WHERE_RAM 은 id 를 비워도 지금 RAM 묶음) — None 이면 내장 → 플래시 → SD 의 첫 것.
/// 확정 직후 RUN 은 기기가 목록을 다시 읽기를 5 초까지 기다린 뒤 실행한다.
pub fn run(l: &mut Link, id: &str, place: Option<u8>) -> Result<(), String> {
    let mut d = p::zstr(id);
    d.extend(place);
    let r = l.request(p::CMD_RUN, &d, 10 * SEC)?;
    if r.err == p::ERR_GAME_RUNNING {
        stop(l)?;
        return call(l, p::CMD_RUN, &d, 10 * SEC, &format!("RUN {id}")).map(|_| ());
    }
    if r.err != 0 {
        return Err(err_text(&format!("RUN {id}"), r.err));
    }
    Ok(())
}

pub fn stop(l: &mut Link) -> Result<(), String> {
    call(l, p::CMD_STOP, &[], 5 * SEC, "STOP").map(|_| ())
}

/// 원격 터치 (펌웨어 GAME_TOUCH): Some = 그 자리를 누르고 있기, None = 풀기 (실제 터치로).
/// 기기의 ERR 값을 돌려준다 (0 = OK, 0x0023 = 옛 펌웨어). Err 는 연결 문제.
pub fn touch(l: &mut Link, t: Option<(i16, i16)>) -> Result<u16, String> {
    let (x, y) = t.unwrap_or((0, 0));
    let mut d = vec![t.is_some() as u8];
    d.extend_from_slice(&x.to_le_bytes());
    d.extend_from_slice(&y.to_le_bytes());
    d.extend_from_slice(&0u16.to_le_bytes());
    l.request(p::CMD_GAME_TOUCH, &d, 2 * SEC).map(|r| r.err)
}

/// 원격 기울기 (펌웨어 GAME_TILT, mg): Some = 이 값으로, None = 풀기 (IMU 로).
pub fn tilt(l: &mut Link, t: Option<(i16, i16, i16)>) -> Result<u16, String> {
    let (x, y, z) = t.unwrap_or((0, 0, 0));
    let mut d = vec![t.is_some() as u8];
    for v in [x, y, z] {
        d.extend_from_slice(&v.to_le_bytes());
    }
    d.extend_from_slice(&0u16.to_le_bytes());
    l.request(p::CMD_GAME_TILT, &d, 2 * SEC).map(|r| r.err)
}

/// 기기 입력 알림 켜기 · 끄기 (펌웨어 INPUT_EVENT): period 0 = 끔 (GRAB 도 풀림). 돌려줌: 응답 err.
pub fn input_event(l: &mut Link, period_ms: u16, flags: u8) -> Result<u16, String> {
    let mut d = period_ms.to_le_bytes().to_vec();
    d.push(flags);
    l.request(p::CMD_INPUT_EVENT, &d, 2 * SEC).map(|r| r.err)
}

/// 게임 통계 알림 주기 (펌웨어 STAT_EVENT, 100 ms 이상 · 0 = 끔) → DEV_EVENT 6. 돌려줌: 응답 err.
pub fn stat_event(l: &mut Link, period_ms: u16) -> Result<u16, String> {
    l.request(p::CMD_STAT_EVENT, &period_ms.to_le_bytes(), 2 * SEC).map(|r| r.err)
}

/// 화면 미러 켜기 · 끄기 (펌웨어 MIRROR, 최대 30 fps). 돌려줌: 응답 err.
pub fn mirror(l: &mut Link, on: bool) -> Result<u16, String> {
    l.request(p::CMD_MIRROR, &[on as u8, 0], 2 * SEC).map(|r| r.err)
}

/// 기기 화면 (LCD 에 보이는 그대로, 400×300 1비트 15000 B).
pub fn shot(l: &mut Link) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(p::SHOT_BYTES);
    l.pipe(
        p::CMD_SHOT,
        p::SHOT_BYTES.div_ceil(PIECE),
        5 * SEC,
        &mut |i| {
            let mut d = ((i * PIECE) as u16).to_le_bytes().to_vec();
            d.extend_from_slice(&(PIECE as u16).to_le_bytes());
            d
        },
        &mut |i, r| {
            if r.err != 0 {
                return Err(err_text("SHOT", r.err));
            }
            // [total u16][offset u16] + data
            if r.data.len() < 4 || u16::from_le_bytes([r.data[2], r.data[3]]) as usize != i * PIECE {
                return Err("SHOT 응답이 맞지 않는다".into());
            }
            out.extend_from_slice(&r.data[4..]);
            Ok(())
        },
    )?;
    if out.len() != p::SHOT_BYTES {
        return Err(format!("SHOT: {} B (15000 이어야)", out.len()));
    }
    Ok(out)
}

/// 기기 화면을 PNG 로 (1 = 검정).
pub fn shot_png(fb: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = (p::SCREEN_W, p::SCREEN_H);
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let on = fb[y * (w / 8) + x / 8] & (0x80 >> (x % 8)) != 0;
            px[y * w + x] = if on { 0 } else { 255 };
        }
    }
    let mut buf = Vec::new();
    let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(&px).map_err(|e| e.to_string())?;
    drop(wr);
    Ok(buf)
}

/// 기기에 보낼 파일인가 (펌웨어 `tools/files.py` · Studio `tools/builtin-games.py` 와 같은 거르기, cart.json 은 넣는다).
pub fn device_file(rel: &str) -> bool {
    let parts: Vec<&str> = rel.split('/').collect();
    if parts.iter().any(|s| s.starts_with('.') || *s == "__pycache__") {
        return false;
    }
    let name = parts.last().copied().unwrap_or("");
    let low = name.to_ascii_lowercase();
    !(matches!(name, "CLAUDE.md" | "save.m42") || low.ends_with(".md") || low.ends_with(".py"))
}

/// 게임을 넣을 곳 (도구 줄 TARGET). RAM = PSRAM 에 올려 실행만 (목록에 안 나옴, 재부팅하면 사라짐) · SD `/games/<id>` · FLASH 내부 게임 영역.
/// RAM · FLASH 는 펌웨어 대기 (2026-12-19 부탁) — 펌웨어가 지원 비트를 주면 [`Target::supported`] 를 살린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Ram,
    Sd,
    Flash,
}

impl Target {
    pub const ALL: [Target; 3] = [Target::Ram, Target::Sd, Target::Flash];

    pub fn label(self) -> &'static str {
        match self {
            Target::Ram => "RAM",
            Target::Sd => "SD",
            Target::Flash => "FLASH",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.label() == s)
    }

    /// 펌웨어가 지원하나 (SD 는 카드가 꽂혀 있을 때만, FLASH · RAM 은 펌웨어 64 비트).
    pub fn supported(self, info: &p::DevInfo) -> bool {
        info.has(p::DEV_FLAG_FILES)
            && match self {
                Target::Sd => info.has(p::DEV_FLAG_SD_READY),
                Target::Flash => info.has(p::DEV_FLAG_FLASH_GAMES),
                Target::Ram => info.has(p::DEV_FLAG_RAM_RUN),
            }
    }

    /// 게임 폴더 `dir` 의 기기 경로.
    pub fn path(self, dir: &str) -> String {
        match self {
            Target::Sd => format!("/games/{dir}"),
            Target::Flash => format!("/flash/games/{dir}"),
            Target::Ram => format!("/ram/games/{dir}"),
        }
    }

    /// RUN · GAME_RM 의 where.
    pub fn place(self) -> u8 {
        match self {
            Target::Sd => p::WHERE_SD,
            Target::Flash => p::WHERE_FLASH,
            Target::Ram => p::WHERE_RAM,
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Target::Ram => "PSRAM 에 올려 바로 실행 — SD · 플래시에 쓰지 않고 목록에도 안 나옴 (다른 게임을 올리거나 재부팅하면 사라짐, 저장도 RAM 에만). Push 는 없음",
            Target::Sd => "SD 카드 /games/<id> 에 넣는다 (목록에 SD)",
            Target::Flash => "기기 내부 플래시 게임 영역에 넣는다 (SD 없이, 목록에 FLASH, 펌웨어를 올려도 남음). 바뀐 것을 다 받은 뒤 플래시에 쓰는 데 크기에 따라 수십 초",
        }
    }
}

/// RAM 을 모를 때 (STORE_INFO 전) 쓰는 한도.
pub const RAM_MAX_GUESS: u64 = 3 << 20;

/// 이 게임을 `t` 에 넣을 수 없는 까닭 (없으면 None) — 펌웨어 64 한도: 파일 128 개 · 폴더 안 경로 < 56 · 폴더 < 48,
/// RAM 은 파일 합 ≤ ram_max, FLASH 는 [`p::flash_need`] ≤ flash_max (가장 큰 이어진 빈 자리 — 갱신도 새 판을 다 쓴 뒤 앞 판을 지우므로).
/// 추가 파일 (소리 · 노래 등) 도 플래시 · RAM 에서 된다 (메모리에 있어 내장 게임과 같음). `files` = (상대 경로, 크기).
pub fn fit(t: Target, dir: &str, files: &[(String, u64)], store: Option<&p::StoreInfo>) -> Option<String> {
    if t == Target::Sd {
        return None;
    }
    let total: u64 = files.iter().map(|(_, n)| n).sum();
    let sd = " — SD 에서 실행 가능";
    if files.len() > p::STORE_MAX_FILES {
        return Some(format!("파일이 {} 개 — {} 은 {} 개까지{sd}", files.len(), t.label(), p::STORE_MAX_FILES));
    }
    if let Some((r, _)) = files.iter().find(|(r, _)| r.len() >= p::STORE_MAX_PATH) {
        return Some(format!("경로가 길다 ({r}, {} 자 — {} 자 아래){sd}", r.len(), p::STORE_MAX_PATH));
    }
    if dir.len() >= p::STORE_MAX_DIR {
        return Some(format!("폴더 이름이 길다 ({} 자 — {} 자 아래){sd}", dir.len(), p::STORE_MAX_DIR));
    }
    match t {
        Target::Ram => {
            let max = store.map_or(RAM_MAX_GUESS, |s| s.ram_max as u64);
            (total > max).then(|| format!("게임이 커서 ({}) RAM ({}) 에 안 들어감{sd}", mb(total), mb(max)))
        }
        Target::Flash => {
            let need = p::flash_need(&files.iter().map(|(_, n)| *n).collect::<Vec<_>>());
            let max = store.map(|s| s.flash_max as u64)?;
            (need > max).then(|| format!("플래시 빈 자리가 모자람 (필요 {} · 가장 큰 빈 자리 {}){sd}", mb(need), mb(max)))
        }
        Target::Sd => None,
    }
}

pub fn mb(n: u64) -> String {
    if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", n.div_ceil(1024))
    }
}

/// 프로젝트에서 기기로 갈 파일의 (상대 경로, 크기) — 읽지 않고 크기만.
pub fn project_sizes(pr: &Project) -> Vec<(String, u64)> {
    pr.list()
        .into_iter()
        .filter(|r| device_file(r))
        .map(|r| {
            let n = match &pr.dir {
                Some(d) => std::fs::metadata(d.join(&r)).map(|m| m.len()).unwrap_or(0),
                None => pr.read(&r).map_or(0, |d| d.len() as u64),
            };
            (r, n)
        })
        .collect()
}

/// 프로젝트에서 기기로 갈 파일 (cart.json 맨 끝).
pub fn project_files(pr: &Project) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> =
        pr.list().into_iter().filter(|r| device_file(r)).filter_map(|r| pr.read(&r).map(|d| (r, d))).collect();
    files.sort_by_key(|(r, _)| (r == "cart.json", r.clone()));
    files
}

/// 설치 결과.
#[derive(Debug, Default, Clone)]
pub struct Installed {
    pub sent: usize,
    pub same: usize,
    pub removed: usize,
    pub bytes: usize,
}

/// 게임 폴더 `dir` (예: "/games/molly") 로 바뀐 파일만 보내고, 기기에만 있는 옛 파일은 지운다
/// (점 파일 · save.m42 는 그대로 — 기기가 찍은 표지 · 저장).
pub fn install(
    l: &mut Link,
    dir: &str,
    files: &[(String, Vec<u8>)],
    progress: &mut dyn FnMut(f32, String),
) -> Result<Installed, String> {
    let mut res = Installed::default();
    // 앞에서 끊긴 PUT 이 기기에 열려 있으면 (10 초 뒤 버려질 때까지 목록을 다시 읽지 않는다) 먼저 치운다
    let _ = l.request(p::CMD_PUT_ABORT, &[], 2 * SEC);
    let total: usize = files.iter().map(|(_, d)| d.len()).sum::<usize>().max(1);
    let mut done = 0usize;
    // 기기에만 있는 파일 (이름이 바뀐 · 지운 파일) — cart.json 을 보내기 전에 지운다
    let remote = ls_tree(l, dir)?;
    for (rel, _) in &remote {
        if device_file(rel) && !files.iter().any(|(r, _)| r == rel) {
            rm(l, &format!("{dir}/{rel}"), false)?;
            res.removed += 1;
        }
    }
    // 플래시 · RAM: 무엇이든 바뀌었으면 cart.json 을 (같아도) 마지막에 보내 확정한다 — 지운 파일도 확정 때 빠진다
    let stage = staged(dir);
    for (rel, data) in files {
        let path = format!("{dir}/{rel}");
        let crc = p::crc32(data);
        let commit = stage && rel == "cart.json" && res.sent + res.removed > 0;
        if commit {
            progress(done as f32 / total as f32, "commit".into());
        }
        if !commit && file_crc(l, &path)? == Some((data.len() as u32, crc)) {
            res.same += 1;
        } else {
            let base = done;
            // 확정 파일은 끝날 때까지 "commit" (화면이 「플래시에 쓰는 중 … 초」 로)
            let label = if commit { "commit".to_string() } else { rel.clone() };
            put(l, &path, data, &mut |n| progress((base + n) as f32 / total as f32, label.clone()))?;
            res.sent += 1;
            res.bytes += data.len();
        }
        done += data.len();
        progress(done as f32 / total as f32, rel.clone());
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_rule() {
        let f = |v: &[(&str, u64)]| v.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
        let small = f(&[("main.lua", 9000), ("cart.json", 200), ("songs/ode.mid", 2000)]);
        let st = p::StoreInfo { flash_max: 1 << 20, ram_max: 3 << 20, ..Default::default() };
        assert_eq!(fit(Target::Ram, "molly", &small, Some(&st)), None);
        assert_eq!(fit(Target::Flash, "molly", &small, Some(&st)), None);
        let big = f(&[("main.lua", 9000), ("v/a.wav", 5 << 20)]);
        assert!(fit(Target::Ram, "baram", &big, Some(&st)).unwrap().contains("RAM (3.0 MB)"));
        assert!(fit(Target::Flash, "baram", &big, Some(&st)).unwrap().contains("빈 자리"));
        assert_eq!(fit(Target::Sd, "baram", &big, Some(&st)), None);
        assert!(fit(Target::Ram, "x", &f(&[(&"a/".repeat(30), 1)]), None).unwrap().contains("경로가 길다"));
    }

    #[test]
    fn device_file_filter() {
        for ok in ["main.lua", "cart.json", "cover.pbm", "snd/a.wav", "lib/x.lua"] {
            assert!(device_file(ok), "{ok}");
        }
        for no in ["CLAUDE.md", "design.md", "save.m42", ".mcp.json", ".cover.pbm", "tools/a.py", ".git/x", "a/__pycache__/b"] {
            assert!(!device_file(no), "{no}");
        }
    }
}
