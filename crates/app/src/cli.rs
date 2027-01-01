//! 창 없이 쓰는 하위 명령: `new` (틀에서 프로젝트 만들기) · `run` (게임을 돌려 기록 · 오류 · 화면을 받기).
//! `run` 은 Claude Code 가 프로젝트 폴더에서 스스로 시험하는 데 쓴다 (MCP `sim.run` 전 단계, `CLAUDE.md` 의 시험 명령).

use std::path::{Path, PathBuf};

use mono42_runtime_sys as rt;

use crate::project::{self, Project};
use crate::shell::{self, Buttons};
use crate::sim::Sim;

pub const NEW_USAGE: &str = "usage: new DIR [--template NAME] [--title TITLE]";
pub const RUN_USAGE: &str = "usage: run DIR [--frames N] [--press SPEC] [--png FILE] [--scale N] [--wav FILE] [--trace MS] [--profile FROM-TO|all]\n       run DIR --link SPEC|random[:SEED] [--press SPEC|random[:SEED]] [--frames N] [--data TEXT] [--delay 1-3] [--lag MS] [--jitter MS] [--loss PERCENT] [--pace 1] [--png FILE]";

/// 옵션 이름 → 값. `--flag VALUE` 꼴만.
fn opts(args: &[String], usage: &str, allowed: &[&str]) -> Result<(String, Vec<(String, String)>), String> {
    let (dir, rest) = match args {
        [d, rest @ ..] if !d.starts_with("--") => (d.clone(), rest),
        _ => return Err(usage.into()),
    };
    let mut out = Vec::new();
    let mut it = rest.iter();
    while let Some(k) = it.next() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown option {k}\n{usage}"));
        }
        let v = it.next().ok_or_else(|| format!("{k} needs a value\n{usage}"))?;
        out.push((k.clone(), v.clone()));
    }
    Ok((dir, out))
}

fn get<'a>(o: &'a [(String, String)], k: &str) -> Option<&'a str> {
    o.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

pub fn new_cmd(args: &[String]) -> Result<String, String> {
    let (dir, o) = opts(args, NEW_USAGE, &["--template", "--title"])?;
    let name = get(&o, "--template").unwrap_or("collect");
    let templates = project::all_templates();
    let t = templates.iter().find(|t| t.info.name == name).ok_or_else(|| {
        let names: Vec<_> = templates.iter().map(|t| t.info.name.as_str()).collect();
        format!("no template {name} ({})", names.join(", "))
    })?;
    let dir = PathBuf::from(dir);
    let title = get(&o, "--title")
        .map(str::to_string)
        .unwrap_or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let p = Project::create(&dir, t, &title)?;
    Ok(format!("created {} from '{}': {}", dir.display(), t.info.name, p.list().join(" ")))
}

/// 입력 기록: 버튼 (시작, 끝, 버튼) · 터치 (시작, 끝, x, y) · 기울기 (시작, 끝, x, y g). 끝 포함.
#[derive(Debug, Default, Clone)]
pub struct Press {
    pub keys: Vec<(u32, u32, Buttons)>,
    pub touch: Vec<(u32, u32, i32, i32)>,
    pub tilt: Vec<(u32, u32, f32, f32)>,
}

