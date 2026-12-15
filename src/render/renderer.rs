use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasGradient, CanvasRenderingContext2d, Document, HtmlCanvasElement};

use crate::dsp::fft::display_frequency_range;
use crate::dsp::settings::{PlotStyle, DB_MIN, DISPLAY_DB_MAX, DISPLAY_DB_MIN};
use crate::render::scale::{compute_plot, db_to_y, format_freq_tick, freq_to_x, nice_step, Plot};

const BACKGROUND_TOP: &str = "#0c1420";
const BACKGROUND_BOTTOM: &str = "#080c13";
const AXIS_TEXT: &str = "#7b8ea6";
const AXIS_TEXT_DIM: &str = "#52657c";
const GRID_MAJOR: &str = "#1a2839";
const GRID_MINOR: &str = "#121c29";
const PLOT_BORDER: &str = "#24364b";
const PEAK_COLOR: &str = "rgba(253, 224, 71, 0.82)";
const FONT_STACK: &str = "ui-monospace, SFMono-Regular, Menlo, Consolas, monospace";
const MAX_DPR: f64 = 2.0;

/// Canvas 2D spectrum renderer with a cached static layer (background, grid and
/// axis labels). The per-frame path only blits the cache and draws the spectrum.
pub struct SpectrumRenderer {
    ctx: CanvasRenderingContext2d,
    static_canvas: HtmlCanvasElement,
    static_ctx: CanvasRenderingContext2d,
    css_width: f64,
    css_height: f64,
    dpr: f64,
    backing_width: u32,
    backing_height: u32,
    plot: Plot,
    columns: usize,
    sample_rate: f32,
    log_scale: bool,
    static_sample_rate: f32,
    static_log_scale: bool,
    plot_style: PlotStyle,
    draw_peaks: bool,
    stroke_gradient: CanvasGradient,
    fill_gradient: CanvasGradient,
    has_layout: bool,
}

