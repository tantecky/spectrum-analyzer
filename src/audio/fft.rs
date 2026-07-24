use rustfft::{num_complex::Complex, FftPlanner};
use std::sync::Arc;

pub struct FftProcessor {
    pub fft_size: usize,
    planner_fft: Arc<dyn rustfft::Fft<f32>>,
    hann_window: Vec<f32>,
    complex_buffer: Vec<Complex<f32>>,
    scratch_buffer: Vec<Complex<f32>>,
}

impl FftProcessor {
    pub fn new(fft_size: usize) -> Self {
        let mut planner = FftPlanner::new();
        let planner_fft = planner.plan_fft_forward(fft_size);
        let hann_window = (0..fft_size)
            .map(|n| {
                0.5 * (1.0
                    - (2.0 * std::f32::consts::PI * n as f32 / (fft_size - 1) as f32).cos())
            })
            .collect();

        Self {
            fft_size,
            planner_fft,
            hann_window,
            complex_buffer: vec![Complex::new(0.0, 0.0); fft_size],
            scratch_buffer: vec![Complex::new(0.0, 0.0); fft_size],
        }
    }

    pub fn process(&mut self, input: &[f32], output_bins: &mut [f32]) {
        let len = input.len().min(self.fft_size);
        for (i, sample) in input.iter().enumerate().take(len) {
            self.complex_buffer[i] = Complex::new(sample * self.hann_window[i], 0.0);
        }

        self.planner_fft
            .process_with_scratch(&mut self.complex_buffer, &mut self.scratch_buffer);

        let num_bins = output_bins.len().min(self.fft_size / 2);
        for (i, bin) in output_bins.iter_mut().enumerate().take(num_bins) {
            let mag = self.complex_buffer[i].norm();
            let db = 20.0 * (mag / (self.fft_size as f32)).max(1e-5).log10();
            *bin = ((db + 80.0) / 80.0).clamp(0.0, 1.0);
        }
    }
}
