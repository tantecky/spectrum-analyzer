use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement};

pub struct SpectrumRenderer {
    context: CanvasRenderingContext2d,
    smoothed_bins: Vec<f32>,
    smoothing_factor: f32,
}

impl SpectrumRenderer {
    pub fn new(context: CanvasRenderingContext2d, num_bins: usize) -> Self {
        Self {
            context,
            smoothed_bins: vec![0.0; num_bins],
            smoothing_factor: 0.8,
        }
    }

    pub fn set_smoothing(&mut self, factor: f32) {
        self.smoothing_factor = factor.clamp(0.0, 1.0);
    }

    pub fn render(&mut self, canvas: &HtmlCanvasElement, bins: &[f32]) {
        let width = canvas.width() as f64;
        let height = canvas.height() as f64;

        self.context.set_fill_style_str("#121212");
        self.context.fill_rect(0.0, 0.0, width, height);

        self.context.set_stroke_style_str("#00ff88");
        self.context.set_line_width(2.0);
        self.context.begin_path();

        let num_bins = bins.len().min(self.smoothed_bins.len());
        for (i, &bin) in bins.iter().enumerate().take(num_bins) {
            self.smoothed_bins[i] =
                self.smoothed_bins[i] * self.smoothing_factor + bin * (1.0 - self.smoothing_factor);

            let x = (i as f64 / num_bins as f64) * width;
            let y = height - self.smoothed_bins[i] as f64 * height;

            if i == 0 {
                self.context.move_to(x, y);
            } else {
                self.context.line_to(x, y);
            }
        }

        self.context.stroke();

        for (i, &smoothed) in self.smoothed_bins.iter().enumerate().take(num_bins) {
            let x = (i as f64 / num_bins as f64) * width;
            let bar_height = smoothed as f64 * height;
            let y = height - bar_height;

            let hue = (i as f64 / num_bins as f64) * 270.0;
            let style = format!("hsla({}, 100%, 50%, 0.3)", hue);
            self.context.set_fill_style_str(&style);
            self.context.fill_rect(x, y, width / num_bins as f64, bar_height);
        }
    }

    pub fn resize(&mut self, canvas: &HtmlCanvasElement, dpr: f32) {
        let element: &Element = canvas.dyn_ref().unwrap();
        let rect = element.get_bounding_client_rect();
        let width = rect.width() as f32 * dpr;
        let height = rect.height() as f32 * dpr;
        canvas.set_width(width as u32);
        canvas.set_height(height as u32);
    }
}