impl SpectrumRenderer {
    pub fn new(canvas: &HtmlCanvasElement) -> Result<Self, JsValue> {
        let ctx = canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("2D canvas context is unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        let document: Document = web_sys::window()
            .ok_or_else(|| JsValue::from_str("No window available"))?
            .document()
            .ok_or_else(|| JsValue::from_str("No document available"))?;
        let static_canvas = document
            .create_element("canvas")?
            .dyn_into::<HtmlCanvasElement>()?;
        let static_ctx = static_canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("2D static context is unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        // Placeholder gradient, replaced during the first resize.
        let placeholder = ctx.create_linear_gradient(0.0, 0.0, 1.0, 1.0);
        let _ = placeholder.add_color_stop(0.0, "#22d3ee");

        Ok(Self {
            ctx,
            static_canvas,
            static_ctx,
            css_width: 0.0,
            css_height: 0.0,
            dpr: 1.0,
            backing_width: 0,
            backing_height: 0,
            plot: Plot {
                x0: 50.0,
                y0: 20.0,
                x1: 300.0,
                y1: 150.0,
            },
            columns: 0,
            sample_rate: 48_000.0,
            log_scale: true,
            static_sample_rate: -1.0,
            static_log_scale: true,
            plot_style: PlotStyle::Line,
            draw_peaks: true,
            stroke_gradient: placeholder.clone(),
            fill_gradient: placeholder,
            has_layout: false,
        })
    }

    pub fn columns(&self) -> usize {
        self.columns
    }

    /// Recomputes the backing store and cached layers for a new CSS size/DPR.
    /// `dpr` is capped to keep full-canvas redraws cheap on high-density phones.
    pub fn resize(&mut self, css_width: f64, css_height: f64, dpr: f64) {
        let css_width = css_width.max(0.0);
        let css_height = css_height.max(0.0);
        let dpr = if dpr.is_finite() {
            dpr.clamp(0.5, MAX_DPR)
        } else {
            1.0
        };

        let backing_width = (css_width * dpr).round().max(1.0) as u32;
        let backing_height = (css_height * dpr).round().max(1.0) as u32;

        let unchanged = self.has_layout
            && self.backing_width == backing_width
            && self.backing_height == backing_height
            && (self.dpr - dpr).abs() < f64::EPSILON;
        if unchanged {
            return;
        }

        self.css_width = css_width;
        self.css_height = css_height;
        self.dpr = dpr;
        self.backing_width = backing_width;
        self.backing_height = backing_height;

        if let Some(html_canvas) = self.ctx.canvas() {
            html_canvas.set_width(backing_width);
            html_canvas.set_height(backing_height);
        }
        self.static_canvas.set_width(backing_width);
        self.static_canvas.set_height(backing_height);

        self.plot = compute_plot(css_width, css_height);
        self.columns = ((self.plot.width() * dpr).round() as usize).clamp(1, 8192);
        self.has_layout = true;
        self.rebuild_gradients();
        self.rebuild_static();
    }

    /// Keeps the cached frequency axis in sync with the engine. Label changes
    /// only require redrawing the static layer, not resizing the canvas.
    pub fn sync_axis(&mut self, sample_rate: f32, log_scale: bool) {
        self.sample_rate = sample_rate;
        self.log_scale = log_scale;
        if !self.has_layout {
            return;
        }
        let sample_rate_changed = (self.static_sample_rate - sample_rate).abs() > 0.5;
        if sample_rate_changed || self.static_log_scale != log_scale {
            self.rebuild_static();
        }
    }

    pub fn set_draw_peaks(&mut self, draw: bool) {
        self.draw_peaks = draw;
    }

    pub fn set_plot_style(&mut self, style: PlotStyle) {
        self.plot_style = style;
    }

    fn rebuild_gradients(&mut self) {
        let plot = self.plot;

        let stroke = self.ctx.create_linear_gradient(plot.x0, 0.0, plot.x1, 0.0);
        let _ = stroke.add_color_stop(0.0, "#38bdf8");
        let _ = stroke.add_color_stop(0.45, "#2dd4bf");
        let _ = stroke.add_color_stop(1.0, "#a3e635");
        self.stroke_gradient = stroke;

        let fill = self.ctx.create_linear_gradient(0.0, plot.y0, 0.0, plot.y1);
        let _ = fill.add_color_stop(0.0, "rgba(45, 212, 191, 0.38)");
        let _ = fill.add_color_stop(0.5, "rgba(34, 211, 238, 0.13)");
        let _ = fill.add_color_stop(1.0, "rgba(34, 211, 238, 0.0)");
        self.fill_gradient = fill;
    }

    fn rebuild_static(&mut self) {
        let ctx = self.static_ctx.clone();
        let plot = self.plot;
        let width = self.css_width;
        let height = self.css_height;
        let dpr = self.dpr;
        let sample_rate = self.sample_rate;
        let log_scale = self.log_scale;

        if width <= 0.0 || height <= 0.0 {
            return;
        }

        let _ = ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0);
        ctx.set_global_alpha(1.0);

        // Background: subtle vertical gradient.
        let background = ctx.create_linear_gradient(0.0, 0.0, 0.0, height);
        let _ = background.add_color_stop(0.0, BACKGROUND_TOP);
        let _ = background.add_color_stop(1.0, BACKGROUND_BOTTOM);
        ctx.set_fill_style_canvas_gradient(&background);
        ctx.fill_rect(0.0, 0.0, width, height);

        // A soft tint behind the plot area separates it from the frame.
        let plot_fill = ctx.create_linear_gradient(0.0, plot.y0, 0.0, plot.y1);
        let _ = plot_fill.add_color_stop(0.0, "rgba(56, 189, 248, 0.045)");
        let _ = plot_fill.add_color_stop(1.0, "rgba(56, 189, 248, 0.008)");
        ctx.set_fill_style_canvas_gradient(&plot_fill);
        ctx.fill_rect(plot.x0, plot.y0, plot.width(), plot.height());

        let narrow = width < 560.0;
        let label_size = if narrow { 9.5 } else { 10.5 };
        ctx.set_font(&format!("{label_size}px {FONT_STACK}"));

        // Horizontal grid + dBFS labels.
        ctx.set_line_width(1.0);
        ctx.set_text_align("right");
        ctx.set_text_baseline("middle");
        let mut db = DISPLAY_DB_MIN;
        while db <= DISPLAY_DB_MAX + 0.01 {
            let y = db_to_y(plot, db).round() + 0.5;
            let is_edge = db <= DISPLAY_DB_MIN + 0.01 || db >= DISPLAY_DB_MAX - 0.01;
            ctx.set_stroke_style_str(if is_edge { "#22354a" } else { GRID_MAJOR });
            ctx.begin_path();
            ctx.move_to(plot.x0, y);
            ctx.line_to(plot.x1, y);
            ctx.stroke();

            ctx.set_fill_style_str(AXIS_TEXT);
            ctx.fill_text(&format!("{}", db as i32), plot.x0 - 7.0, y)
                .ok();
            db += 10.0;
        }

        // Vertical frequency grid + labels.
        let (f_min, f_max) = display_frequency_range(sample_rate, log_scale);
        draw_frequency_axis(&ctx, plot, f_min, f_max, log_scale, narrow);

        // Unit captions above the plot.
        ctx.set_font(&format!("{label_size}px {FONT_STACK}"));
        ctx.set_fill_style_str(AXIS_TEXT_DIM);
        ctx.set_text_baseline("alphabetic");
        ctx.set_text_align("left");
        ctx.fill_text("dBFS", plot.x0, (plot.y0 - 7.0).max(10.0))
            .ok();
        ctx.set_text_align("right");
        ctx.fill_text("Hz", plot.x1, (plot.y0 - 7.0).max(10.0)).ok();

        // Plot frame, drawn last so grid lines end neatly inside it.
        ctx.set_stroke_style_str(PLOT_BORDER);
        ctx.set_line_width(1.0);
        ctx.begin_path();
        let x0 = plot.x0.round() + 0.5;
        let x1 = plot.x1.round() - 0.5;
        let y0 = plot.y0.round() + 0.5;
        let y1 = plot.y1.round() - 0.5;
        ctx.move_to(x0, y0);
        ctx.line_to(x1, y0);
        ctx.line_to(x1, y1);
        ctx.line_to(x0, y1);
        ctx.close_path();
        ctx.stroke();

        self.static_sample_rate = sample_rate;
        self.static_log_scale = log_scale;
    }

    /// Draws one frame. `smoothed` and `peaks` are dBFS values per display
    /// column (left to right), as produced by [`crate::dsp::SpectrumEngine`].
    pub fn render(&mut self, smoothed: &[f32], peaks: &[f32]) {
        if !self.has_layout || self.backing_width == 0 || self.backing_height == 0 {
            return;
        }

        // 1. Blit the cached background at device resolution.
        let _ = self.ctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        let _ = self.ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
            &self.static_canvas,
            0.0,
            0.0,
            self.backing_width as f64,
            self.backing_height as f64,
        );

        // 2. Work in CSS pixels from here on.
        let _ = self
            .ctx
            .set_transform(self.dpr, 0.0, 0.0, self.dpr, 0.0, 0.0);
        self.ctx.set_global_alpha(1.0);

        let plot = self.plot;
        let count = smoothed.len().min(self.columns);
        if count == 0 {
            return;
        }

        if self.plot_style == PlotStyle::Bins {
            self.render_bins(plot, count, smoothed, peaks);
            return;
        }

        let x_at = |i: usize| -> f64 {
            if count <= 1 {
                plot.x0
            } else {
                plot.x0 + plot.width() * (i as f64 / (count - 1) as f64)
            }
        };

        // Filled area under the curve.
        self.ctx.begin_path();
        self.ctx.move_to(plot.x0, plot.y1);
        for (i, &db) in smoothed.iter().enumerate().take(count) {
            self.ctx.line_to(x_at(i), db_to_y(plot, db));
        }
        self.ctx.line_to(plot.x1, plot.y1);
        self.ctx.close_path();
        self.ctx.set_fill_style_canvas_gradient(&self.fill_gradient);
        self.ctx.fill();

        // Peak-hold outline sits beneath the live curve.
        if self.draw_peaks {
            let peak_count = peaks.len().min(count);
            if peak_count > 0 {
                self.ctx.begin_path();
                for (i, &db) in peaks.iter().enumerate().take(peak_count) {
                    let x = x_at(i);
                    let y = db_to_y(plot, db);
                    if i == 0 {
                        self.ctx.move_to(x, y);
                    } else {
                        self.ctx.line_to(x, y);
                    }
                }
                self.ctx.set_stroke_style_str(PEAK_COLOR);
                self.ctx.set_line_width(1.0);
                self.ctx.set_line_join("round");
                self.ctx.set_line_cap("round");
                self.ctx.stroke();
            }
        }

        // Live spectrum: a soft wide glow under a crisp stroke.
        self.ctx.begin_path();
        for (i, &db) in smoothed.iter().enumerate().take(count) {
            let x = x_at(i);
            let y = db_to_y(plot, db);
            if i == 0 {
                self.ctx.move_to(x, y);
            } else {
                self.ctx.line_to(x, y);
            }
        }
        self.ctx
            .set_stroke_style_canvas_gradient(&self.stroke_gradient);
        self.ctx.set_line_join("round");
        self.ctx.set_line_cap("round");

        self.ctx.set_global_alpha(0.24);
        self.ctx.set_line_width(6.0);
        self.ctx.stroke();

        self.ctx.set_global_alpha(1.0);
        self.ctx.set_line_width(2.0);
        self.ctx.stroke();
    }

