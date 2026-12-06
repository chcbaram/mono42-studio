//! 시뮬레이터: 게임 런타임(C + Lua)을 30 fps 로 돌리고, 기록 · 오류 · 통계를 모은다.
//!
//! 화면 갱신(egui)과 게임 프레임은 따로 간다: 지난 시간만큼 게임 프레임을 돌린다 (한 번에 최대 3 프레임,
//! 창이 멈췄다 돌아와도 몰아서 돌지 않게).

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mono42_runtime_sys::Vm;

use crate::shell::Buttons;

/// 기록 줄 수 상한 (넘으면 오래된 것부터 버린다).
const LOG_MAX: usize = 500;
const MAX_CATCH_UP: u32 = 3;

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
    /// 지금 돌고 있는 스크립트 (편집기와 다르면 "고쳤지만 아직 안 돌림").
    pub loaded_src: Option<String>,
    pub error: Option<String>,
    pub log: VecDeque<LogLine>,
    /// 최근 1초(fps 프레임)의 프레임당 Lua 명령 수. STATS 는 평균 · 최대를 보인다 (프레임마다 바뀌는 값은 읽기 어렵다).
    ops: VecDeque<u32>,
}

impl Sim {
    pub fn new() -> Self {
        let mut vm = Vm::lock();
        vm.cls(0);
        Self {
            vm,
            fps: 30,
            paused: false,
            last: None,
            acc: Duration::ZERO,
            loaded_src: None,
            error: None,
            log: VecDeque::new(),
            ops: VecDeque::new(),
        }
    }

    fn push(&mut self, text: String, err: bool) {
        if self.log.len() >= LOG_MAX {
            self.log.pop_front();
        }
        self.log.push_back(LogLine { text, err });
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
        self.vm.set_fps(self.fps);
        let r = self.vm.load(src, name);
        self.push(format!("── load {name} ──"), false);
        self.pull_log();
        self.loaded_src = Some(src.to_string());
        self.error = r.err();
        self.last = None;
        self.acc = Duration::ZERO;
        self.paused = false;
        self.ops.clear();
    }

    /// 지난 시간만큼 게임 프레임을 돌린다. 돌았으면 true (화면을 다시 올려야 함).
    pub fn tick(&mut self, buttons: Buttons, now: Instant) -> bool {
        if self.paused || !self.vm.running() {
            self.last = None;
            return false;
        }
        let dt = self.last.map_or(Duration::ZERO, |l| now - l);
        self.last = Some(now);
        let step = Duration::from_secs(1) / self.fps;
        self.acc = (self.acc + dt).min(step * MAX_CATCH_UP);
        let mut ran = self.vm.frames() == 0; // 첫 프레임은 바로
        if ran {
            self.acc = Duration::ZERO;
            self.frame(buttons);
        }
        while self.acc >= step && self.vm.running() {
            self.acc -= step;
            self.frame(buttons);
            ran = true;
        }
        ran
    }

    /// 한 프레임 (멈춤 상태의 한 프레임씩에도 쓴다).
    pub fn frame(&mut self, buttons: Buttons) {
        if let Err(e) = self.vm.frame(buttons.0) {
            if self.error.is_none() {
                self.error = Some(e);
            }
        }
        self.pull_log();
        if self.ops.len() >= self.fps.max(1) as usize {
            self.ops.pop_front();
        }
        self.ops.push_back(self.vm.instr());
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
        sim.load(include_str!("../assets/sample/main.lua"), "main.lua");
        assert!(sim.error.is_none(), "{:?}", sim.error);
        let right = Buttons(1 << crate::shell::Btn::Right as u8);
        let a = Buttons(1 << crate::shell::Btn::A as u8);
        for i in 0..120 {
            sim.frame(if i % 2 == 0 { right } else { a });
        }
        assert!(sim.error.is_none(), "{:?}", sim.error);
        assert_eq!(sim.vm().frames(), 120);
        assert!(sim.log.iter().any(|l| l.text == "시작!"));
        assert!(sim.log.iter().any(|l| l.text == "안녕!"));
        // 위 글자 줄 · 아래 검은 띠가 그려졌다
        assert!((0..400).all(|x| sim.vm().pixel(x, 21) == 1));
        assert_eq!(sim.vm().pixel(399, 299), 1);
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
}