/// `0-30:right+a,45:start,60-62:@120x80,70-90:^0.5x-0.3` → [`Press`].
/// `@XxY` = 그 프레임들 동안 화면 (X, Y) 를 터치, `^XxY` = 기울기 (g, 그 밖의 프레임은 놓은 판).
pub fn parse_press(spec: &str) -> Result<Press, String> {
    let mut out = Press::default();
    for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (range, btns) = part.split_once(':').ok_or_else(|| format!("bad press '{part}' (FRAME:BUTTON)"))?;
        let num = |s: &str| s.trim().parse::<u32>().map_err(|_| format!("bad frame '{s}' in '{part}'"));
        let (a, b) = match range.split_once('-') {
            Some((a, b)) => (num(a)?, num(b)?),
            None => (num(range)?, num(range)?),
        };
        let mut mask = Buttons::default();
        for n in btns.split('+').map(str::trim) {
            if let Some(xy) = n.strip_prefix('^') {
                let bad = || format!("bad tilt '{n}' in '{part}' (like ^0.5x-0.3)");
                let (x, y) = xy.split_once(['x', 'X']).ok_or_else(bad)?;
                let (x, y): (f32, f32) = (x.trim().parse().map_err(|_| bad())?, y.trim().parse().map_err(|_| bad())?);
                if !(x.is_finite() && y.is_finite() && x.abs() <= 1.0 && y.abs() <= 1.0) {
                    return Err(bad());
                }
                out.tilt.push((a, b, x, y));
                continue;
            }
            if let Some(xy) = n.strip_prefix('@') {
                let bad = || format!("bad touch '{n}' in '{part}' (like @120x80)");
                let (x, y) = xy.split_once(['x', 'X']).ok_or_else(bad)?;
                let (x, y) = (x.trim().parse().map_err(|_| bad())?, y.trim().parse().map_err(|_| bad())?);
                out.touch.push((a, b, x, y));
                continue;
            }
            let i = shell::BTN_NAMES
                .iter()
                .position(|x| x.eq_ignore_ascii_case(n))
                .ok_or_else(|| format!("bad button '{n}' in '{part}' ({})", shell::BTN_NAMES.join(" ")))?;
            mask.set(shell::BTN_ALL[i], true);
        }
        if mask != Buttons::default() {
            out.keys.push((a, b, mask));
        }
    }
    Ok(out)
}

impl Press {
    /// 프레임 `f` 에 누르고 있는 버튼.
    pub fn held(&self, f: u32) -> Buttons {
        self.keys.iter().filter(|(a, b, _)| (*a..=*b).contains(&f)).fold(Buttons::default(), |m, (_, _, b)| m | *b)
    }

    /// 프레임 `f` 의 터치 자리 (여럿이면 나중 것).
    pub fn touch_at(&self, f: u32) -> Option<(i32, i32)> {
        self.touch.iter().rev().find(|(a, b, _, _)| (*a..=*b).contains(&f)).map(|&(_, _, x, y)| (x, y))
    }

    /// 프레임 `f` 의 기울기 (없으면 놓은 판).
    pub fn tilt_at(&self, f: u32) -> (f32, f32) {
        self.tilt.iter().rev().find(|(a, b, _, _)| (*a..=*b).contains(&f)).map_or((0.0, 0.0), |&(_, _, x, y)| (x, y))
    }

    /// 프레임 `f` 의 입력을 넣고 한 프레임.
    pub fn step(&self, sim: &mut Sim, f: u32) {
        sim.set_touch(self.touch_at(f));
        let (x, y) = self.tilt_at(f);
        sim.set_tilt(x, y);
        sim.frame(self.held(f));
    }
}

/// 프로젝트를 Sim 에 불러온다 (require 용 파일 묶음 + 첫 파일). 앱과 `run` 이 같이 쓴다.
/// `use_save`: 프로젝트의 저장 파일(`save.m42`)에서 이어 한다 (Studio 플레이). 창 없이 시험할 때는 늘 빈 저장 (같은 입력 → 같은 결과).
pub fn load_project(sim: &mut Sim, p: &Project, override_file: Option<(&str, &str)>, use_save: bool) {
    let Bundle { files, entry, fps } = bundle(p, override_file);
    // 음성 (snd.voice): 폴더 프로젝트는 파일을 그때그때 조금씩 읽고, 메모리 프로젝트는 묶음에 넣어 둔다
    sim.set_sound_root(p.dir.clone());
    let src = files.get(&entry).map(|d| String::from_utf8_lossy(d).into_owned());
    sim.fps = fps;
    match src {
        Some(src) => {
            let save = if use_save { p.read(mono42_runtime_sys::SAVE_FILE) } else { None };
            sim.load_files(files, save, &src, &entry)
        }
        None => sim.fail(format!("entry {entry} not found")),
    }
}

