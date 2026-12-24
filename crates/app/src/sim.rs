//! 시뮬레이터: 게임 런타임(C + Lua)를 cart.json 의 fps (기본 27) 로 돌리고, 기록 · 오류 · 통계를 모은다.
//!
//! 화면 갱신(egui)과 게임 프레임은 따로 간다: 지난 시간만큼 게임 프레임을 돌린다 (한 번에 최대 3 프레임,
//! 창이 멈췄다 돌아와도 몰아서 돌지 않게).
//! 기기 속도 흉내 (`pace`): 프레임마다 기기 시간을 어림해서 (`devspeed`), 그만큼 지나야 다음 프레임을 돌린다 —
//! 무거운 프레임에서 기기처럼 게임이 느려지고 끊긴다.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mono42_runtime_sys::{Vm, SND_RATE};

use crate::devspeed::{self, Cost, Profile};
use crate::shell::Buttons;

/// 기록 줄 수 상한 (넘으면 오래된 것부터 버린다).
const LOG_MAX: usize = 500;
const MAX_CATCH_UP: u32 = 3;
/// 아직 스피커로 보내지 않은 소리 상한 (샘플). 넘으면 오래된 것을 버린다 (꺼내 가는 곳이 없을 때 쌓이지 않게).
const AUDIO_MAX: usize = SND_RATE as usize / 2;

pub struct LogLine {
    pub text: String,
    pub err: bool,
}

pub struct Sim {
    vm: Vm,
    pub fps: u32,
    pub paused: bool,
    last: Option<Instant>,
    acc: Duration,
    pub error: Option<String>,
    pub log: VecDeque<LogLine>,
    /// 지금까지 쌓은 기록 줄 수 (버린 것 포함). 새로 생긴 줄 찾기용 (studio_press).
    pub pushed: u64,
    /// 최근 1초(fps 프레임)의 프레임당 Lua 명령 수. STATS 는 평균 · 최대를 보인다 (프레임마다 바뀌는 값은 읽기 어렵다).
    ops: VecDeque<u32>,
    /// 기기 시간 어림의 가정 · 그 시간대로 프레임을 늦출지 (Run > Device speed).
    pub profile: Profile,
    pub pace: bool,
    /// 최근 1초의 프레임마다 기기 시간 어림.
    dev: VecDeque<Cost>,
    /// 최근 1초에 실제로 돈 프레임 시각 (오버레이의 FPS).
    ran_at: VecDeque<Instant>,
    /// 다음 프레임까지 (pace 면 지난 프레임의 기기 시간, 아니면 1 / fps).
    step: Duration,
    /// 게임 프레임마다 만든 소리 (SND_RATE, 모노). 앱이 스피커로, `run --wav` 는 파일로 꺼내 간다.
    audio: VecDeque<i16>,
    /// 불러온 뒤 만든 샘플 수 · 돈 프레임 수 (프레임마다 SND_RATE / fps 를 소수 없이 맞추기).
    audio_made: u64,
    audio_frames: u64,
    /// 지금까지 만든 소리 중 가장 큰 값 (시험 · 통계: 소리가 났나).
    pub audio_peak: i16,
    /// 상대 시뮬레이터와 이어진 줄 (net.rs). 있으면 두 버튼이 모인 프레임만 돈다.
    pub(crate) net: Option<crate::net::Wire>,
    net_loading: bool,
    net_paused: bool,
    pub(crate) net_t0: Instant,
    /// 게임이 `net.start` 를 불렀다: (mode, data). 호스트가 꺼내 상대를 붙인다.
    pub net_want: Option<(u8, Vec<u8>)>,
    /// 연결이 끝났다: (mode, 까닭). mode INPUT 이었으면 호스트가 게임을 다시 불러온다.
    pub net_ended: Option<(u8, u8)>,
}

/// 창 없이 시험할 때의 시각: 2026-01-01 (목) 09:00:00. 같은 입력이면 같은 결과가 나오게 고정.
pub const TEST_CLOCK: i64 = 1_767_258_000;

impl Sim {
    pub fn new() -> Self {
        let mut vm = Vm::lock();
        vm.cls(0);
        vm.set_clock(TEST_CLOCK); // Studio 는 프레임마다 PC 시각으로 (set_clock)
        Self {
            vm,
            fps: crate::project::default_fps(),
            paused: false,
            last: None,
            acc: Duration::ZERO,
            error: None,
            log: VecDeque::new(),
            pushed: 0,
            ops: VecDeque::new(),
            profile: devspeed::PROFILES[0],
            pace: false,
            dev: VecDeque::new(),
            ran_at: VecDeque::new(),
            step: Duration::from_secs(1) / crate::project::default_fps(),
            audio: VecDeque::new(),
            audio_made: 0,
            audio_frames: 0,
            audio_peak: 0,
            net: None,
            net_loading: false,
            net_paused: false,
            net_t0: Instant::now(),
            net_want: None,
            net_ended: None,
        }
    }

