use anyhow::{ensure, Result};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::sync::Arc;

pub struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    bins: Vec<Complex32>,
    window: Vec<f32>,
    power: Vec<f32>,
    noise: Vec<f32>,
    trace: Vec<u8>,
    pub resolution: f64,
}
impl Spectrum {
    pub fn new(n: usize, rate: u32) -> Result<Self> {
        ensure!(
            n.is_power_of_two() && (256..=4194304).contains(&n) && rate > 0,
            "Invalid FFT size or rate"
        );
        let window = (0..n)
            .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())
            .collect();
        Ok(Self {
            fft: FftPlanner::new().plan_fft_forward(n),
            bins: vec![Complex32::default(); n],
            window,
            power: vec![0.; n],
            noise: Vec::with_capacity(n),
            trace: Vec::new(),
            resolution: rate as f64 / n as f64,
        })
    }

    pub fn trace(&self) -> Vec<u8> {
        self.trace.clone()
    }

    pub fn measure(&mut self, bytes: &[u8], offset: f64, width: f64) -> Result<Option<(f64, f64)>> {
        let n = self.bins.len();
        let mid = n as f64 / 2.;
        let df = self.resolution;
        ensure!(
            width >= 16. * df && offset.abs() + width < (mid - 1.) * df,
            "Search band too narrow or outside capture"
        );
        let lo = (mid + (offset - width) / df).ceil() as usize;
        let hi = (mid + (offset + width) / df).floor() as usize;
        let mut mean = Complex32::default();
        for (bin, pair) in self.bins.iter_mut().zip(bytes.as_chunks::<2>().0) {
            *bin = Complex32::new(pair[0] as f32 - 127.5, pair[1] as f32 - 127.5);
            mean += *bin;
        }
        mean /= n as f32;
        for (x, w) in self.bins.iter_mut().zip(&self.window) {
            *x = (*x - mean) * w;
        }
        self.fft.process(&mut self.bins);
        self.noise.clear();
        for i in lo - 1..=hi + 1 {
            let p = self.bins[(i + n / 2) % n].norm_sqr();
            self.power[i] = p;
            self.noise.push(p);
        }
        let k = (lo..=hi)
            .max_by(|&a, &b| self.power[a].total_cmp(&self.power[b]))
            .unwrap();
        let m = self.noise.len() / 2;
        let floor =
            *self.noise.select_nth_unstable_by(m, f32::total_cmp).1 as f64 / std::f64::consts::LN_2;
        // Keep the strongest bin per frequency column relative to the noise floor.
        self.trace.clear();
        let width = hi - lo + 1;
        let columns = width.min(384);
        for i in 0..columns {
            let bins = &self.power[lo + i * width / columns..lo + (i + 1) * width / columns];
            let power = bins.iter().copied().fold(0., f32::max);
            let db = if floor > 0. {
                10. * (power as f64 / floor).log10()
            } else {
                0.
            };
            self.trace.push(db.round() as u8);
        }
        let peak = self.power[k] as f64;
        if peak <= floor * 32. || k == lo || k == hi || floor <= 0. {
            return Ok(None);
        }
        let [a, b, c] = [k - 1, k, k + 1].map(|i| self.power[i].max(f32::MIN_POSITIVE).ln() as f64);
        if a >= b || c >= b {
            return Ok(None);
        }
        let delta = 0.5 * (a - c) / (a - 2. * b + c);
        Ok(Some((
            (k as f64 - mid + delta) * df,
            10. * (peak / floor - 1.).log10(),
        )))
    }
}
#[test]
fn reject_silence_and_alias() {
    let mut s = Spectrum::new(1024, 1024).unwrap();
    assert!(s.measure(&[128; 2048], 0., 100.).unwrap().is_none());
    assert!(s.measure(&[128; 2048], 450., 100.).is_err());
}