/// 게임을 돌리는 데 드는 것 (두 번째 시뮬레이터에도 이대로 보낸다: net.rs).
pub struct Bundle {
    pub files: std::collections::BTreeMap<String, Vec<u8>>,
    pub entry: String,
    pub fps: u32,
}

pub fn bundle(p: &Project, override_file: Option<(&str, &str)>) -> Bundle {
    let mut files = p.lua_files();
    if p.dir.is_none() {
        files.extend(p.sound_files());
    }
    if let Some((path, text)) = override_file {
        if path.ends_with(".lua") {
            files.insert(path.to_string(), text.as_bytes().to_vec());
        }
    }
    Bundle { files, entry: p.cart.entry.clone(), fps: p.cart.fps.clamp(1, 60) }
}

/// 한 번 돌린 결과 (`run` 명령 · MCP `sim_run` · `sim_explore` 가 같이 쓴다).
pub struct RunReport {
    pub log: Vec<String>,
    pub error: Option<String>,
    /// 게임 fps (cart.json).
    pub fps: u32,
    /// 실제로 돈 프레임 수 (오류가 나면 거기서 멈춤).
    pub frames: u32,
    pub heap_peak: usize,
    pub heap_limit: usize,
    /// 프레임 끝 기기 Lua 힙 (지역 변수 이름을 뺀 값, 쓰레기 포함) 의 최고 — 불러올 때 (init 까지) 는 빼고. 기기 SRAM 몫과 견준다.
    pub heap_play_max: usize,
    /// 프레임당 Lua 명령 수 (최근 1초 평균, 전체 최대).
    pub ops_avg: u32,
    pub ops_max: u32,
    /// (프레임 번호, 그 프레임이 끝난 뒤의 화면 1비트).
    pub shots: Vec<(u32, Vec<u8>)>,
    /// 만든 소리 전부 (SND_RATE, 모노 16비트). `run --wav` 가 파일로.
    pub audio: Vec<i16>,
    /// 진동이 켜져 있던 프레임 수.
    pub vibe_frames: u32,
    /// 기기 시간 어림 (devspeed, Conservative): 전체 평균 · 가장 긴 프레임 (ms).
    pub dev: Option<(crate::devspeed::Cost, f32)>,
    /// 프레임마다 (프레임 번호, Lua 명령, 어림, 그리기 일) — `run --trace`.
    pub trace: Vec<(u32, u32, crate::devspeed::Cost, mono42_runtime_sys::DrawStat)>,
    /// `--profile`: 센 프레임 수와 함수 · 줄마다 Lua 명령 수.
    pub profile: Option<(u32, mono42_runtime_sys::Profile)>,
}

impl RunReport {
    /// 한 줄 요약: `-- N frames, lua heap peak …`.
    pub fn stats_line(&self) -> String {
        format!(
            "-- {} frames, lua heap peak {:.1} KB / {} KB, ops/frame avg {} max {}",
            self.frames,
            self.heap_peak as f32 / 1024.0,
            self.heap_limit / 1024,
            self.ops_avg,
            self.ops_max
        )
    }

    /// 소리가 났으면 한 줄: 길이 · 가장 큰 값 (없으면 None).
    /// 소리 · 진동 요약 줄 (난 것만).
    pub fn extra_lines(&self) -> Vec<String> {
        let mut v: Vec<String> = self.device_line().into_iter().collect();
        v.extend(self.sound_line());
        if self.vibe_frames > 0 {
            v.push(format!("-- vibrate: {} frames", self.vibe_frames));
        }
        v
    }

    /// 기기 시간 어림 한 줄 (Lua 명령 + 그리기, docs/12-device-speed.md 「기기 속도 흉내」).
    pub fn device_line(&self) -> Option<String> {
        let (avg, max) = self.dev?;
        Some(format!(
            "-- device est ({}): avg {:.1} ms (lua {:.1} · draw {:.1}) → {:.0} fps, max {:.1} ms → {:.0} fps",
            crate::devspeed::PROFILES[0].name,
            avg.total(),
            avg.lua,
            avg.draw,
            crate::devspeed::fps(avg.total(), self.fps),
            max,
            crate::devspeed::fps(max, self.fps)
        ))
    }

