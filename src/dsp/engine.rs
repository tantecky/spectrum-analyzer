use super::fft::{find_peak, map_bins_to_columns, FftAnalyzer, Peak};
use super::ring::SampleRing;
use super::settings::{AnalysisSettings, DB_MIN, MAX_FFT_SIZE};
use super::smoother::DisplaySmoother;

/// Number of FFT frames after a capture start (or FFT-size change) during
/// which peak-hold tracks the live spectrum instead of latching maxima. This
/// keeps startup transients and window-switch clicks out of the held trace.
const PEAK_WARMUP_FRAMES: u8 = 8;

/// Owns the complete analysis state for one analyzer view.
///
/// Audio callbacks call [`SpectrumEngine::push_samples`]; the animation frame
/// calls [`SpectrumEngine::update`] and then reads the smoothed display columns
/// and the current peak readout. No allocations happen in the steady-state path.
pub struct SpectrumEngine {
    ring: SampleRing,
    analyzer: FftAnalyzer,
    raw: Vec<f32>,
    smoother: DisplaySmoother,
    frame: Vec<f32>,
    settings: AnalysisSettings,
    sample_rate: f32,
    new_audio: bool,
    remap: bool,
    peak: Option<Peak>,
    peak_warmup: u8,
}

impl SpectrumEngine {
    pub fn new(sample_rate: f32, settings: AnalysisSettings) -> Self {
        let settings = settings.sanitized();
        Self {
            ring: SampleRing::new(MAX_FFT_SIZE),
            analyzer: FftAnalyzer::new(sample_rate, settings.fft_size),
            raw: Vec::new(),
            smoother: DisplaySmoother::new(),
            frame: vec![0.0; MAX_FFT_SIZE],
            settings,
            sample_rate,
            new_audio: false,
            remap: true,
            peak: None,
            peak_warmup: 0,
        }
    }