    fn render_bins(&mut self, plot: Plot, count: usize, smoothed: &[f32], peaks: &[f32]) {
        // There is roughly one display column per device pixel. Aggregate them
        // into bars a few CSS pixels wide so bins stay distinct at high DPI;
        // taking the maximum keeps narrow peaks visible inside each bar.
        let target_pitch = 3.0_f64;
        let bar_count = ((plot.width() / target_pitch).floor() as usize).clamp(1, count);
        let cell = plot.width() / bar_count as f64;
        let gap = if cell >= 2.0 { cell * 0.22 } else { 0.0 };
        let bar_width = (cell - gap).max(1.0 / self.dpr);
        let offset = (cell - bar_width) * 0.5;

        let bar_range = |bar: usize| {
            let start = bar * count / bar_count;
            let end = ((bar + 1) * count / bar_count).max(start + 1).min(count);
            start..end
        };
        let bar_level = |values: &[f32], bar: usize| {
            values[bar_range(bar)]
                .iter()
                .copied()
                .fold(DB_MIN, f32::max)
        };

        self.ctx.begin_path();
        let mut has_bars = false;
        for bar in 0..bar_count {
            let db = bar_level(smoothed, bar);
            if db <= DB_MIN + 0.01 {
                continue;
            }
            let y = db_to_y(plot, db);
            let height = plot.y1 - y;
            if height <= 0.0 {
                continue;
            }
            let x = plot.x0 + bar as f64 * cell + offset;
            self.ctx.rect(x, y, bar_width, height);
            has_bars = true;
        }
        if has_bars {
            self.ctx
                .set_fill_style_canvas_gradient(&self.stroke_gradient);
            self.ctx.set_global_alpha(0.86);
            self.ctx.fill();
            self.ctx.set_global_alpha(1.0);
        }

        if self.draw_peaks && peaks.len() >= count {
            self.ctx.begin_path();
            for bar in 0..bar_count {
                let db = bar_level(peaks, bar);
                let x = plot.x0 + (bar as f64 + 0.5) * cell;
                let y = db_to_y(plot, db);
                if bar == 0 {
                    self.ctx.move_to(x, y);
                } else {
                    self.ctx.line_to(x, y);
                }
            }
            self.ctx.set_stroke_style_str(PEAK_COLOR);
            self.ctx.set_line_width(1.0);
            self.ctx.set_line_join("round");
            self.ctx.set_line_cap("round");
            self.ctx.stroke();
        }
    }
}