    /// `--profile` 결과: 무거운 함수 · 줄 (프레임당 명령 수, 전체 중 %).
    pub fn profile_lines(&self, top_funcs: usize, top_lines: usize) -> Vec<String> {
        let Some((n, p)) = &self.profile else { return Vec::new() };
        let n = (*n).max(1) as f64;
        let total: u64 = p.funcs.iter().map(|e| e.count).sum();
        let mut v = vec![format!(
            "-- profile: {} frames, Lua ops/frame {:.0} (함수 자기 몫 · 줄 단위, C 그리기 시간은 빠짐)",
            n,
            total as f64 / n
        )];
        let pct = |c: u64| c as f64 * 100.0 / total.max(1) as f64;
        let mut f = p.funcs.clone();
        f.sort_by(|a, b| b.count.cmp(&a.count));
        v.push("--   ops/frame      %  function".into());
        for e in f.iter().take(top_funcs) {
            let name = if e.line == 0 { "(main chunk)".to_string() } else if e.name.is_empty() { "?".to_string() } else { e.name.clone() };
            v.push(format!("--   {:>9.0} {:>6.1}  {name}  {}:{}", e.count as f64 / n, pct(e.count), e.src, e.line));
        }
        let mut l = p.lines.clone();
        l.sort_by(|a, b| b.count.cmp(&a.count));
        v.push("--   ops/frame      %  line".into());
        for e in l.iter().take(top_lines) {
            v.push(format!("--   {:>9.0} {:>6.1}  {}:{}", e.count as f64 / n, pct(e.count), e.src, e.line));
        }
        v
    }

    pub fn sound_line(&self) -> Option<String> {
        let sr = mono42_runtime_sys::SND_RATE as usize;
        let on = self.audio.iter().filter(|&&s| s != 0).count();
        if on == 0 {
            return None;
        }
        let peak = self.audio.iter().map(|s| s.saturating_abs()).max().unwrap_or(0);
        Some(format!(
            "-- sound: {:.2} s of {:.2} s, peak {} ({:.0}%)",
            on as f32 / sr as f32,
            self.audio.len() as f32 / sr as f32,
            peak,
            peak as f32 * 100.0 / 32767.0
        ))
    }

    /// 기기 예산 경고 (보수적 추정, docs/07-mcp.md · docs/12-device-speed.md).
    pub fn budget_notes(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.heap_peak * 4 > self.heap_limit * 3 {
            v.push(format!(
                "주의: Lua 메모리 최고 {:.0} KB 가 한도 {} KB 의 75% 를 넘음 — 프레임마다 새 표 · 문자열을 만들지 않는지 확인",
                self.heap_peak as f32 / 1024.0,
                self.heap_limit / 1024
            ));
        } else if self.heap_play_max > HEAP_FAST {
            v.push(format!(
                "참고: 플레이 중 Lua 메모리 최고 {:.0} KB (기기 기준, 쓰레기 포함) — 기기 내장 SRAM 힙 ({} KB) 을 넘으면 PSRAM 을 같이 써서 Lua 가 3 ~ 5 배 느려짐 (device est 는 프레임마다 힙으로 반영, docs/12-device-speed.md 「PSRAM 힙」)",
                self.heap_play_max as f32 / 1024.0,
                HEAP_FAST / 1024
            ));
        }
        if self.ops_avg > OPS_BUDGET {
            v.push(format!(
                "주의: 프레임당 Lua 명령 평균 {} — 기기 {} fps 예산 {} 를 넘음 (보수적 추정: Lua 만 약 {:.0} ms, 그리기 · 소리 몫을 빼면 Lua 는 {} ms 까지). 줄이는 법: CLAUDE.md 「속도 예산」",
                self.ops_avg,
                self.fps,
                OPS_BUDGET,
                lua_ms(self.ops_avg),
                LUA_MS
            ));
        }
        if self.ops_max > OPS_PEAK {
            v.push(format!(
                "주의: 가장 무거운 프레임 Lua 명령 {} (보수적 추정 약 {:.0} ms) — 기기에서 그 프레임이 {} fps ({} ms) 를 놓칠 수 있음 (한도 {})",
                self.ops_max,
                lua_ms(self.ops_max),
                self.fps,
                1000 / self.fps.max(1),
                OPS_PEAK
            ));
        }
        v
    }
}

