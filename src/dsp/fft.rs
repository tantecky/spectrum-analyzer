use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::settings::{DB_MAX, DB_MIN, MAX_DISPLAY_FREQ, MIN_DISPLAY_FREQ};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub frequency_hz: f32,
    pub level_db: f32,
}

/// Windowed, amplitude-calibrated FFT analyzer.
///
/// Input samples are mono PCM in the range [-1, 1]. Output bins are single-sided
/// levels in dBFS where a full-scale sine wave reads approximately 0 dBFS.
pub struct FftAnalyzer {
    sample_rate: f32,
    fft_size: usize,
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    window_sum: f32,
    buffer: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    bins: Vec<f32>,
}

impl FftAnalyzer {
    pub fn new(sample_rate: f32, fft_size: usize) -> Self {
        let mut analyzer = Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            fft_size: 0,
            fft: FftPlanner::new().plan_fft_forward(2),
            window: Vec::new(),
            window_sum: 1.0,
            buffer: Vec::new(),
            scratch: Vec::new(),
            bins: Vec::new(),
        };
        analyzer.rebuild(fft_size);
        analyzer
    }

    fn rebuild(&mut self, fft_size: usize) {
        assert!(fft_size >= 2, "FFT size must be at least 2");
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(fft_size);

        // Periodic Hann window: best choice for continuous spectral analysis.
        let two_pi = 2.0 * std::f32::consts::PI;
        let window: Vec<f32> = (0..fft_size)
            .map(|n| 0.5 * (1.0 - (two_pi * n as f32 / fft_size as f32).cos()))
            .collect();
        let window_sum: f32 = window.iter().sum();

        self.fft_size = fft_size;
        self.fft = fft;
        self.window = window;
        self.window_sum = window_sum.max(f32::EPSILON);
        self.buffer = vec![Complex::new(0.0, 0.0); fft_size];
        self.scratch = vec![Complex::new(0.0, 0.0); self.fft.get_inplace_scratch_len()];
        self.bins = vec![DB_MIN; fft_size / 2 + 1];
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn set_fft_size(&mut self, fft_size: usize) {
        if fft_size != self.fft_size {
            self.rebuild(fft_size);
        }
    }

    pub fn clear(&mut self) {
        self.bins.fill(DB_MIN);
    }

    /// Single-sided bins, including DC (index 0) and Nyquist (index N/2).
    pub fn bins(&self) -> &[f32] {
        &self.bins
    }

    /// Analyzes the first `fft_size` samples of `samples`.
    pub fn process(&mut self, samples: &[f32]) {
        debug_assert!(samples.len() >= self.fft_size);
        for ((slot, &sample), &weight) in self
            .buffer
            .iter_mut()
            .zip(samples.iter())
            .zip(self.window.iter())
        {
            *slot = Complex::new(sample * weight, 0.0);
        }

        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);

        let half = self.fft_size / 2;
        let inv_sum = 1.0 / self.window_sum;
        for (k, bin) in self.bins.iter_mut().enumerate().take(half + 1) {
            // Fold the negative-frequency image back into the positive half.
            // DC and Nyquist are not mirrored.
            let single_sided = if k == 0 || k == half { 1.0 } else { 2.0 };
            let amplitude = self.buffer[k].norm() * single_sided * inv_sum;
            let db = 20.0 * amplitude.max(1e-10).log10();
            *bin = db.clamp(DB_MIN, DB_MAX);
        }
    }
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate > 0.0 {
        sample_rate
    } else {
        super::settings::DEFAULT_SAMPLE_RATE
    }
}

/// Finds the strongest spectral peak between 20 Hz and 20 kHz and refines its
/// frequency with parabolic interpolation on the dB magnitudes.
pub fn find_peak(bins: &[f32], fft_size: usize, sample_rate: f32) -> Option<Peak> {
    let half = fft_size / 2;
    if bins.len() < half + 1 || half < 2 {
        return None;
    }
    let bin_width = sample_rate / fft_size as f32;
    let nyquist = sample_rate * 0.5;
    if !bin_width.is_finite() || bin_width <= 0.0 || nyquist <= MIN_DISPLAY_FREQ {
        return None;
    }

    let f_max = MAX_DISPLAY_FREQ.min(nyquist);
    let first_bin = ((MIN_DISPLAY_FREQ / bin_width).ceil() as usize).max(1);
    let last_bin = ((f_max / bin_width).floor() as usize).min(half);
    if first_bin > last_bin {
        return None;
    }

    let mut peak_bin = first_bin;
    let mut peak_level = bins[first_bin];
    for (k, &level) in bins
        .iter()
        .enumerate()
        .take(last_bin + 1)
        .skip(first_bin + 1)
    {
        if level > peak_level {
            peak_level = level;
            peak_bin = k;
        }
    }

    // Clamped floor means silence: there is no meaningful peak to report.
    if peak_level <= DB_MIN + 0.05 {
        return None;
    }

    let mut offset = 0.0_f32;
    if peak_bin > first_bin && peak_bin < last_bin {
        let left = bins[peak_bin - 1];
        let center = bins[peak_bin];
        let right = bins[peak_bin + 1];
        let denominator = left - 2.0 * center + right;
        if denominator.abs() > 1e-6 {
            offset = (0.5 * (left - right) / denominator).clamp(-0.5, 0.5);
        }
    }

    let frequency_hz = ((peak_bin as f32 + offset) * bin_width).clamp(MIN_DISPLAY_FREQ, f_max);

    Some(Peak {
        frequency_hz,
        level_db: peak_level.clamp(DB_MIN, DB_MAX),
    })
}

