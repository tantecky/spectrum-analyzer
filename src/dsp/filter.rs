use super::settings::{HighPassSlope, MAX_HIGHPASS_CUTOFF_HZ, MIN_HIGHPASS_CUTOFF_HZ};

#[derive(Clone, Copy, Debug, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Biquad {
    fn high_pass(sample_rate: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * std::f64::consts::PI * cutoff_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: (1.0 + cos_w0) * 0.5 / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: (1.0 + cos_w0) * 0.5 / a0,
            a1: -2.0 * cos_w0 / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        output
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Stateful time-domain high-pass filter, supporting 12 and 24 dB/oct
/// Butterworth slopes. Coefficients and state use f64 for stable low cutoffs.
pub struct HighPassFilter {
    enabled: bool,
    cutoff_hz: f32,
    slope: HighPassSlope,
    sample_rate: f32,
    sections: [Biquad; 2],
    section_count: usize,
}

impl HighPassFilter {
    pub fn new(sample_rate: f32) -> Self {
        let mut filter = Self {
            enabled: false,
            cutoff_hz: 80.0,
            slope: HighPassSlope::Twelve,
            sample_rate: sanitize_sample_rate(sample_rate),
            sections: [Biquad::default(); 2],
            section_count: 0,
        };
        filter.rebuild();
        filter
    }

    pub fn configure(
        &mut self,
        sample_rate: f32,
        enabled: bool,
        cutoff_hz: f32,
        slope: HighPassSlope,
    ) {
        let sample_rate = sanitize_sample_rate(sample_rate);
        let cutoff_hz = if cutoff_hz.is_finite() {
            cutoff_hz.clamp(MIN_HIGHPASS_CUTOFF_HZ, MAX_HIGHPASS_CUTOFF_HZ)
        } else {
            80.0
        };
        let changed = self.enabled != enabled
            || self.slope != slope
            || (self.cutoff_hz - cutoff_hz).abs() > f32::EPSILON
            || (self.sample_rate - sample_rate).abs() > f32::EPSILON;
        if !changed {
            return;
        }
        self.enabled = enabled;
        self.cutoff_hz = cutoff_hz;
        self.slope = slope;
        self.sample_rate = sample_rate;
        self.rebuild();
        self.reset();
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn reset(&mut self) {
        for section in &mut self.sections {
            section.reset();
        }
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) {
        debug_assert_eq!(input.len(), output.len());
        if !self.enabled || self.section_count == 0 {
            output.copy_from_slice(input);
            return;
        }
        for (&sample, slot) in input.iter().zip(output.iter_mut()) {
            let mut value = f64::from(sample);
            for section in self.sections.iter_mut().take(self.section_count) {
                value = section.process(value);
            }
            *slot = value as f32;
        }
    }

    fn rebuild(&mut self) {
        let sample_rate = f64::from(self.sample_rate);
        let cutoff = f64::from(
            self.cutoff_hz
                .min(self.sample_rate * 0.45)
                .max(MIN_HIGHPASS_CUTOFF_HZ),
        );
        match self.slope {
            HighPassSlope::Twelve => {
                self.sections[0] =
                    Biquad::high_pass(sample_rate, cutoff, std::f64::consts::FRAC_1_SQRT_2);
                self.section_count = 1;
            }
            HighPassSlope::TwentyFour => {
                // 4th-order Butterworth: cascade of two 2nd-order sections.
                self.sections[0] = Biquad::high_pass(sample_rate, cutoff, 0.541_196_1);
                self.sections[1] = Biquad::high_pass(sample_rate, cutoff, 1.306_563);
                self.section_count = 2;
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::fft::sine_samples;
    use crate::dsp::settings::DEFAULT_SAMPLE_RATE;

    const SR: f32 = DEFAULT_SAMPLE_RATE;

    fn rms(samples: &[f32]) -> f32 {
        (samples.iter().map(|&v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
    }

    fn filtered_rms(frequency: f32, cutoff: f32, slope: HighPassSlope) -> f32 {
        let mut filter = HighPassFilter::new(SR);
        filter.configure(SR, true, cutoff, slope);
        let input = sine_samples(frequency, 1.0, SR, 48_000, 0);
        let mut output = vec![0.0; input.len()];
        filter.process_block(&input, &mut output);
        rms(&output[24_000..])
    }

    #[test]
    fn rejects_dc_and_passes_audio_band() {
        let mut filter = HighPassFilter::new(SR);
        filter.configure(SR, true, 80.0, HighPassSlope::Twelve);
        let dc = vec![1.0; 48_000];
        let mut output = vec![0.0; dc.len()];
        filter.process_block(&dc, &mut output);
        assert!(
            rms(&output[24_000..]) < 1e-3,
            "DC not rejected: {}",
            rms(&output[24_000..])
        );

        let tone_rms = filtered_rms(1000.0, 80.0, HighPassSlope::Twelve);
        let input_rms = std::f32::consts::FRAC_1_SQRT_2;
        assert!(
            (tone_rms - input_rms).abs() < 0.01,
            "1 kHz tone changed: {tone_rms}"
        );
    }

    #[test]
    fn steeper_slope_attenuates_low_frequencies_more() {
        let gentle = filtered_rms(50.0, 200.0, HighPassSlope::Twelve);
        let steep = filtered_rms(50.0, 200.0, HighPassSlope::TwentyFour);
        assert!(gentle < 0.1, "12 dB/oct not attenuating: {gentle}");
        assert!(
            steep < gentle * 0.25,
            "24 dB/oct should be much lower: {steep} vs {gentle}"
        );
    }

    #[test]
    fn disabled_bypass_and_reset_are_clean() {
        let mut filter = HighPassFilter::new(SR);
        filter.configure(SR, false, 80.0, HighPassSlope::Twelve);
        let input = [0.25, -0.5, 0.75];
        let mut output = [0.0; 3];
        filter.process_block(&input, &mut output);
        assert_eq!(output, input);

        filter.configure(SR, true, 80.0, HighPassSlope::Twelve);
        let mut warmup = vec![0.0; 128];
        filter.process_block(&[1.0; 128], &mut warmup);
        filter.reset();
        let zeros = [0.0; 4];
        let mut reset_output = [0.0; 4];
        filter.process_block(&zeros, &mut reset_output);
        assert!(reset_output.iter().all(|&v| v.abs() < 1e-12));
    }
}
