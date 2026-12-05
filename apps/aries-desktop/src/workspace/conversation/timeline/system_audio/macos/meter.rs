use std::slice;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use objc2_core_audio_types::{AudioBuffer, AudioBufferList};
use rustfft::num_complex::Complex32;

use crate::workspace::conversation::timeline::system_audio::Spectrum;
use crate::workspace::conversation::timeline::system_audio::macos::analyzer::Analyzer;

const MAX_AGE: Duration = Duration::from_millis(200);

pub struct Meter {
    window: Mutex<SampleWindow>,
    gap: AtomicBool,
}

impl Meter {
    pub fn new(len: usize) -> Self {
        Self { window: Mutex::new(SampleWindow::new(len)), gap: AtomicBool::new(false) }
    }

    pub unsafe fn sample(&self, input: *const AudioBufferList) {
        let Ok(mut window) = self.window.try_lock() else {
            self.gap.store(true, Ordering::Relaxed);
            return;
        };
        let now = Instant::now();
        if self.gap.swap(false, Ordering::Relaxed)
            || window.captured.is_some_and(|t| now - t > MAX_AGE)
        {
            window.clear();
        }
        let count = if input.is_null() { 0 } else { unsafe { (*input).mNumberBuffers } };
        if !(1..=2).contains(&count) {
            window.clear();
            return;
        }
        let first = unsafe { &raw const (*input).mBuffers }.cast::<AudioBuffer>();
        let buffers = unsafe { slice::from_raw_parts(first, count as usize) };
        let frames = unsafe { window.append(buffers) };
        if frames != 0 {
            window.captured = Some(now);
        } else {
            window.clear();
        }
    }

    pub fn spectrum(&self, analyzer: &mut Analyzer) -> Spectrum {
        let Ok(mut window) = self.window.try_lock() else {
            return if analyzer.captured.is_some_and(|t| t.elapsed() <= MAX_AGE) {
                analyzer.bands
            } else {
                analyzer.silence()
            };
        };
        let Some(captured) = window.captured else { return analyzer.silence() };
        if captured.elapsed() > MAX_AGE {
            window.clear();
            return analyzer.silence();
        }
        if Some(captured) == analyzer.captured {
            return analyzer.bands;
        }
        let (head, tail) = window.data.split_at(window.next);
        analyzer.snapshot(tail, head, captured);
        drop(window);
        analyzer.analyze()
    }
}

struct SampleWindow {
    data: Vec<Complex32>,
    next: usize,
    captured: Option<Instant>,
}

impl SampleWindow {
    fn new(len: usize) -> Self {
        Self { data: vec![Complex32::default(); len], next: 0, captured: None }
    }

    fn clear(&mut self) {
        if self.captured.take().is_some() {
            self.data.fill(Complex32::default());
            self.next = 0;
        }
    }

    unsafe fn append(&mut self, buffers: &[AudioBuffer]) -> usize {
        match buffers {
            [buffer] if buffer.mNumberChannels == 2 => {
                let pairs = unsafe { words(buffer) }.as_chunks::<2>().0;
                self.push(pairs.len(), |i| (pairs[i][0], pairs[i][1]))
            },
            [left, right] if left.mNumberChannels == 1 && right.mNumberChannels == 1 => {
                let left = unsafe { words(left) };
                let right = unsafe { words(right) };
                self.push(left.len().max(right.len()), |i| {
                    (
                        left.get(i).copied().unwrap_or_default(),
                        right.get(i).copied().unwrap_or_default(),
                    )
                })
            },
            [buffer] if buffer.mNumberChannels == 1 => {
                let mono = unsafe { words(buffer) };
                self.push(mono.len(), |i| (mono[i], mono[i]))
            },
            _ => 0,
        }
    }

    fn push(&mut self, frames: usize, frame: impl Fn(usize) -> ([u8; 4], [u8; 4])) -> usize {
        let len = self.data.len();
        for i in frames.saturating_sub(len)..frames {
            let (left, right) = frame(i);
            self.data[self.next] = Complex32::new(sample(left), sample(right));
            self.next = (self.next + 1) & (len - 1);
        }
        frames
    }
}

unsafe fn words(buffer: &AudioBuffer) -> &[[u8; 4]] {
    if buffer.mData.is_null() {
        return &[];
    }
    unsafe { slice::from_raw_parts(buffer.mData.cast(), buffer.mDataByteSize as usize / 4) }
}

fn sample(bytes: [u8; 4]) -> f32 {
    let x = f32::from_ne_bytes(bytes);
    if x.is_finite() { x.clamp(-16.0, 16.0) } else { 0.0 }
}
