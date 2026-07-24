use leptos::prelude::*;

#[component]
pub fn Controls(
    fft_size: ReadSignal<usize>,
    set_fft_size: WriteSignal<usize>,
    smoothing: ReadSignal<f32>,
    set_smoothing: WriteSignal<f32>,
) -> impl IntoView {
    let sizes = vec![512, 1024, 2048, 4096];

    view! {
        <div style="padding: 1rem; display: flex; gap: 2rem; align-items: center; flex-wrap: wrap;">
            <label style="display: flex; align-items: center; gap: 0.5rem;">
                "FFT Size:"
                <select
                    prop:value=move || fft_size.get().to_string()
                    on:change=move |ev| {
                        if let Ok(val) = event_target_value(&ev).parse::<usize>() {
                            set_fft_size.set(val);
                        }
                    }
                >
                    {sizes.into_iter().map(move |s| {
                        view! {
                            <option value=s.to_string() selected=move || fft_size.get() == s>
                                {s.to_string()}
                            </option>
                        }
                    }).collect_view()}
                </select>
            </label>

            <label style="display: flex; align-items: center; gap: 0.5rem;">
                "Smoothing:"
                <input
                    type="range"
                    min="0.0"
                    max="1.0"
                    step="0.05"
                    prop:value=move || smoothing.get().to_string()
                    on:input=move |ev| {
                        if let Ok(val) = event_target_value(&ev).parse::<f32>() {
                            set_smoothing.set(val);
                        }
                    }
                />
                <span>{move || format!("{:.2}", smoothing.get())}</span>
            </label>
        </div>
    }
}
