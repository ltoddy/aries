use std::array;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Instant;

use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};

use crate::workspace::conversation::timeline::system_audio::{BAND_COUNT, Spectrum};

const LOW_HZ: f32 = 45.0;
const HIGH_HZ: f32 = 16_000.0;
const FLOOR_DB: f32 = -66.0;

pub struct Analyzer {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    data: Vec<Complex32>,
    scratch: Vec<Complex32>,
    edges: [f32; BAND_COUNT + 1],
    scale: f32,
    pub captured: Option<Instant>,
    pub bands: Spectrum,
}

impl Analyzer {
    pub fn new(sample_rate: f32) -> Self {
        let len = ((sample_rate / 12.0).ceil() as usize).clamp(1024, 16384).next_power_of_two();
        let fft = FftPlanner::new().plan_fft_forward(len);
        let scratch = vec![Complex32::default(); fft.get_inplace_scratch_len()];
        let window: Vec<_> =
            (0..len).map(|i| 0.5 - 0.5 * (TAU * i as f32 / len as f32).cos()).collect();
        let scale = 1.0 / (len as f32 * window.iter().map(|w| w * w).sum::<f32>());
        let ratio = HIGH_HZ.min(sample_rate / 2.0) / LOW_HZ;
        let edges = array::from_fn(|i| {
            LOW_HZ * ratio.powf(i as f32 / BAND_COUNT as f32) * len as f32 / sample_rate
        });
        Self {
            fft,
            window,
            data: vec![Complex32::default(); len],
            scratch,
            edges,
            scale,
            captured: None,
            bands: [0.0; BAND_COUNT],
        }
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn snapshot(&mut self, tail: &[Complex32], head: &[Complex32], captured: Instant) {
        let (first, second) = self.data.split_at_mut(tail.len());
        first.copy_from_slice(tail);
        second.copy_from_slice(head);
        self.captured = Some(captured);
    }

    pub fn silence(&mut self) -> Spectrum {
        self.captured = None;
        self.bands = [0.0; BAND_COUNT];
        self.bands
    }

    pub fn analyze(&mut self) -> Spectrum {
        for (frame, &weight) in self.data.iter_mut().zip(&self.window) {
            *frame *= weight;
        }
        self.fft.process_with_scratch(&mut self.data, &mut self.scratch);
        let len = self.len();
        self.bands = array::from_fn(|band| {
            let low = self.edges[band];
            let high = self.edges[band + 1];
            let first = ((low + 0.5).floor() as usize).max(1);
            let last = ((high + 0.5).ceil() as usize).min(len / 2);
            let mut power = 0.0;
            for k in first..last {
                let center = k as f32;
                let overlap = high.min(center + 0.5) - low.max(center - 0.5);
                let stereo_power = self.data[k].norm_sqr() + self.data[len - k].norm_sqr();
                power += overlap * stereo_power;
            }
            ((10.0 * (power * self.scale).log10() - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
        });
        self.data.fill(Complex32::default());
        self.scratch.fill(Complex32::default());
        self.bands
    }
}