/// 기기 Lua 힙 중 내장 SRAM 에 드는 양 (docs/12 「메모리 배치」). 넘으면 PSRAM 을 같이 써서 Lua 가 느려진다 (device est 에 반영).
pub const HEAP_FAST: usize = crate::devspeed::HEAP_SRAM;

/// 기기 27 fps 속도 예산 — 보수적으로 (docs/12-device-speed.md 「예산」). 기준:
/// Lua 명령 하나 0.7 µs (Pico 2 실측 중 가장 느린 값: Lua 64 비트 · 코드 플래시), 한 프레임 37 ms 중 Lua 는 절반 아래 (나머지는 그리기 · 소리 · 화면 전송).
pub const LUA_US_PER_OP: f32 = 0.7;
/// 한 프레임에서 Lua 가 쓸 수 있는 시간 (ms).
pub const LUA_MS: u32 = 17;
/// 프레임당 Lua 명령 평균 한도 (≈ 17 ms / 0.7 µs, 여유를 두고 내림).
pub const OPS_BUDGET: u32 = 25_000;
/// 한 프레임 최대 (가끔 무거운 프레임 — 장면 전환 · 폭발 등도 37 ms 안에: 그리기 몫을 조금 빌린다).
pub const OPS_PEAK: u32 = 40_000;

/// 명령 수 → 기기 Lua 시간 (ms, 보수적).
pub fn lua_ms(ops: u32) -> f32 {
    ops as f32 * LUA_US_PER_OP / 1000.0
}

/// 프로젝트를 불러 `frames` 프레임 돌린다. `press` 로 버튼, `shots` 의 프레임마다 화면을 남긴다
/// (마지막 프레임은 `shot_last` 이면 늘). 오류가 나면 그 프레임 화면도 남긴다.
pub fn run_project(
    p: &Project,
    frames: u32,
    press: &Press,
    shots: &[u32],
    shot_last: bool,
    profile: Option<(u32, u32)>,
) -> RunReport {
    let mut sim = Sim::new();
    // 프로파일러는 불러오기 전에 켠다 (명령마다 hook). 그 구간 프레임만 센다.
    sim.vm_mut().set_profile(profile.is_some());
    load_project(&mut sim, p, None, false);
    let mut prof_frames = 0;
    let mut shot_v = Vec::new();
    let mut ran = 0;
    let mut ops_max = sim.vm().instr();
    let mut audio = Vec::new();
    let mut vibe_frames = 0;
    let (mut dev_sum, mut dev_max, mut dev_n) = (crate::devspeed::Cost::default(), 0.0f32, 0u32);
    let mut trace = Vec::new();
    let mut heap_play_max = 0usize;
    while ran < frames && sim.error.is_none() {
        let collect = profile.is_some_and(|(a, b)| (a..=b).contains(&ran));
        if profile.is_some() {
            sim.vm_mut().profile_collect(collect);
        }
        press.step(&mut sim, ran);
        prof_frames += u32::from(collect);
        if let Some(c) = sim.dev_last() {
            trace.push((ran, sim.vm().instr(), c, sim.vm().draw_stat()));
            dev_sum.lua += c.lua;
            dev_sum.draw += c.draw;
            dev_max = dev_max.max(c.total());
            dev_n += 1;
        }
        audio.extend(sim.take_audio(usize::MAX));
        vibe_frames += u32::from(sim.vm().vibe() > 0);
        heap_play_max = heap_play_max.max(crate::devspeed::device_heap(sim.vm().heap_used(), sim.vm().strip_bytes()));
        ops_max = ops_max.max(sim.vm().instr());
        if shots.contains(&ran) && sim.error.is_none() {
            shot_v.push((ran, sim.vm().framebuffer().to_vec()));
        }
        ran += 1;
    }
    let last = ran.saturating_sub(1);
    if (shot_last || sim.error.is_some()) && !shot_v.iter().any(|(f, _)| *f == last) {
        shot_v.push((last, sim.vm().framebuffer().to_vec()));
    }
    let prof = profile.map(|_| {
        let r = (prof_frames, sim.vm().profile());
        sim.vm_mut().set_profile(false);
        r
    });
    let vm = sim.vm();
    RunReport {
        log: sim.log.iter().map(|l| l.text.clone()).collect(),
        error: sim.error.clone(),
        fps: sim.fps,
        frames: vm.frames(),
        heap_peak: vm.heap_peak(),
        heap_limit: vm.heap_limit(),
        heap_play_max,
        ops_avg: sim.ops_stats().map_or(0, |s| s.0),
        ops_max,
        shots: shot_v,
        audio,
        vibe_frames,
        dev: (dev_n > 0).then(|| {
            let n = dev_n as f32;
            (crate::devspeed::Cost { lua: dev_sum.lua / n, draw: dev_sum.draw / n }, dev_max)
        }),
        trace,
        profile: prof,
    }
}

