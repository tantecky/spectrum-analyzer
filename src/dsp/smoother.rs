use super::settings::{DB_MAX, DB_MIN, PEAK_DECAY_DB_PER_SEC};

/// Time-domain smoothing and peak-hold envelope for display columns (dBFS).
pub struct DisplaySmoother {
    current: Vec<f32>,
    peaks: Vec<f32>,
}

impl DisplaySmoother {
    pub fn new() -> Self {
        Self {
            current: Vec::new(),
            peaks: Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.current.len()
    }

    /// Resizes the display buffers, resetting them when the column count changes.
    pub fn ensure_columns(&mut self, columns: usize) {
        if self.current.len() != columns {
            self.current = vec![DB_MIN; columns];
            self.peaks = vec![DB_MIN; columns];
        }
    }

    /// Clears both envelopes back to the noise floor without resizing.
    pub fn reset(&mut self) {
        self.current.fill(DB_MIN);
        self.peaks.fill(DB_MIN);
    }

    /// Advances the envelopes toward `target` (raw values per column, in dBFS).
    ///
    /// `smoothing` is in [0, 1]: 0 responds quickly, 1 holds peaks longer.
    /// Attack is always faster than release so transients remain visible.
    pub fn update(&mut self, target: &[f32], dt: f32, smoothing: f32, peak_hold: bool) {
        if target.len() != self.current.len() {
            self.ensure_columns(target.len());
        }
        if target.is_empty() {
            return;
        }

        let dt = dt.clamp(0.0, 0.1);
        let smoothing = smoothing.clamp(0.0, 1.0);
        let attack_tau = 0.012 + 0.05 * smoothing;
        let release_tau = 0.035 + 0.60 * smoothing;
        let attack_alpha = if dt > 0.0 {
            1.0 - (-dt / attack_tau).exp()
        } else {
            1.0
        };
        let release_alpha = if dt > 0.0 {
            1.0 - (-dt / release_tau).exp()
        } else {
            1.0
        };
        let peak_fall = PEAK_DECAY_DB_PER_SEC * dt;

        for ((&raw, current), peak) in target
            .iter()
            .zip(self.current.iter_mut())
            .zip(self.peaks.iter_mut())
        {
            let raw = raw.clamp(DB_MIN, DB_MAX);
            let alpha = if raw > *current {
                attack_alpha
            } else {
                release_alpha
            };
            *current = (*current + (raw - *current) * alpha).clamp(DB_MIN, DB_MAX);

            if peak_hold {
                // Peak envelope never falls below the visible curve and holds
                // the largest raw level seen, decaying at a fixed dB/second.
                let decayed = (*peak - peak_fall).max(DB_MIN);
                *peak = raw.max(*current).max(decayed).clamp(DB_MIN, DB_MAX);
            } else {
                *peak = raw;
            }
        }
    }

    pub fn current(&self) -> &[f32] {
        &self.current
    }

    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }
}

impl Default for DisplaySmoother {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attack_is_faster_than_release() {
        let mut smoother = DisplaySmoother::new();
        smoother.ensure_columns(1);
        let target = [-20.0];
        let floor = [DB_MIN];

        // 0.1 seconds upward.
        for _ in 0..6 {
            smoother.update(&target, 1.0 / 60.0, 0.8, false);
        }
        let after_attack = smoother.current()[0];
        assert!(after_attack > -40.0, "attack too slow: {after_attack}");

        // Let it settle, then 0.1 seconds downward.
        for _ in 0..600 {
            smoother.update(&target, 1.0 / 60.0, 0.8, false);
        }
        assert!((smoother.current()[0] - (-20.0)).abs() < 0.01);
        for _ in 0..6 {
            smoother.update(&floor, 1.0 / 60.0, 0.8, false);
        }
        let after_release = smoother.current()[0];
        // The same elapsed time moves the level less on the way down.
        assert!(
            after_release < after_attack,
            "release should be slower: {after_release} vs {after_attack}"
        );
        assert!(
            after_release > -60.0,
            "release fell too far: {after_release}"
        );
    }

    #[test]
    fn response_is_independent_of_frame_rate() {
        let mut fast = DisplaySmoother::new();
        let mut slow = DisplaySmoother::new();
        fast.ensure_columns(4);
        slow.ensure_columns(4);
        let target = [-15.0, -35.0, -60.0, -5.0];

        for _ in 0..12 {
            fast.update(&target, 1.0 / 60.0, 0.6, false);
        }
        for _ in 0..24 {
            slow.update(&target, 1.0 / 120.0, 0.6, false);
        }
        for (a, b) in fast.current().iter().zip(slow.current()) {
            assert!((a - b).abs() < 0.05, "{a} vs {b}");
        }
    }

    #[test]
    fn peak_hold_decays_and_stays_above_curve() {
        let mut smoother = DisplaySmoother::new();
        smoother.ensure_columns(1);
        for _ in 0..10 {
            smoother.update(&[-10.0], 1.0 / 60.0, 0.5, true);
        }
        assert!(smoother.current()[0] > -30.0);
        assert!(smoother.peaks()[0] >= smoother.current()[0]);

        // Drop the signal; the peak must remain high at first.
        for _ in 0..6 {
            smoother.update(&[DB_MIN], 1.0 / 60.0, 0.5, true);
            assert!(smoother.peaks()[0] >= smoother.current()[0]);
        }
        assert!(
            smoother.peaks()[0] > -15.0,
            "peak fell too fast: {}",
            smoother.peaks()[0]
        );

        // After eight more seconds, a 12 dB/s decay should have reached the floor.
        for _ in 0..500 {
            smoother.update(&[DB_MIN], 1.0 / 60.0, 0.5, true);
        }
        // Release smoothing approaches the floor asymptotically, so allow a
        // tiny residual while requiring both envelopes to be effectively at the floor.
        assert!(
            smoother.peaks()[0] <= DB_MIN + 0.01,
            "peak {}",
            smoother.peaks()[0]
        );
        assert!(
            smoother.current()[0] <= DB_MIN + 0.01,
            "curve {}",
            smoother.current()[0]
        );
        assert!(smoother.peaks()[0] >= smoother.current()[0]);
    }

    #[test]
    fn disabling_peak_hold_tracks_raw_values() {
        let mut smoother = DisplaySmoother::new();
        smoother.ensure_columns(2);
        smoother.update(&[-10.0, -50.0], 1.0 / 60.0, 0.5, true);
        smoother.update(&[-40.0, -55.0], 1.0 / 60.0, 0.5, false);
        assert_eq!(smoother.peaks(), &[-40.0, -55.0]);
    }

    #[test]
    fn resizing_resets_the_buffers() {
        let mut smoother = DisplaySmoother::new();
        smoother.ensure_columns(3);
        smoother.update(&[-10.0, -20.0, -30.0], 0.05, 0.0, true);
        smoother.ensure_columns(5);
        assert_eq!(smoother.len(), 5);
        assert!(smoother.current().iter().all(|&v| v == DB_MIN));
        assert!(smoother.peaks().iter().all(|&v| v == DB_MIN));
    }
}