    pub(crate) fn vm_net(&mut self) -> &mut Vm {
        &mut self.vm
    }

    /// 상대와 붙었다. 바로 이어서 게임을 불러온다 (그 load 는 연결을 끊지 않는다).
    pub(crate) fn net_start(&mut self, cfg: &mono42_runtime_sys::NetCfg, wire: crate::net::Wire) {
        self.net_leave();
        if let Err(e) = self.vm.net_begin(cfg) {
            self.push(e, true);
            return;
        }
        self.net = Some(wire);
        self.net_loading = true;
        self.net_paused = false;
        self.net_ended = None;
        self.net_t0 = Instant::now();
    }
    pub(crate) fn net_loaded(&mut self) {
        self.net_loading = false;
    }

    /// 다음에 화면을 깨울 때까지: 이어져 있으면 온 버튼을 바로 쓰게 짧게.
    pub fn net_repaint(&self) -> Duration {
        if self.net.is_some() { Duration::from_millis(4) } else { Duration::from_secs(1) / self.fps.max(1) }
    }

    fn push(&mut self, text: String, err: bool) {
        if self.log.len() >= LOG_MAX {
            self.log.pop_front();
        }
        self.log.push_back(LogLine { text, err });
        self.pushed += 1;
    }

    /// 런타임 기록을 꺼내 쌓는다. 런타임 오류는 `ERROR ` 로 시작한다.
    fn pull_log(&mut self) {
        for l in self.vm.drain_log() {
            let err = l.starts_with("ERROR ");
            self.push(l, err);
        }
    }

    /// 스크립트를 불러 `init()` 까지. 실패하면 오류를 남기고 멈춘다.
    pub fn load(&mut self, src: &str, name: &str) {
        if !std::mem::take(&mut self.net_loading) {
            self.net_leave(); // 하던 2인용은 여기서 끝난다
        }
        self.net_want = None;
        self.vm.set_fps(self.fps);
        let r = self.vm.load(src, name);
        self.push(format!("── load {name} ──"), false);
        self.pull_log();
        self.error = r.err();
        self.last = None;
        self.acc = Duration::ZERO;
        self.paused = false;
        self.ops.clear();
        self.dev.clear();
        self.ran_at.clear();
        self.step = Duration::from_secs(1) / self.fps.max(1);
        self.audio.clear();
        self.audio_made = 0;
        self.audio_frames = 0;
        self.audio_peak = 0;
    }

    /// 현지 시각 (초, 시간대 포함). 런타임이 프레임마다 이어 센다.
    pub fn set_clock(&mut self, sec: i64) {
        self.vm.set_clock(sec);
    }

    /// 기울기 (g, 놓은 판 = 0, 0).
    pub fn set_tilt(&mut self, x: f32, y: f32) {
        self.vm.set_tilt(x, y);
    }

    /// 터치 자리 (화면 픽셀, 안 닿았으면 None). 바꿀 때까지 프레임마다 그대로.
    pub fn set_touch(&mut self, t: Option<(i32, i32)>) {
        self.vm.set_touch(t);
    }

    /// `snd.voice` 가 읽을 프로젝트 폴더 (None = 불러온 파일 묶음에서만).
    pub fn set_sound_root(&mut self, dir: Option<std::path::PathBuf>) {
        self.vm.set_sound_root(dir);
    }

    /// 만들어 둔 소리를 꺼낸다 (최대 `max` 샘플).
    pub fn take_audio(&mut self, max: usize) -> Vec<i16> {
        let n = max.min(self.audio.len());
        self.audio.drain(..n).collect()
    }

    /// require 로 읽을 파일들 · 저장 파일 내용(None = 빈 저장)과 함께 불러온다 (프로젝트).
    pub fn load_files(
        &mut self,
        files: std::collections::BTreeMap<String, Vec<u8>>,
        save: Option<Vec<u8>>,
        src: &str,
        name: &str,
    ) {
        self.vm.set_files(files);
        self.vm.set_save(save);
        self.load(src, name);
    }