/// `--profile` 범위: `all` · `N` · `A-B` (프레임, 끝 포함).
pub fn parse_profile(s: &str, frames: u32) -> Result<(u32, u32), String> {
    let bad = || format!("bad --profile '{s}' (all, N or FROM-TO)");
    if s == "all" {
        return Ok((0, frames.saturating_sub(1)));
    }
    let n = |t: &str| t.trim().parse::<u32>().map_err(|_| bad());
    match s.split_once('-') {
        Some((a, b)) => {
            let (a, b) = (n(a)?, n(b)?);
            if a > b {
                return Err(bad());
            }
            Ok((a, b))
        }
        None => n(s).map(|a| (a, a)),
    }
}

/// `run DIR --link SPEC`: 시뮬레이터 둘을 이어 돌리고 (2인용으로 바로 시작) 두 계산이 같은지 본다.
fn link_run(dir: &str, o: &[(String, String)], theirs: &str) -> Result<(String, bool), String> {
    use crate::net;
    let num = |k: &str, d: u32| get(o, k).map_or(Ok(d), |s| s.parse::<u32>().map_err(|_| format!("bad {k}")));
    let frames = num("--frames", 600)?;
    let delay = num("--delay", 1)?.clamp(1, 3) as u8;
    let lag = net::Lag { ms: num("--lag", 0)?, jitter: num("--jitter", 0)?, loss: num("--loss", 0)?.min(100) };
    net::Input::parse(theirs)?; // 두 번째 쪽에서 틀리면 알아보기 어렵다
    let mine = net::Input::parse(get(o, "--press").unwrap_or(""))?;
    let p = Project::open(Path::new(dir))?;
    let data = get(o, "--data").unwrap_or("").as_bytes().to_vec();
    let start = net::Start::new(&p, None, mono42_runtime_sys::NET_INPUT, data, delay, lag);
    let r = net::run_linked(&start, frames, mine, theirs, num("--pace", 0)? != 0)?;
    let ok = r.ok(frames);
    let mut out = String::new();
    for (n, s) in [(1, &r.a), (2, &r.b)] {
        for l in s.log.iter().filter(|l| !l.starts_with("── ")) {
            out.push_str(&format!("P{n}| {l}\n"));
        }
    }
    for (n, s) in [(1, &r.a), (2, &r.b)] {
        out.push_str(&format!(
            "-- P{n}: {} frames · check {:04x} · waited {} · resync {}{}\n",
            s.frames, s.check, s.late, s.resyncs,
            if s.ended != 0 { format!(" · {}", net::end_text(s.ended)) } else { String::new() }
        ));
        if let Some(e) = &s.error {
            out.push_str(&format!("-- P{n} ERROR\n{e}\n"));
        }
    }
    out.push_str(&format!(
        "-- {} · screens {} · {:.1} s\n",
        if ok { "IN SYNC" } else { "NOT IN SYNC" },
        if r.a.screen == r.b.screen { "same" } else { "differ" },
        r.secs
    ));
    if let Some(png) = get(o, "--png") {
        let scale: usize = num("--scale", 2)?.clamp(1, 8) as usize;
        std::fs::write(png, encode_png(&r.fb, scale)).map_err(|e| format!("{png}: {e}"))?;
        out.push_str(&format!("-- screen (P1): {png}\n"));
    }
    Ok((out, ok))
}

