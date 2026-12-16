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
    pub fn encode(&self) -> String {
        let settings = self.sanitized();
        format!(
            "fft_size={};smoothing={};log_scale={};peak_hold={};plot_style={};highpass_enabled={};highpass_cutoff_hz={};highpass_slope={}",
            settings.fft_size,
            settings.smoothing,
            settings.log_scale,
            settings.peak_hold,
            match settings.plot_style {
                PlotStyle::Line => "line",
                PlotStyle::Bins => "bins",
            },
            settings.highpass_enabled,
            settings.highpass_cutoff_hz,
            match settings.highpass_slope {
                HighPassSlope::Twelve => "12",
                HighPassSlope::TwentyFour => "24",
            },
        )
    }

    pub fn decode(raw: &str) -> Self {
        let mut settings = Self::default();
        for field in raw.split(';') {
            let Some((key, value)) = field.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "fft_size" => {
                    if let Ok(parsed) = value.parse() {
                        settings.fft_size = parsed;
                    }
                }
                "smoothing" => {
                    if let Ok(parsed) = value.parse() {
                        settings.smoothing = parsed;
                    }
                }
                "log_scale" => {
                    if let Some(parsed) = parse_bool(value) {
                        settings.log_scale = parsed;
                    }
                }
                "peak_hold" => {
                    if let Some(parsed) = parse_bool(value) {
                        settings.peak_hold = parsed;
                    }
                }
                "plot_style" => match value {
                    "line" => settings.plot_style = PlotStyle::Line,
                    "bins" => settings.plot_style = PlotStyle::Bins,
                    _ => {}
                },
                "highpass_enabled" => {
                    if let Some(parsed) = parse_bool(value) {
                        settings.highpass_enabled = parsed;
                    }
                }
                "highpass_cutoff_hz" => {
                    if let Ok(parsed) = value.parse() {
                        settings.highpass_cutoff_hz = parsed;
                    }
                }
                "highpass_slope" => match value {
                    "12" => settings.highpass_slope = HighPassSlope::Twelve,
                    "24" => settings.highpass_slope = HighPassSlope::TwentyFour,
                    _ => {}
                },
                _ => {}
            }
        }
        settings.sanitized()
    }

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

fn parse_bool(value: &str) -> Option<bool> {
    match value {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_through_storage_format() {
        let settings = AnalysisSettings {
            fft_size: 8192,
            smoothing: 0.72,
            log_scale: false,
            peak_hold: false,
            plot_style: PlotStyle::Bins,
            highpass_enabled: true,
            highpass_cutoff_hz: 250.0,
            highpass_slope: HighPassSlope::TwentyFour,
        };
        assert_eq!(AnalysisSettings::decode(&settings.encode()), settings);
    }

    #[test]
    fn invalid_stored_fields_fall_back_to_defaults() {
        let decoded = AnalysisSettings::decode(
            "fft_size=12345;smoothing=NaN;log_scale=maybe;plot_style=spikes;highpass_cutoff_hz=99999;highpass_slope=48;garbage",
        );
        let defaults = AnalysisSettings::default();
        assert_eq!(decoded.fft_size, defaults.fft_size);
        assert_eq!(decoded.smoothing, defaults.smoothing);
        assert_eq!(decoded.log_scale, defaults.log_scale);
        assert_eq!(decoded.plot_style, defaults.plot_style);
        assert_eq!(decoded.highpass_cutoff_hz, MAX_HIGHPASS_CUTOFF_HZ);
        assert_eq!(decoded.highpass_slope, defaults.highpass_slope);
    }

    #[test]
    fn partial_stored_settings_keep_defaults_for_missing_fields() {
        let decoded = AnalysisSettings::decode("peak_hold=false;highpass_enabled=1");
        let defaults = AnalysisSettings::default();
        assert!(!decoded.peak_hold);
        assert!(decoded.highpass_enabled);
        assert_eq!(decoded.fft_size, defaults.fft_size);
        assert_eq!(decoded.plot_style, defaults.plot_style);
    }
}