    /// 게임이 새로 쓴 저장 파일 내용 (바뀌었을 때 한 번). 호스트가 파일로 옮긴다.
    pub fn take_save(&mut self) -> Option<Vec<u8>> {
        self.vm.take_save()
    }

    /// 쓰기 간격 때문에 미뤄 둔 저장까지 지금 꺼낸다 (다시 불러오기 · 프로젝트 바꾸기 · 끝내기 전에).
    pub fn flush_save(&mut self) -> Option<Vec<u8>> {
        self.vm.flush_save();
        self.vm.take_save()
    }

    /// 불러오기 전에 실패 (첫 파일이 없음 등): 오류를 남기고 멈춘 상태로.
    pub fn fail(&mut self, msg: String) {
        self.vm.close();
        self.push(format!("ERROR {msg}"), true);
        self.error = Some(msg);
        self.ops.clear();
        self.dev.clear();
    }

    /// 기록에 한 줄 (Studio 알림: 파일 바뀜 · 저장 등).
    pub fn note(&mut self, text: impl Into<String>, err: bool) {
        self.push(text.into(), err);
    }

    /// 지난 시간만큼 게임 프레임을 돌린다. 돌았으면 true (화면을 다시 올려야 함).
    pub fn tick(&mut self, buttons: Buttons, now: Instant) -> bool {
        if self.net.is_some() {
            if self.paused != self.net_paused {
                self.net_paused = self.paused;
                self.vm.net_pause(self.paused); // 상대에게 「멈췄다」
            }
            self.net_pump();
        }
        if self.paused || !self.vm.running() {
            self.last = None;
            return false;
        }
        let dt = self.last.map_or(Duration::ZERO, |l| now - l);
        self.last = Some(now);
        let base = Duration::from_secs(1) / self.fps;
        if !self.pace {
            self.step = base;
        }
        // 이어져 있으면 몰아서 돌지 않는다 (상대를 기다린 뒤 갑자기 빨라 보인다)
        self.acc = (self.acc + dt).min(self.step * if self.net.is_some() { 1 } else { MAX_CATCH_UP });
        let mut ran = self.vm.frames() == 0; // 첫 프레임은 바로
        if ran {
            self.acc = Duration::ZERO;
            ran = self.frame(buttons);
            if ran {
                self.ran_at.push_back(now);
            }
        }
        while self.acc >= self.step && self.vm.running() {
            let step = self.step;
            if !self.frame(buttons) {
                break; // 상대 버튼을 기다린다: 이 프레임 몫을 그대로 두고 다음 화면 때 다시
            }
            self.acc = self.acc.saturating_sub(step);
            self.ran_at.push_back(now);
            ran = true;
        }
        while self.ran_at.front().is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(1)) {
            self.ran_at.pop_front();
        }
        ran
    }

    /// 한 프레임 (멈춤 상태의 한 프레임씩에도 쓴다). 상대 버튼을 기다리느라 못 돌았으면 false.
    pub fn frame(&mut self, buttons: Buttons) -> bool {
        if self.net.is_some() {
            return self.net_frame(buttons);
        }
        self.frame_now(buttons, false);
        true
    }

    /// `net` = 버튼은 이미 들어갔다 (net_step).
    pub(crate) fn frame_now(&mut self, buttons: Buttons, net: bool) {
        let r = if net { self.vm.net_frame() } else { self.vm.frame(buttons.0) };
        if let Some(w) = self.vm.net_request() {
            self.net_want = Some(w);
        }
        if let Err(e) = r {
            if self.error.is_none() {
                self.error = Some(e);
            }
        }
        self.pull_log();
        // 이 프레임 몫의 소리 (16 kHz · 27 fps 면 592 · 593 샘플을 번갈아)
        self.audio_frames += 1;
        let want = self.audio_frames * SND_RATE as u64 / self.fps.max(1) as u64;
        let n = (want - self.audio_made) as usize;
        self.audio_made = want;
        let mut buf = vec![0i16; n];
        self.vm.audio(&mut buf);
        for &s in &buf {
            self.audio_peak = self.audio_peak.max(s.saturating_abs());
        }
        self.audio.extend(buf);
        if self.audio.len() > AUDIO_MAX {
            let drop = self.audio.len() - AUDIO_MAX;
            self.audio.drain(..drop);
        }
        if self.ops.len() >= self.fps.max(1) as usize {
            self.ops.pop_front();
        }
        self.ops.push_back(self.vm.instr());
        let c = devspeed::estimate(
            self.vm.instr(),
            &self.vm.draw_stat(),
            self.profile,
            devspeed::device_heap(self.vm.heap_used(), self.vm.strip_bytes()),
        );
        if self.dev.len() >= self.fps.max(1) as usize {
            self.dev.pop_front();
        }
        self.dev.push_back(c);
        let base = Duration::from_secs(1) / self.fps.max(1);
        self.step = if self.pace { base.max(Duration::from_secs_f32(c.total() / 1000.0)) } else { base };
    }

    /// 최근 1초에 실제로 돈 프레임 수 (멈춰 있으면 0).
    pub fn real_fps(&self) -> u32 {
        if self.running() { self.ran_at.len() as u32 } else { 0 }
    }

    /// 최근 1초의 프레임마다 기기 시간 어림 (오래된 것부터).
    pub fn dev_history(&self) -> impl Iterator<Item = &Cost> {
        self.dev.iter()
    }

    /// 마지막 프레임의 기기 시간 어림.
    pub fn dev_last(&self) -> Option<Cost> {
        self.dev.back().copied()
    }

    /// 최근 1초의 기기 시간 어림: (평균, 가장 긴 프레임 ms).
    pub fn dev_stats(&self) -> Option<(Cost, f32)> {
        let n = self.dev.len() as f32;
        if n == 0.0 {
            return None;
        }
        let lua = self.dev.iter().map(|c| c.lua).sum::<f32>() / n;
        let draw = self.dev.iter().map(|c| c.draw).sum::<f32>() / n;
        let max = self.dev.iter().map(|c| c.total()).fold(0.0, f32::max);
        Some((Cost { lua, draw }, max))
    }

    /// 최근 1초의 프레임당 Lua 명령 수 (평균, 최대). 아직 돈 프레임이 없으면 None.
    pub fn ops_stats(&self) -> Option<(u32, u32)> {
        let n = self.ops.len() as u64;
        if n == 0 {
            return None;
        }
        let sum: u64 = self.ops.iter().map(|&v| v as u64).sum();
        Some(((sum / n) as u32, self.ops.iter().copied().max().unwrap_or(0)))
    }

    /// 지금 화면이 돌고 있나 (불러왔고, 오류 없고, 멈추지 않음).
    pub fn running(&self) -> bool {
        self.vm.running() && !self.paused
    }
    pub fn vm(&self) -> &Vm {
        &self.vm
    }
    pub fn vm_mut(&mut self) -> &mut Vm {
        &mut self.vm
    }
    pub fn clear_log(&mut self) {
        self.log.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 예시 게임이 오류 없이 불리고, 버튼을 눌러도 계속 돈다.
    #[test]
    fn sample_game_runs() {
        let mut sim = Sim::new();
        let t = crate::project::builtin_templates().into_iter().find(|t| t.info.name == "collect").unwrap();
        crate::cli::load_project(&mut sim, &crate::project::Project::scratch(&t), None, false);
        assert!(sim.error.is_none(), "{:?}", sim.error);
        let right = Buttons(1 << crate::shell::Btn::Right as u8);
        let a = Buttons(1 << crate::shell::Btn::A as u8);
        for i in 0..120 {
            sim.frame(if i % 2 == 0 { right } else { a });
        }
        assert!(sim.error.is_none(), "{:?}", sim.error);
        assert_eq!(sim.vm().frames(), 120);
        // 위 제목 줄 밑선 · 아래 검은 안내 띠가 그려졌다
        assert!((0..400).all(|x| sim.vm().pixel(x, 21) == 1));
        assert_eq!(sim.vm().pixel(399, 299), 1);
    }

    /// RPG 킷 틀: 제목 → 새 게임 (소개 대사) → 걷기 → 자동 저장 → 다시 불러 이어하기.
    #[test]
    fn rpg_kit_new_game_and_continue() {
        let t = crate::project::builtin_templates().into_iter().find(|t| t.info.name == "rpg").unwrap();
        let p = crate::project::Project::scratch(&t);
        let mut sim = Sim::new();
        crate::cli::load_project(&mut sim, &p, None, false);
        let a = Buttons(1 << crate::shell::Btn::A as u8);
        let right = Buttons(1 << crate::shell::Btn::Right as u8);
        let tap = |sim: &mut Sim, b: Buttons| {
            sim.frame(b);
            for _ in 0..5 {
                sim.frame(Buttons::default());
            }
        };
        // 대화창 위 테두리 (400×300 아래, 글 3줄 상자) 가 그려져 있나
        let dialog = |sim: &Sim| (8..392).all(|x| sim.vm().pixel(x, 228) == 1);
        sim.frame(Buttons::default());
        assert_eq!(sim.vm().pixel(399, 0), 0, "title screen is blank at the top");
        tap(&mut sim, a); // 제목 → 새 게임, 소개 대사
        assert!(dialog(&sim), "intro dialog");
        for _ in 0..3 {
            tap(&mut sim, a); // 소개 대사 3쪽
        }
        assert!(!dialog(&sim));
        for _ in 0..40 {
            sim.frame(right);
        }
        assert!(sim.error.is_none(), "{:?}", sim.error);
        assert_eq!(sim.vm().pixel(399, 0), 1, "field: black status bar");
        let save = sim.flush_save().expect("auto save after the intro");
        let text = String::from_utf8_lossy(&save).into_owned();
        assert!(text.contains("room = \"village\""), "{text}");

        // 저장을 넣고 다시 불러온다 → 제목에서 A → 이어하기 (첫 칸) A → 필드
        let files = p.lua_files();
        let src = String::from_utf8(files["main.lua"].clone()).unwrap();
        sim.load_files(files, Some(save), &src, "main.lua");
        tap(&mut sim, a);
        tap(&mut sim, a);
        assert!(sim.error.is_none(), "{:?}", sim.error);
        assert_eq!(sim.vm().pixel(399, 0), 1, "continued into the field");
        assert!(!dialog(&sim), "continue skips the intro");
    }

    /// games/baram (「바람의 펌웨어 수련기」를 RPG 킷으로 옮긴 것): 엔진이 틀과 같고, 불러와 소개 대사 → 필드까지 돈다.
    #[test]
    fn baram_game_runs() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/baram");
        let engine = std::fs::read_to_string(dir.join("rpg.lua")).unwrap();
        assert_eq!(
            engine,
            include_str!("../assets/templates/rpg/rpg.lua"),
            "games/baram/rpg.lua 를 틀의 rpg.lua 와 같게 (cp crates/app/assets/templates/rpg/rpg.lua games/baram/)"
        );
        let p = crate::project::Project::open(&dir).unwrap();
        let mut sim = Sim::new();
        crate::cli::load_project(&mut sim, &p, None, false);
        let a = Buttons(1 << crate::shell::Btn::A as u8);
        for _ in 0..4 {
            sim.frame(a);
            for _ in 0..5 {
                sim.frame(Buttons::default());
            }
        }
        for _ in 0..30 {
            sim.frame(Buttons(1 << crate::shell::Btn::Down as u8));
        }
        assert!(sim.error.is_none(), "{:?}", sim.error);
        assert_eq!(sim.vm().pixel(399, 0), 1, "field: black status bar");
        assert!(sim.vm().heap_peak() < 240 * 1024, "lua heap peak {}", sim.vm().heap_peak());
    }

    #[test]
    fn error_is_kept_and_stops() {
        let mut sim = Sim::new();
        sim.load("function update() error('boom') end", "main.lua");
        assert!(sim.error.is_none());
        sim.frame(Buttons::default());
        let e = sim.error.clone().unwrap();
        assert!(e.contains("boom") && e.contains("main.lua:1"), "{e}");
        assert!(!sim.running());
        assert!(sim.log.iter().any(|l| l.err));
    }

    /// Device speed: 무거운 프레임 (Lua 반복 + 화면 채우기) 은 기기 어림 시간만큼 늦게 돈다.
    #[test]
    fn device_pace_slows_heavy_frames() {
        let src = "function draw() for i = 1, 200000 do end rect(0, 0, 400, 300, 1, true) end";
        let count = |pace: bool| {
            let mut sim = Sim::new();
            sim.pace = pace;
            sim.load(src, "main.lua");
            let t0 = Instant::now();
            let mut n = 0;
            for i in 0..=100 {
                // 1 초를 10 ms 씩
                if sim.tick(Buttons::default(), t0 + Duration::from_millis(i * 10)) {
                    n = sim.vm().frames();
                }
            }
            (n, sim.dev_stats().unwrap().0)
        };
        let (fast, _) = count(false);
        let (slow, c) = count(true);
        // 명령 수십만 × 0.7 µs → 프레임마다 수십 ms 넘게: 1 초에 27 프레임보다 훨씬 적게
        assert!(fast >= crate::project::default_fps(), "{fast}");
        assert!(c.total() > 100.0, "{c:?}");
        assert!((2..12).contains(&slow), "{slow} frames, est {c:?}");
        assert!(c.draw > 1.5, "rect fill counted: {c:?}");
    }
}
