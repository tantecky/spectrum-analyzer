/// Fixed-capacity ring buffer of mono audio samples.
#[derive(Debug, Clone)]
pub struct SampleRing {
    buffer: Vec<f32>,
    write_pos: usize,
    filled: usize,
}

impl SampleRing {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "ring buffer capacity must be positive");
        Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            filled: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.filled
    }

    pub fn is_empty(&self) -> bool {
        self.filled == 0
    }

    pub fn clear(&mut self) {
        self.write_pos = 0;
        self.filled = 0;
    }

    pub fn push(&mut self, samples: &[f32]) {
        if samples.is_empty() {
            return;
        }
        let cap = self.buffer.len();
        if samples.len() >= cap {
            // Only the newest `cap` samples can survive in the ring.
            self.buffer.copy_from_slice(&samples[samples.len() - cap..]);
            self.write_pos = 0;
            self.filled = cap;
            return;
        }
        for &sample in samples {
            self.buffer[self.write_pos] = sample;
            self.write_pos += 1;
            if self.write_pos == cap {
                self.write_pos = 0;
            }
            if self.filled < cap {
                self.filled += 1;
            }
        }
    }

    /// Copies the newest `out.len()` samples into `out`, oldest first.
    /// Leading samples are zero when fewer than `out.len()` samples exist.
    pub fn latest_into(&self, out: &mut [f32]) {
        let cap = self.buffer.len();
        assert!(
            out.len() <= cap,
            "requested window is larger than the ring capacity"
        );
        let available = out.len().min(self.filled);
        let leading_zeros = out.len() - available;
        out[..leading_zeros].fill(0.0);
        if available == 0 {
            return;
        }
        let mut idx = (self.write_pos + cap - available) % cap;
        for slot in &mut out[leading_zeros..] {
            *slot = self.buffer[idx];
            idx += 1;
            if idx == cap {
                idx = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_ring_returns_zeros() {
        let ring = SampleRing::new(8);
        let mut out = [1.0; 4];
        ring.latest_into(&mut out);
        assert_eq!(out, [0.0; 4]);
    }

    #[test]
    fn partial_ring_pads_with_leading_zeros() {
        let mut ring = SampleRing::new(8);
        ring.push(&[1.0, 2.0, 3.0]);
        let mut out = [0.0; 5];
        ring.latest_into(&mut out);
        assert_eq!(out, [0.0, 0.0, 1.0, 2.0, 3.0]);
    }

    #[test]
    fn returns_newest_window_across_wrap() {
        let mut ring = SampleRing::new(5);
        ring.push(&[1.0, 2.0, 3.0, 4.0]);
        ring.push(&[5.0, 6.0, 7.0]);
        let mut out = [0.0; 4];
        ring.latest_into(&mut out);
        assert_eq!(out, [4.0, 5.0, 6.0, 7.0]);
    }

    #[test]
    fn large_push_keeps_only_newest_samples() {
        let mut ring = SampleRing::new(4);
        ring.push(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let mut out = [0.0; 4];
        ring.latest_into(&mut out);
        assert_eq!(out, [3.0, 4.0, 5.0, 6.0]);
    }
}