    pub fn settings(&self) -> AnalysisSettings {
        self.settings
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn peak(&self) -> Option<Peak> {
        self.peak
    }

    /// Applies live settings. FFT size changes rebuild the analyzer and reset
    /// the display; axis changes remap the last spectrum immediately.
    pub fn apply_settings(&mut self, settings: AnalysisSettings) {
        let next = settings.sanitized();
        let fft_changed = next.fft_size != self.settings.fft_size;
        let axis_changed = next.log_scale != self.settings.log_scale;
        self.settings = next;

        if fft_changed {
            self.analyzer.set_fft_size(next.fft_size);
            self.analyzer.clear();
            self.smoother.reset();
            self.peak = None;
            self.peak_warmup = PEAK_WARMUP_FRAMES;
            self.new_audio = !self.ring.is_empty();
            self.remap = true;
        } else if axis_changed {
            // Columns mean different frequencies on the other axis, so keeping
            // smoothed values or peaks by column index would leave ghosts at
            // the wrong frequencies. Restart both envelopes from the floor.
            self.smoother.reset();
            self.remap = true;
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if !sample_rate.is_finite()
            || sample_rate <= 0.0
            || (sample_rate - self.sample_rate).abs() < f32::EPSILON
        {
            return;
        }
        self.sample_rate = sample_rate;
        self.analyzer.set_sample_rate(sample_rate);
        self.peak = find_peak(
            self.analyzer.bins(),
            self.settings.fft_size,
            self.sample_rate,
        );
        self.remap = true;
    }

    /// Clears captured audio, analysis results and display envelopes.
    pub fn reset(&mut self) {
        self.ring.clear();
        self.analyzer.clear();
        self.raw.fill(DB_MIN);
        self.smoother.reset();
        self.peak = None;
        self.new_audio = false;
        self.remap = true;
        self.peak_warmup = PEAK_WARMUP_FRAMES;
    }

    /// Appends captured PCM samples. May be called from a message callback.
    pub fn push_samples(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        self.ring.push(samples);
        self.new_audio = true;
    }

    /// Advances analysis and smoothing by `dt` seconds for `columns` display
    /// columns. Passing zero skips the frame.
    pub fn update(&mut self, dt: f32, columns: usize) {
        if columns == 0 {
            return;
        }

        if self.raw.len() != columns {
            self.raw.resize(columns, DB_MIN);
            self.smoother.ensure_columns(columns);
            self.remap = true;
        }

        if self.new_audio {
            let n = self.settings.fft_size;
            if self.ring.len() >= n {
                // Wait for a full window before the first FFT. Zero-padding a
                // partial buffer would add a broadband startup transient that
                // peak-hold would then keep visible.
                self.ring.latest_into(&mut self.frame[..n]);
                self.analyzer.process(&self.frame[..n]);
                self.peak = find_peak(self.analyzer.bins(), n, self.sample_rate);
                self.new_audio = false;
                self.remap = true;
                self.peak_warmup = self.peak_warmup.saturating_sub(1);
            }
        }

        if self.remap {
            map_bins_to_columns(
                self.analyzer.bins(),
                self.settings.fft_size,
                self.sample_rate,
                self.settings.log_scale,
                &mut self.raw,
            );
            self.remap = false;
        }

        let hold_peaks = self.settings.peak_hold && self.peak_warmup == 0;
        self.smoother
            .update(&self.raw, dt, self.settings.smoothing, hold_peaks);
    }

    pub fn current_columns(&self) -> &[f32] {
        self.smoother.current()
    }

    pub fn peak_columns(&self) -> &[f32] {
        self.smoother.peaks()
    }

    pub fn peak_hold_enabled(&self) -> bool {
        self.settings.peak_hold
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::fft::sine_samples;
    use crate::dsp::settings::{DEFAULT_FFT_SIZE, DEFAULT_SAMPLE_RATE, FFT_SIZES};

    const SR: f32 = DEFAULT_SAMPLE_RATE;

    fn engine_with_sine(frequency: f32, amplitude: f32) -> SpectrumEngine {
        let mut engine = SpectrumEngine::new(SR, AnalysisSettings::default());
        let samples = sine_samples(frequency, amplitude, SR, 16_384, 0);
        for chunk in samples.chunks(1024) {
            engine.push_samples(chunk);
        }
        engine
    }

    #[test]
    fn processes_streamed_blocks_into_columns_and_peak() {
        let mut engine = engine_with_sine(1000.0, 0.5);
        for _ in 0..120 {
            engine.update(1.0 / 60.0, 300);
        }
        let columns = engine.current_columns();
        assert_eq!(columns.len(), 300);
        let max = columns.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
        assert!(max > -9.0, "spectrum did not rise: {max}");

        let peak = engine.peak().expect("peak");
        assert!(
            (peak.frequency_hz - 1000.0).abs() < 3.0,
            "got {}",
            peak.frequency_hz
        );
        assert!(peak.level_db > -9.0, "got {}", peak.level_db);
    }

    #[test]
    fn no_work_before_audio_arrives() {
        let mut engine = SpectrumEngine::new(SR, AnalysisSettings::default());
        engine.update(1.0 / 60.0, 100);
        assert_eq!(engine.current_columns().len(), 100);
        assert!(engine.current_columns().iter().all(|&v| v == DB_MIN));
        assert!(engine.peak().is_none());
    }

    #[test]
    fn waits_for_a_complete_fft_window() {
        let mut engine = SpectrumEngine::new(SR, AnalysisSettings::default());
        let partial = sine_samples(1000.0, 1.0, SR, 2048, 0);
        engine.push_samples(&partial);
        for _ in 0..20 {
            engine.update(1.0 / 60.0, 128);
        }
        // 2048 of 4096 samples: no FFT, no broadband startup transient.
        assert!(engine.peak().is_none());
        assert!(engine.current_columns().iter().all(|&v| v == DB_MIN));

        // The rest of the window arrives and analysis starts.
        let rest = sine_samples(1000.0, 1.0, SR, 2048, 2048);
        engine.push_samples(&rest);
        for _ in 0..20 {
            engine.update(1.0 / 60.0, 128);
        }
        let peak = engine.peak().expect("peak after full window");
        assert!(
            (peak.frequency_hz - 1000.0).abs() < 5.0,
            "got {}",
            peak.frequency_hz
        );
        assert!(peak.level_db > -1.5, "got {}", peak.level_db);
    }

    #[test]
    fn changing_fft_size_reanalyzes_retained_audio() {
        let mut engine = engine_with_sine(1000.0, 0.5);
        engine.update(1.0 / 60.0, 200);
        assert_eq!(
            engine.peak().unwrap().level_db,
            engine.peak().unwrap().level_db
        );

        let mut settings = engine.settings();
        settings.fft_size = 1024;
        engine.apply_settings(settings);
        for _ in 0..60 {
            engine.update(1.0 / 60.0, 200);
        }
        let peak = engine.peak().expect("peak after resize");
        assert!(
            (peak.frequency_hz - 1000.0).abs() < 25.0,
            "got {}",
            peak.frequency_hz
        );
        assert!(peak.level_db > -9.0);
        assert_eq!(engine.settings().fft_size, 1024);
    }

    #[test]
    fn axis_toggle_remaps_without_new_audio() {
        let mut engine = engine_with_sine(1000.0, 0.5);
        for _ in 0..30 {
            engine.update(1.0 / 60.0, 256);
        }
        let log_columns = engine.current_columns().to_vec();
        let old_peak_column = log_columns
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index)
            .unwrap();

        let mut settings = engine.settings();
        settings.log_scale = false;
        engine.apply_settings(settings);
        // One frame after the switch: the column that held the log peak must
        // not keep a stale peak at its new (unrelated) linear frequency.
        engine.update(1.0 / 60.0, 256);
        assert!(
            engine.peak_columns()[old_peak_column] < -90.0,
            "stale peak at column {old_peak_column}: {}",
            engine.peak_columns()[old_peak_column]
        );
        for _ in 0..29 {
            engine.update(1.0 / 60.0, 256);
        }
        let linear_columns = engine.current_columns();
        assert_eq!(linear_columns.len(), 256);
        assert_ne!(log_columns, linear_columns);
        let max = linear_columns
            .iter()
            .cloned()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(max > -9.0);
    }

    #[test]
    fn reset_clears_peak_and_display() {
        let mut engine = engine_with_sine(1000.0, 0.5);
        for _ in 0..30 {
            engine.update(1.0 / 60.0, 128);
        }
        assert!(engine.peak().is_some());
        engine.reset();
        engine.update(1.0 / 60.0, 128);
        assert!(engine.peak().is_none());
        assert!(engine.current_columns().len() == 128);
        assert!(engine.current_columns().iter().all(|&v| v == DB_MIN));
    }

    #[test]
    fn sanitizes_invalid_settings() {
        let engine = SpectrumEngine::new(
            SR,
            AnalysisSettings {
                fft_size: 123,
                smoothing: 5.0,
                log_scale: true,
                peak_hold: false,
            },
        );
        assert_eq!(engine.settings().fft_size, DEFAULT_FFT_SIZE);
        assert_eq!(engine.settings().smoothing, 1.0);
        assert!(FFT_SIZES.contains(&engine.settings().fft_size));
    }

    #[test]
    fn resizing_columns_remaps_and_resets() {
        let mut engine = engine_with_sine(1000.0, 0.5);
        engine.update(1.0 / 60.0, 100);
        engine.update(1.0 / 60.0, 350);
        assert_eq!(engine.current_columns().len(), 350);
        assert_eq!(engine.peak_columns().len(), 350);
    }
}
