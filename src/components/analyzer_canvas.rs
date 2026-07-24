use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsCast;

use crate::audio::capture::AudioCapture;
use crate::audio::fft::FftProcessor;
use crate::graphics::render_loop::start_render_loop;
use crate::graphics::renderer::SpectrumRenderer;

#[component]
pub fn AnalyzerCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let (fft_size, set_fft_size) = signal(2048usize);
    let (smoothing, set_smoothing) = signal(0.8f32);

    Effect::new(move |_| {
        if let Some(canvas) = canvas_ref.get() {
            let window = web_sys::window().unwrap();
            let dpr = window.device_pixel_ratio();

            let context = canvas
                .get_context("2d")
                .unwrap()
                .unwrap()
                .dyn_into::<web_sys::CanvasRenderingContext2d>()
                .unwrap();

            let shared_buffer = Rc::new(RefCell::new(Vec::new()));
            let fft_size_val = fft_size.get();
            let mut fft_processor = FftProcessor::new(fft_size_val);
            let mut renderer = SpectrumRenderer::new(context, fft_size_val / 2);

            renderer.resize(&canvas, dpr as f32);

            let buffer_for_capture = shared_buffer.clone();
            let canvas_for_render = canvas.clone();
            let smoothing_val = smoothing.get();

            wasm_bindgen_futures::spawn_local(async move {
                let _capture = match AudioCapture::new(buffer_for_capture).await {
                    Ok(c) => c,
                    Err(e) => {
                        web_sys::console::error_1(&e);
                        return;
                    }
                };

                let bins = Rc::new(RefCell::new(vec![0.0f32; fft_size_val / 2]));
                let bins_for_render = bins.clone();

                start_render_loop(move || {
                    let buf = shared_buffer.borrow();
                    if !buf.is_empty() {
                        let mut bins = bins_for_render.borrow_mut();
                        fft_processor.process(&buf, &mut bins);
                        renderer.set_smoothing(smoothing_val);
                        renderer.render(&canvas_for_render, &bins);
                    }
                });
            });
        }
    });

    view! {
        <crate::components::controls::Controls
            fft_size=fft_size
            set_fft_size=set_fft_size
            smoothing=smoothing
            set_smoothing=set_smoothing
        />
        <div style="width: 100%; height: 70vh; position: relative;">
            <canvas node_ref=canvas_ref></canvas>
        </div>
    }
}
