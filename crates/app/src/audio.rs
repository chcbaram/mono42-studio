//! 시뮬레이터 소리를 스피커로 (cpal: macOS CoreAudio · Windows WASAPI · Linux ALSA).
//!
//! 게임은 프레임마다 16 kHz 모노 샘플을 만든다 ([`crate::sim::Sim::take_audio`]). 여기서는 그것을 고리 버퍼에 쌓고,
//! 오디오 스레드가 장치 표본율로 늘려 (선형 보간) 내보낸다. 지연이 길어지면 오래된 것을 버린다.
//! 장치가 없으면 (CI · 소리 장치 없는 기계) 조용히 소리 없이 간다.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use mono42_runtime_sys::SND_RATE;

/// 쌓아 둘 최대 · 줄일 때 남길 샘플 (지연 상한 약 0.15 초 → 0.08 초).
const MAX_QUEUE: usize = SND_RATE as usize * 15 / 100;
const KEEP_QUEUE: usize = SND_RATE as usize * 8 / 100;
/// 비었다가 다시 시작할 때 이만큼 모이면 내보낸다 (화면 갱신이 들쭉날쭉해도 끊기지 않게).
const PRIME: usize = SND_RATE as usize * 4 / 100;

#[derive(Default)]
struct Queue {
    q: VecDeque<i16>,
    primed: bool,
}

pub struct Audio {
    _stream: Option<cpal::Stream>,
    queue: Arc<Mutex<Queue>>,
    /// 장치 이름 (없으면 None — 소리 없이).
    pub device: Option<String>,
}

impl Audio {
    pub fn new() -> Self {
        let queue = Arc::new(Mutex::new(Queue::default()));
        let (stream, device) = match open(queue.clone()) {
            Ok((s, d)) => (Some(s), Some(d)),
            Err(_) => (None, None),
        };
        Self { _stream: stream, queue, device }
    }

    /// 게임이 만든 소리를 넣는다.
    pub fn push(&self, samples: &[i16]) {
        if self._stream.is_none() || samples.is_empty() {
            return;
        }
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.q.extend(samples.iter().copied());
        if q.q.len() > MAX_QUEUE {
            let drop = q.q.len() - KEEP_QUEUE;
            q.q.drain(..drop);
        }
    }

    /// 쌓인 소리를 버린다 (멈춤 · 다시 불러오기 · 소리 끔).
    pub fn clear(&self) {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.q.clear();
        q.primed = false;
    }
}

fn open(queue: Arc<Mutex<Queue>>) -> Result<(cpal::Stream, String), String> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no output device")?;
    let name = device.id().map(|i| i.to_string()).unwrap_or_else(|_| "audio".into());
    let config = device.default_output_config().map_err(|e| e.to_string())?;
    let fmt = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let s = match fmt {
        cpal::SampleFormat::F32 => build::<f32>(&device, &config, queue),
        cpal::SampleFormat::I16 => build::<i16>(&device, &config, queue),
        cpal::SampleFormat::I32 => build::<i32>(&device, &config, queue),
        cpal::SampleFormat::U16 => build::<u16>(&device, &config, queue),
        cpal::SampleFormat::F64 => build::<f64>(&device, &config, queue),
        f => return Err(format!("sample format {f}")),
    }?;
    s.play().map_err(|e| e.to_string())?;
    Ok((s, name))
}

fn build<T>(device: &cpal::Device, config: &cpal::StreamConfig, queue: Arc<Mutex<Queue>>) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let step = SND_RATE as f64 / config.sample_rate as f64;
    let (mut frac, mut prev, mut cur) = (1.0f64, 0f32, 0f32);
    device
        .build_output_stream(
            *config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
                if !q.primed && q.q.len() >= PRIME {
                    q.primed = true;
                }
                for frame in data.chunks_mut(channels) {
                    while frac >= 1.0 {
                        frac -= 1.0;
                        prev = cur;
                        cur = if q.primed {
                            match q.q.pop_front() {
                                Some(s) => s as f32 / 32768.0,
                                None => {
                                    q.primed = false; // 비었다: 다시 모일 때까지 조용히
                                    0.0
                                }
                            }
                        } else {
                            0.0
                        };
                    }
                    let v = prev + (cur - prev) * frac as f32;
                    frac += step;
                    for out in frame.iter_mut() {
                        *out = T::from_sample(v);
                    }
                }
            },
            |_| {},
            None,
        )
        .map_err(|e| e.to_string())
}