pub fn run_cmd(args: &[String]) -> Result<(String, bool), String> {
    let (dir, o) = opts(args, RUN_USAGE, &["--frames", "--press", "--png", "--scale", "--wav", "--trace", "--profile", "--link", "--data", "--delay", "--lag", "--jitter", "--loss", "--pace"])?;
    if let Some(theirs) = get(&o, "--link") {
        return link_run(&dir, &o, theirs);
    }
    let trace: Option<f32> = get(&o, "--trace").map(|s| s.parse().map_err(|_| "bad --trace (ms)")).transpose()?;
    let frames: u32 = get(&o, "--frames").map_or(Ok(120), |s| s.parse()).map_err(|_| "bad --frames")?;
    let scale: usize = get(&o, "--scale").map_or(Ok(2), |s| s.parse()).map_err(|_| "bad --scale")?;
    let press = parse_press(get(&o, "--press").unwrap_or(""))?;
    let p = Project::open(Path::new(&dir))?;
    let png = get(&o, "--png");
    let profile = get(&o, "--profile").map(|s| parse_profile(s, frames)).transpose()?;
    let r = run_project(&p, frames, &press, &[], png.is_some(), profile);

    let mut out = String::new();
    for l in &r.log {
        out.push_str(l);
        out.push('\n');
    }
    if let Some(ms) = trace {
        // 기기 어림이 ms 이상인 프레임마다: 어림 · 명령 수 · 그리기 일
        for (f, ops, c, d) in r.trace.iter().filter(|t| t.2.total() >= ms) {
            out.push_str(&format!(
                "-- frame {f:>4}: {:>6.1} ms (lua {:>5.1} · draw {:>5.1}) ops {:>6} | poly {} rows {} edges {} calls · span {} ({} B) · pset {} · bits {} · spr {} · glyph {} · copy {} · fog {} · iso {} · stroke {} rows {} · cam {} · caps {} rows {} px {} out {}\n",
                c.total(), c.lua, c.draw, ops, d.poly_rows, d.poly_edges, d.polys, d.span, d.span_bytes, d.pset, d.bits, d.spr_rows, d.glyph, d.copy, d.fog_px, d.iso_cells, d.strokes, d.stroke_rows, d.cam_pts, d.caps, d.cap_rows, d.cap_px, d.cap_out
            ));
        }
    }
    out.push_str(&r.stats_line());
    out.push('\n');
    for l in r.profile_lines(25, 15) {
        out.push_str(&l);
        out.push('\n');
    }
    for n in r.budget_notes() {
        out.push_str(&format!("-- {n}\n"));
    }
    if let Some(c) = p.cover_problem() {
        out.push_str(&format!("-- 주의: {c}\n"));
    }
    for l in r.extra_lines() {
        out.push_str(&l);
        out.push('\n');
    }
    if let Some(wav) = get(&o, "--wav") {
        std::fs::write(wav, encode_wav(&r.audio)).map_err(|e| format!("{wav}: {e}"))?;
        out.push_str(&format!("-- sound file: {wav}\n"));
    }
    if let (Some(png), Some((_, fb))) = (png, r.shots.last()) {
        std::fs::write(png, encode_png(fb, scale.clamp(1, 8))).map_err(|e| format!("{png}: {e}"))?;
        out.push_str(&format!("-- screen: {png}\n"));
    }
    if let Some(e) = &r.error {
        out.push_str(&format!("-- ERROR\n{e}\n"));
    }
    Ok((out, r.error.is_none()))
}

