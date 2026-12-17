use crate::models::{EqSettings, EQ_FREQUENCIES};
use rodio::Source;
use rustfft::{num_complex::Complex, FftPlanner};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

pub const FFT_SIZE: usize = 1024;

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    /// Peaking EQ filter coefficients (Audio EQ Cookbook).
    fn peaking(sample_rate: f32, freq: f32, gain_db: f32, q: f32) -> Self {
        if gain_db.abs() < 0.05 || freq >= sample_rate * 0.49 {
            return Self::identity();
        }
        let a = 10.0_f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * freq / sample_rate;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: f32, c: &BiquadCoeffs) -> f32 {
        // Direct Form II Transposed for numerical stability
        let output = c.b0 * input + self.z1;
        self.z1 = c.b1 * input - c.a1 * output + self.z2;
        self.z2 = c.b2 * input - c.a2 * output;
        output
    }
}

pub struct EqualizerBank {
    sample_rate: f32,
    channels: usize,
    coeffs: [BiquadCoeffs; 10],
    states: Vec<[BiquadState; 10]>,
    last_bands: [f32; 10],
    enabled: bool,
}

impl EqualizerBank {
    pub fn new(sample_rate: u32, channels: u16, settings: &EqSettings) -> Self {
        let sr = sample_rate.max(8000) as f32;
        let ch = channels.max(1) as usize;
        let mut bank = Self {
            sample_rate: sr,
            channels: ch,
            coeffs: [BiquadCoeffs::identity(); 10],
            states: vec![[BiquadState::default(); 10]; ch],
            last_bands: [f32::NAN; 10],
            enabled: settings.enabled,
        };
        bank.update(settings);
        bank
    }

    pub fn update(&mut self, settings: &EqSettings) {
        self.enabled = settings.enabled;
        if self.last_bands != settings.bands {
            for (i, &freq) in EQ_FREQUENCIES.iter().enumerate() {
                let gain = settings.bands[i].clamp(-12.0, 12.0);
                self.coeffs[i] = BiquadCoeffs::peaking(self.sample_rate, freq, gain, 1.41);
            }
            self.last_bands = settings.bands;
        }
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f32, channel_idx: usize) -> f32 {
        if !self.enabled {
            return sample;
        }
        let ch = channel_idx % self.channels;
        let mut s = sample;
        for band in 0..10 {
            s = self.states[ch][band].process(s, &self.coeffs[band]);
        }
        // Soft limiter to prevent harsh digital clipping when boosting multiple bands
        if s > 0.95 || s < -0.95 {
            s.tanh()
        } else {
            s
        }
    }
}

pub struct SpectrumBuffer {
    ring: [f32; FFT_SIZE],
    write_pos: usize,
    sample_rate: u32,
}

impl SpectrumBuffer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            ring: [0.0; FFT_SIZE],
            write_pos: 0,
            sample_rate: sample_rate.max(8000),
        }
    }

    pub fn push(&mut self, sample: f32) {
        self.ring[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % FFT_SIZE;
    }

    pub fn set_sample_rate(&mut self, sr: u32) {
        self.sample_rate = sr.max(8000);
    }

    pub fn clear(&mut self) {
        self.ring.fill(0.0);
        self.write_pos = 0;
    }

    pub fn snapshot(&self) -> ([f32; FFT_SIZE], u32) {
        let mut ordered = [0.0f32; FFT_SIZE];
        let first_len = FFT_SIZE - self.write_pos;
        ordered[..first_len].copy_from_slice(&self.ring[self.write_pos..]);
        ordered[first_len..].copy_from_slice(&self.ring[..self.write_pos]);
        (ordered, self.sample_rate)
    }
}

/// Computes `num_bars` logarithmically spaced frequency magnitudes normalized to `0.0..=1.0`.
pub fn compute_spectrum(samples: &[f32; FFT_SIZE], sample_rate: u32, num_bars: usize) -> Vec<f32> {
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);

    let mut buffer: Vec<Complex<f32>> = samples
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            // Hann window reduces spectral leakage
            let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
            Complex::new(s * w, 0.0)
        })
        .collect();

    fft.process(&mut buffer);

    let nyquist = (sample_rate as f32 / 2.0).max(1000.0);
    let min_freq = 30.0_f32;
    let max_freq = nyquist.min(18_000.0);
    let half = FFT_SIZE / 2;

    let mut bars = vec![0.0f32; num_bars];
    for (bar_idx, bar) in bars.iter_mut().enumerate() {
        let t0 = bar_idx as f32 / num_bars as f32;
        let t1 = (bar_idx + 1) as f32 / num_bars as f32;
        let f0 = min_freq * (max_freq / min_freq).powf(t0);
        let f1 = min_freq * (max_freq / min_freq).powf(t1);

        let bin0 = ((f0 / nyquist) * half as f32).floor() as usize;
        let bin1 = (((f1 / nyquist) * half as f32).ceil() as usize)
            .max(bin0 + 1)
            .min(half);

        let mut peak = 0.0_f32;
        for bin in bin0..bin1 {
            let mag = buffer[bin].norm() / (FFT_SIZE as f32 * 0.25);
            if mag > peak {
                peak = mag;
            }
        }
        // Convert linear magnitude to perceptual dB scale (-60dB..0dB -> 0..1)
        let db = 20.0 * (peak.max(1e-5)).log10();
        let norm = ((db + 54.0) / 54.0).clamp(0.0, 1.0);
        *bar = norm;
    }

    bars
}