/// Default log/linear frequency domain for display.
pub fn display_frequency_range(sample_rate: f32, log_scale: bool) -> (f32, f32) {
    let nyquist = (sample_rate * 0.5).max(1.0);
    if log_scale {
        let f_max = MAX_DISPLAY_FREQ.min(nyquist);
        if f_max <= MIN_DISPLAY_FREQ {
            (MIN_DISPLAY_FREQ, MIN_DISPLAY_FREQ * 2.0)
        } else {
            (MIN_DISPLAY_FREQ, f_max)
        }
    } else {
        (0.0, nyquist)
    }
}

/// Maps FFT bins to display columns.
///
/// For each column the frequency span is mapped to a range of FFT bins. Taking
/// the maximum over that span keeps narrow peaks visible when a column covers
/// many bins (high frequencies). Interpolated edge values keep the curve smooth
/// when many columns share one bin (low frequencies on a log axis).
pub fn map_bins_to_columns(
    bins: &[f32],
    fft_size: usize,
    sample_rate: f32,
    log_scale: bool,
    out: &mut [f32],
) {
    let half = fft_size / 2;
    if out.is_empty() {
        return;
    }
    if bins.len() < half + 1 || fft_size < 2 || !sample_rate.is_finite() || sample_rate <= 0.0 {
        out.fill(DB_MIN);
        return;
    }

    let (f_min, f_max) = display_frequency_range(sample_rate, log_scale);
    let bin_width = sample_rate / fft_size as f32;
    let max_k = half as f32;
    let max_index = bins.len() - 1;
    let column_count = out.len() as f32;
    let log_ratio = (f_max / f_min).ln();

    let freq_at = |t: f32| -> f32 {
        if log_scale {
            f_min * (log_ratio * t).exp()
        } else {
            f_min + (f_max - f_min) * t
        }
    };

    let interpolate = |k: f32| -> f32 {
        let k = k.clamp(0.0, max_k);
        let i0 = (k.floor() as usize).min(max_index);
        let i1 = (i0 + 1).min(max_index);
        let frac = k - i0 as f32;
        bins[i0] + (bins[i1] - bins[i0]) * frac
    };

    for (column, value) in out.iter_mut().enumerate() {
        let t0 = column as f32 / column_count;
        let t1 = (column + 1) as f32 / column_count;
        let f0 = freq_at(t0);
        let f1 = freq_at(t1);
        let lo = f0.min(f1);
        let hi = f0.max(f1);

        let k_lo = (lo / bin_width).clamp(0.0, max_k);
        let k_hi = (hi / bin_width).clamp(0.0, max_k);

        let mut best = interpolate(k_lo).max(interpolate(k_hi));

        let first_bin = k_lo.ceil() as usize;
        let last_bin = (k_hi.floor() as usize).min(half);
        if first_bin <= last_bin {
            for &level in bins.iter().take(last_bin + 1).skip(first_bin) {
                best = best.max(level);
            }
        }
        *value = best.clamp(DB_MIN, DB_MAX);
    }
}