fn draw_frequency_axis(
    ctx: &CanvasRenderingContext2d,
    plot: Plot,
    f_min: f32,
    f_max: f32,
    log_scale: bool,
    narrow: bool,
) {
    if log_scale {
        // Faint minor lines at 2..9 within each decade.
        ctx.set_line_width(1.0);
        ctx.set_stroke_style_str(GRID_MINOR);
        let mut decade = 10.0_f32;
        while decade <= f_max {
            for multiple in 2..=9 {
                let freq = decade * multiple as f32;
                if freq >= f_min && freq <= f_max {
                    let x = freq_to_x(plot, freq, f_min, f_max, true).round() + 0.5;
                    ctx.begin_path();
                    ctx.move_to(x, plot.y0);
                    ctx.line_to(x, plot.y1);
                    ctx.stroke();
                }
            }
            decade *= 10.0;
        }

        const MAJOR_TICKS: [f32; 10] = [
            20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
        ];
        let mut ticks: Vec<f32> = MAJOR_TICKS
            .iter()
            .copied()
            .filter(|&f| f >= f_min - 0.01 && f <= f_max + 0.01)
            .collect();
        // Always label the top of the displayed band, even when the Nyquist
        // frequency is not a round number (8 kHz, 22.05 kHz, ...).
        if ticks.last().is_none_or(|&last| (f_max - last).abs() > 0.5) {
            ticks.push(f_max);
        }
        draw_ticks(
            ctx,
            plot,
            &ticks,
            |f| freq_to_x(plot, f, f_min, f_max, true),
            narrow,
        );
    } else {
        let step = nice_step(f_max - f_min, if narrow { 4 } else { 6 });
        let minor_step = step / 2.0;
        ctx.set_line_width(1.0);
        ctx.set_stroke_style_str(GRID_MINOR);
        let mut f = minor_step;
        while f < f_max {
            if ((f / step).fract()).abs() > 0.001 {
                let x = freq_to_x(plot, f, f_min, f_max, false).round() + 0.5;
                ctx.begin_path();
                ctx.move_to(x, plot.y0);
                ctx.line_to(x, plot.y1);
                ctx.stroke();
            }
            f += minor_step;
        }

        let mut ticks = Vec::new();
        let mut value = 0.0_f32;
        while value <= f_max + 0.01 {
            ticks.push(value);
            value += step;
        }
        // Mark Nyquist at the right edge when it is not already a round tick.
        if ticks.last().is_none_or(|&last| (f_max - last).abs() > 0.5) {
            ticks.push(f_max);
        }
        draw_ticks(
            ctx,
            plot,
            &ticks,
            |f| freq_to_x(plot, f, f_min, f_max, false),
            narrow,
        );
    }
}

