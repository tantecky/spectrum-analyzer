/// Selectable FFT sizes, in samples.
pub const FFT_SIZES: [usize; 4] = [1024, 2048, 4096, 8192];
pub const DEFAULT_FFT_SIZE: usize = 4096;
pub const MAX_FFT_SIZE: usize = 8192;
pub const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

/// Analysis amplitude bounds, in dBFS.
pub const DB_MIN: f32 = -100.0;
pub const DB_MAX: f32 = 0.0;

/// Visible vertical range, in dBFS.
pub const DISPLAY_DB_MIN: f32 = DB_MIN;
pub const DISPLAY_DB_MAX: f32 = -40.0;

/// Frequency domain of the analyzer display.
pub const MIN_DISPLAY_FREQ: f32 = 20.0;
pub const MAX_DISPLAY_FREQ: f32 = 20_000.0;
pub const PEAK_DECAY_DB_PER_SEC: f32 = 12.0;

pub const MIN_HIGHPASS_CUTOFF_HZ: f32 = 10.0;
pub const MAX_HIGHPASS_CUTOFF_HZ: f32 = 1000.0;
pub const DEFAULT_HIGHPASS_CUTOFF_HZ: f32 = 80.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlotStyle {
    #[default]
    Line,
    Bins,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HighPassSlope {
    #[default]
    Twelve,
    TwentyFour,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalysisSettings {
    pub fft_size: usize,
    /// 0 = fastest response, 1 = slowest decay.
    pub smoothing: f32,
    pub log_scale: bool,
    pub peak_hold: bool,
    pub plot_style: PlotStyle,
    pub highpass_enabled: bool,
    pub highpass_cutoff_hz: f32,
    pub highpass_slope: HighPassSlope,
}

impl Default for AnalysisSettings {
    fn default() -> Self {
        Self {
            fft_size: DEFAULT_FFT_SIZE,
            smoothing: 0.55,
            log_scale: true,
            peak_hold: true,
            plot_style: PlotStyle::Line,
            highpass_enabled: false,
            highpass_cutoff_hz: DEFAULT_HIGHPASS_CUTOFF_HZ,
            highpass_slope: HighPassSlope::Twelve,
        }
    }
}

impl AnalysisSettings {
    pub fn sanitized(self) -> Self {
        Self {
            fft_size: if FFT_SIZES.contains(&self.fft_size) {
                self.fft_size
            } else {
                DEFAULT_FFT_SIZE
            },
            smoothing: if self.smoothing.is_finite() {
                self.smoothing.clamp(0.0, 1.0)
            } else {
                0.55
            },
            log_scale: self.log_scale,
            peak_hold: self.peak_hold,
            plot_style: self.plot_style,
            highpass_enabled: self.highpass_enabled,
            highpass_cutoff_hz: if self.highpass_cutoff_hz.is_finite() {
                self.highpass_cutoff_hz
                    .clamp(MIN_HIGHPASS_CUTOFF_HZ, MAX_HIGHPASS_CUTOFF_HZ)
            } else {
                DEFAULT_HIGHPASS_CUTOFF_HZ
            },
            highpass_slope: self.highpass_slope,
        }
    }
}
