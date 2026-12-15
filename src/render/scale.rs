//! Pure geometry and axis helpers shared by the canvas renderer.
//!
//! Kept free of web APIs so the coordinate mapping and tick formatting can be
//! unit-tested natively alongside the DSP code.

use crate::dsp::settings::{DISPLAY_DB_MAX, DISPLAY_DB_MIN};

#[derive(Clone, Copy, Debug)]
pub struct Plot {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Plot {
    pub fn width(&self) -> f64 {
        (self.x1 - self.x0).max(1.0)
    }

    pub fn height(&self) -> f64 {
        (self.y1 - self.y0).max(1.0)
    }
}

/// Plot rectangle inside the canvas, leaving room for axis labels.
pub fn compute_plot(width: f64, height: f64) -> Plot {
    let (left, right, top, bottom) = if width < 560.0 {
        (40.0, 10.0, 20.0, 26.0)
    } else {
        (54.0, 18.0, 24.0, 32.0)
    };
    let x0 = left;
    let x1 = (width - right).max(x0 + 10.0);
    let y0 = top;
    let y1 = (height - bottom).max(y0 + 10.0);
    Plot { x0, y0, x1, y1 }
}

/// Maps a dBFS value to a vertical canvas coordinate.
pub fn db_to_y(plot: Plot, db: f32) -> f64 {
    let t = ((db - DISPLAY_DB_MIN) / (DISPLAY_DB_MAX - DISPLAY_DB_MIN)).clamp(0.0, 1.0) as f64;
    plot.y1 - t * plot.height()
}

/// Maps a frequency to a horizontal canvas coordinate on a log or linear axis.
pub fn freq_to_x(plot: Plot, freq: f32, f_min: f32, f_max: f32, log_scale: bool) -> f64 {
    let t = if log_scale {
        (freq.max(f_min) / f_min).ln() / (f_max / f_min).ln()
    } else {
        (freq - f_min) / (f_max - f_min)
    };
    plot.x0 + t.clamp(0.0, 1.0) as f64 * plot.width()
}

/// Picks a round grid step (1, 2 or 5 times a power of ten) for linear axes.
pub fn nice_step(range: f32, target_intervals: usize) -> f32 {
    if !range.is_finite() || range <= 0.0 {
        return 1.0;
    }
    let raw = range / target_intervals.max(1) as f32;
    let exponent = raw.log10().floor();
    let base = 10.0_f32.powf(exponent);
    let fraction = raw / base;
    let nice_fraction = if fraction <= 1.0 {
        1.0
    } else if fraction <= 2.0 {
        2.0
    } else if fraction <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice_fraction * base
}

/// Formats a frequency tick compactly: `50`, `2.5k`, `20k`.
pub fn format_freq_tick(freq: f32) -> String {
    if freq <= 0.0 {
        return "0".to_string();
    }
    if freq >= 1000.0 {
        let khz = freq / 1000.0;
        let rounded = (khz * 10.0).round() / 10.0;
        if (rounded.fract()).abs() < 0.05 {
            format!("{}k", rounded.round() as i32)
        } else {
            format!("{rounded:.1}k")
        }
    } else if (freq.fract()).abs() < 0.05 {
        format!("{}", freq.round() as i32)
    } else {
        format!("{freq:.1}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::settings::{MAX_DISPLAY_FREQ, MIN_DISPLAY_FREQ};

    #[test]
    fn nice_steps_follow_one_two_five_progression() {
        assert_eq!(nice_step(24_000.0, 6), 5_000.0);
        assert_eq!(nice_step(22_050.0, 6), 5_000.0);
        assert_eq!(nice_step(8_000.0, 6), 2_000.0);
        assert_eq!(nice_step(1_000.0, 5), 200.0);
    }

    #[test]
    fn frequency_tick_labels_are_compact() {
        assert_eq!(format_freq_tick(0.0), "0");
        assert_eq!(format_freq_tick(50.0), "50");
        assert_eq!(format_freq_tick(1000.0), "1k");
        assert_eq!(format_freq_tick(2000.0), "2k");
        assert_eq!(format_freq_tick(2500.0), "2.5k");
        assert_eq!(format_freq_tick(20_000.0), "20k");
    }

    #[test]
    fn db_mapping_spans_the_plot() {
        let plot = Plot {
            x0: 10.0,
            y0: 20.0,
            x1: 210.0,
            y1: 220.0,
        };
        assert_eq!(db_to_y(plot, DISPLAY_DB_MIN), 220.0);
        assert_eq!(db_to_y(plot, DISPLAY_DB_MAX), 20.0);
        assert_eq!(db_to_y(plot, -70.0), 120.0);
        assert_eq!(db_to_y(plot, 0.0), 20.0);
    }

    #[test]
    fn log_mapping_matches_expected_columns() {
        let plot = Plot {
            x0: 0.0,
            y0: 0.0,
            x1: 600.0,
            y1: 100.0,
        };
        let x = freq_to_x(plot, 632.4555, 20.0, 20_000.0, true);
        // 632.4555 Hz is exactly halfway from 20 Hz to 20 kHz on a log axis.
        assert!((x - 300.0).abs() < 0.01, "got {x}");
        assert_eq!(
            freq_to_x(plot, MIN_DISPLAY_FREQ, 20.0, MAX_DISPLAY_FREQ, true),
            0.0
        );
        assert_eq!(
            freq_to_x(plot, MAX_DISPLAY_FREQ, 20.0, MAX_DISPLAY_FREQ, true),
            600.0
        );
    }

    #[test]
    fn linear_mapping_is_proportional() {
        let plot = Plot {
            x0: 50.0,
            y0: 0.0,
            x1: 650.0,
            y1: 100.0,
        };
        assert!((freq_to_x(plot, 12_000.0, 0.0, 24_000.0, false) - 350.0).abs() < 1e-9);
        assert_eq!(freq_to_x(plot, 0.0, 0.0, 24_000.0, false), 50.0);
        assert_eq!(freq_to_x(plot, 24_000.0, 0.0, 24_000.0, false), 650.0);
    }

    #[test]
    fn narrow_canvas_keeps_a_usable_plot() {
        let narrow = compute_plot(320.0, 380.0);
        assert_eq!(narrow.x0, 40.0);
        assert_eq!(narrow.x1, 310.0);
        assert!(narrow.y1 > narrow.y0);
        let wide = compute_plot(1200.0, 500.0);
        assert_eq!(wide.x0, 54.0);
        assert_eq!(wide.x1, 1182.0);
    }
}