fn draw_ticks(
    ctx: &CanvasRenderingContext2d,
    plot: Plot,
    ticks: &[f32],
    x_of: impl Fn(f32) -> f64,
    narrow: bool,
) {
    let label_y = plot.y1 + 15.0;
    let char_width = if narrow { 5.6 } else { 6.4 };
    let mut last_label_right = f64::NEG_INFINITY;

    ctx.set_line_width(1.0);
    ctx.set_text_baseline("middle");
    for &freq in ticks {
        let x = x_of(freq).round() + 0.5;
        ctx.set_stroke_style_str(GRID_MAJOR);
        ctx.begin_path();
        ctx.move_to(x, plot.y0);
        ctx.line_to(x, plot.y1);
        ctx.stroke();

        let label = format_freq_tick(freq);
        let half_width = label.chars().count() as f64 * char_width * 0.5 + 1.0;
        // Endpoint labels (20 Hz and the top of the axis) are shifted inward so
        // they stay fully visible instead of being dropped at the plot edges.
        let label_center = x.clamp(plot.x0 + half_width, plot.x1 - half_width);
        let left = label_center - half_width;
        let right = label_center + half_width;

        let collides = left < last_label_right + 1.0;
        if !collides {
            ctx.set_fill_style_str(AXIS_TEXT);
            ctx.set_text_align("center");
            ctx.fill_text(&label, label_center, label_y).ok();
            last_label_right = right;
        }
    }
}