/// 소리 → WAV 바이트 (PCM 16비트 모노, SND_RATE).
pub fn encode_wav(samples: &[i16]) -> Vec<u8> {
    let rate = mono42_runtime_sys::SND_RATE;
    let data = samples.len() as u32 * 2;
    let mut w = Vec::with_capacity(44 + data as usize);
    w.extend_from_slice(b"RIFF");
    w.extend_from_slice(&(36 + data).to_le_bytes());
    w.extend_from_slice(b"WAVEfmt ");
    w.extend_from_slice(&16u32.to_le_bytes());
    for v in [1u16, 1u16] {
        w.extend_from_slice(&v.to_le_bytes());
    }
    w.extend_from_slice(&rate.to_le_bytes());
    w.extend_from_slice(&(rate * 2).to_le_bytes());
    for v in [2u16, 16u16] {
        w.extend_from_slice(&v.to_le_bytes());
    }
    w.extend_from_slice(b"data");
    w.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        w.extend_from_slice(&s.to_le_bytes());
    }
    w
}

/// 1비트 화면 → 흑백 PNG 바이트 (정수 배).
pub fn encode_png(fb: &[u8], scale: usize) -> Vec<u8> {
    let (w, h) = (rt::SCREEN_W * scale, rt::SCREEN_H * scale);
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x / scale, y / scale);
            let black = fb[sy * rt::FB_STRIDE + sx / 8] & (0x80 >> (sx % 8)) != 0;
            px[y * w + x] = if black { 0 } else { 255 };
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Grayscale);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().expect("png header");
        wr.write_image_data(&px).expect("png data");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_spec() {
        let p = parse_press("0-2:right+a, 5:start").unwrap();
        assert_eq!(p.keys.len(), 2);
        assert!(p.held(1).get(shell::Btn::Right) && p.held(1).get(shell::Btn::A));
        assert!(!p.held(3).get(shell::Btn::Right));
        assert!(p.held(5).get(shell::Btn::Start));
        assert!(parse_press("x:right").is_err() && parse_press("1:jump").is_err());
        let t = parse_press("3-4:@120x80, 4:a+@7X9").unwrap();
        assert_eq!((t.touch_at(2), t.touch_at(3), t.touch_at(4)), (None, Some((120, 80)), Some((7, 9))));
        assert!(t.held(4).get(shell::Btn::A));
        assert!(parse_press("1:@12").is_err() && parse_press("1:@ax3").is_err());
        let g = parse_press("2-3:^0.5x-0.25").unwrap();
        assert_eq!((g.tilt_at(1), g.tilt_at(2)), ((0.0, 0.0), (0.5, -0.25)));
        assert!(parse_press("1:^2x0").is_err() && parse_press("1:^0.1").is_err());
    }

    /// 틀마다: 만들고 → 창 없이 돌려서 오류가 없다 (모으기는 대화를 넘기고 움직여 본다).
    #[test]
    fn every_builtin_template_runs() {
        for t in project::builtin_templates() {
            let d = std::env::temp_dir().join(format!("mono42-run-{}-{}", std::process::id(), t.info.name));
            let _ = std::fs::remove_dir_all(&d);
            Project::create(&d, &t, "시험").unwrap();
            let png = d.join("shot.png");
            let args: Vec<String> = [
                d.to_str().unwrap(),
                "--frames",
                "200",
                "--press",
                "10:a,20:a,30-120:right,130:a,140-190:down+left",
                "--png",
                png.to_str().unwrap(),
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            let (out, ok) = run_cmd(&args).unwrap();
            assert!(ok, "{}: {out}", t.info.name);
            assert!(out.contains("-- 200 frames"), "{out}");
            assert!(std::fs::metadata(&png).unwrap().len() > 100);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