/// Generates a mono sine wave, used by tests and calibration checks.
#[cfg(test)]
pub fn sine_samples(
    frequency_hz: f32,
    amplitude: f32,
    sample_rate: f32,
    count: usize,
    start_index: usize,
) -> Vec<f32> {
    (0..count)
        .map(|i| {
            let n = (start_index + i) as f32;
            amplitude * (2.0 * std::f32::consts::PI * frequency_hz * n / sample_rate).sin()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::settings::{DEFAULT_FFT_SIZE, DEFAULT_SAMPLE_RATE};

    const SR: f32 = DEFAULT_SAMPLE_RATE;
    const N: usize = DEFAULT_FFT_SIZE;

    fn analyze(
        frequency_hz: f32,
        amplitude: f32,
        fft_size: usize,
        sample_rate: f32,
    ) -> FftAnalyzer {
        let mut analyzer = FftAnalyzer::new(sample_rate, fft_size);
        let samples = sine_samples(frequency_hz, amplitude, sample_rate, fft_size, 0);
        analyzer.process(&samples);
        analyzer
    }

    #[test]
    fn full_scale_sine_on_bin_reads_zero_dbfs() {
        // 1000 * 4096 / 48000 is not an integer; bin 128 is exactly 1500 Hz.
        let frequency = 128.0 * SR / N as f32;
        let analyzer = analyze(frequency, 1.0, N, SR);
        let k = 128;
        assert!(
            (analyzer.bins()[k] - 0.0).abs() < 0.05,
            "got {}",
            analyzer.bins()[k]
        );
        // Other bins well away from the peak should be far down.
        assert!(analyzer.bins()[k + 5] < -50.0);
        assert!(analyzer.bins()[k - 5] < -50.0);
    }

    #[test]
    fn amplitude_calibration_matches_dbfs() {
        let frequency = 128.0 * SR / N as f32;
        let analyzer = analyze(frequency, 0.1, N, SR);
        let level = analyzer.bins()[128];
        assert!((level - (-20.0)).abs() < 0.05, "got {level}");
    }

    #[test]
    fn silence_lands_on_the_floor() {
        let mut analyzer = FftAnalyzer::new(SR, N);
        analyzer.process(&vec![0.0; N]);
        assert!(analyzer.bins().iter().all(|&b| b == DB_MIN));
        assert_eq!(find_peak(analyzer.bins(), N, SR), None);
    }

    #[test]
    fn peak_search_finds_and_refines_off_bin_sine() {
        let frequency = 1000.0;
        let analyzer = analyze(frequency, 0.5, N, SR);
        let peak = find_peak(analyzer.bins(), N, SR).expect("peak");
        assert!(
            (peak.frequency_hz - frequency).abs() < 1.0,
            "got {}",
            peak.frequency_hz
        );
        // Hann window scalloping loss at worst-case half-bin offset is ~1.4 dB.
        assert!(
            peak.level_db > -8.0 && peak.level_db <= -5.9,
            "got {}",
            peak.level_db
        );
    }

    #[test]
    fn peak_search_ignores_dc_and_band_edges() {
        let mut bins = vec![DB_MIN; N / 2 + 1];
        bins[0] = 0.0; // DC offset should not be reported as an audio peak.
        bins[3] = -12.0; // ~35 Hz, valid.
        bins[100] = -30.0;
        let peak = find_peak(&bins, N, SR).expect("peak");
        assert!((peak.frequency_hz - 3.0 * SR / N as f32).abs() < 1.0);
        assert_eq!(peak.level_db, -12.0);
    }

    #[test]
    fn fft_size_can_change_without_changing_calibration() {
        let mut analyzer = FftAnalyzer::new(SR, 1024);
        analyzer.set_fft_size(8192);
        // Bin 256 at 8192-point / 48 kHz is exactly 1500 Hz.
        let samples = sine_samples(1500.0, 0.25, SR, 8192, 0);
        analyzer.process(&samples);
        let peak = find_peak(analyzer.bins(), 8192, SR).expect("peak");
        assert!(
            (peak.frequency_hz - 1500.0).abs() < 2.0,
            "got {}",
            peak.frequency_hz
        );
        assert!(
            (peak.level_db - (-12.04)).abs() < 0.1,
            "got {}",
            peak.level_db
        );
    }

    #[test]
    fn log_mapping_preserves_a_narrow_peak() {
        let frequency = 1500.0;
        let analyzer = analyze(frequency, 0.5, N, SR);
        let mut columns = vec![DB_MIN; 600];
        map_bins_to_columns(analyzer.bins(), N, SR, true, &mut columns);
        let peak = find_peak(analyzer.bins(), N, SR).unwrap();
        let best = columns.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            (best - peak.level_db).abs() < 0.01,
            "best {best}, peak {}",
            peak.level_db
        );

        let (f_min, f_max) = display_frequency_range(SR, true);
        let col = ((frequency / f_min).ln() / (f_max / f_min).ln() * 600.0) as usize;
        let around = &columns[col.saturating_sub(2)..(col + 3).min(columns.len())];
        let local = around.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(local > peak.level_db - 2.5, "local {local}");
    }

    #[test]
    fn linear_mapping_covers_zero_to_nyquist() {
        let analyzer = analyze(1000.0, 0.5, N, SR);
        let mut columns = vec![DB_MIN; 400];
        map_bins_to_columns(analyzer.bins(), N, SR, false, &mut columns);
        let peak = find_peak(analyzer.bins(), N, SR).unwrap();
        let expected_col = (1000.0 / (SR * 0.5) * 400.0) as usize;
        let around =
            &columns[expected_col.saturating_sub(2)..(expected_col + 3).min(columns.len())];
        let local = around.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!((local - peak.level_db).abs() < 0.01, "local {local}");
    }

    #[test]
    fn low_sample_rate_limits_the_displayed_range() {
        let sr = 16_000.0;
        let (f_min, f_max) = display_frequency_range(sr, true);
        assert_eq!(f_min, 20.0);
        assert_eq!(f_max, 8000.0);
        let (_, linear_max) = display_frequency_range(sr, false);
        assert_eq!(linear_max, 8000.0);
    }
}