/// Rodio `Source` wrapper that applies the real-time 10-band EQ and feeds the FFT ring buffer.
pub struct DspSource<S>
where
    S: Source<Item = f32>,
{
    inner: S,
    eq_settings: Arc<RwLock<EqSettings>>,
    eq_bank: EqualizerBank,
    spectrum: Arc<Mutex<SpectrumBuffer>>,
    channel_counter: usize,
    sample_counter: usize,
    mono_accum: f32,
}

impl<S> DspSource<S>
where
    S: Source<Item = f32>,
{
    pub fn new(
        inner: S,
        eq_settings: Arc<RwLock<EqSettings>>,
        spectrum: Arc<Mutex<SpectrumBuffer>>,
    ) -> Self {
        let sr = inner.sample_rate();
        let ch = inner.channels();
        if let Ok(mut spec) = spectrum.lock() {
            spec.set_sample_rate(sr);
        }
        let initial = eq_settings
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let eq_bank = EqualizerBank::new(sr, ch, &initial);
        Self {
            inner,
            eq_settings,
            eq_bank,
            spectrum,
            channel_counter: 0,
            sample_counter: 0,
            mono_accum: 0.0,
        }
    }
}

impl<S> Iterator for DspSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let raw = self.inner.next()?;
        let channels = self.inner.channels().max(1) as usize;

        // Refresh EQ coefficients periodically (every 256 samples) without locking on every sample
        if self.sample_counter % 256 == 0 {
            if let Ok(settings) = self.eq_settings.try_read() {
                self.eq_bank.update(&settings);
            }
        }
        self.sample_counter = self.sample_counter.wrapping_add(1);

        let ch_idx = self.channel_counter;
        let processed = self.eq_bank.process_sample(raw, ch_idx);

        self.mono_accum += processed;
        self.channel_counter += 1;
        if self.channel_counter >= channels {
            let mono = self.mono_accum / channels as f32;
            self.mono_accum = 0.0;
            self.channel_counter = 0;
            if let Ok(mut spec) = self.spectrum.try_lock() {
                spec.push(mono);
            }
        }

        Some(processed)
    }
}

impl<S> Source for DspSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_equalizer_flat_vs_boost() {
        let sr = 44100;
        let freq = 64.0_f32; // Band index 1 (64Hz)
        let flat_eq = EqSettings::default();
        let mut flat_bank = EqualizerBank::new(sr, 1, &flat_eq);

        let mut boost_eq = EqSettings::default();
        boost_eq.bands[1] = 10.0; // +10 dB at 64Hz
        let mut boost_bank = EqualizerBank::new(sr, 1, &boost_eq);

        let mut flat_energy = 0.0_f32;
        let mut boost_energy = 0.0_f32;
        for i in 0..4096 {
            let sample = 0.25 * (2.0 * PI * freq * i as f32 / sr as f32).sin();
            let f_out = flat_bank.process_sample(sample, 0);
            let b_out = boost_bank.process_sample(sample, 0);
            if i > 1024 {
                flat_energy += f_out * f_out;
                boost_energy += b_out * b_out;
            }
        }
        assert!(boost_energy > flat_energy * 2.0, "64Hz boost should significantly increase energy");
    }

    #[test]
    fn test_fft_spectrum_detects_tone() {
        let sr = 44100;
        let mut samples = [0.0f32; FFT_SIZE];
        // Generate a 1 kHz sine wave
        for (i, s) in samples.iter_mut().enumerate() {
            *s = (2.0 * PI * 1000.0 * i as f32 / sr as f32).sin();
        }
        let bars = compute_spectrum(&samples, sr, 32);
        assert_eq!(bars.len(), 32);
        let max_val = bars.iter().cloned().fold(0.0_f32, f32::max);
        assert!(max_val > 0.5, "1kHz tone should produce strong spectrum bar, got {max_val}");
    }
}
