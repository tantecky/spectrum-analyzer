use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

pub struct AudioCapture {
    context: web_sys::AudioContext,
    _shared_buffer: Rc<RefCell<Vec<f32>>>,
}

impl AudioCapture {
    pub async fn new(shared_buffer: Rc<RefCell<Vec<f32>>>) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window"))?;
        let navigator = window.navigator();
        let media_devices = navigator.media_devices()?;

        let constraints = web_sys::MediaStreamConstraints::new();
        constraints.set_audio(&JsValue::from_bool(true));
        constraints.set_video(&JsValue::from_bool(false));

        let promise = media_devices.get_user_media_with_constraints(&constraints)?;
        let stream: web_sys::MediaStream = wasm_bindgen_futures::JsFuture::from(promise)
            .await?
            .dyn_into::<web_sys::MediaStream>()?;

        let context = web_sys::AudioContext::new()?;

        let source = context.create_media_stream_source(&stream)?;
        let script_processor = context.create_script_processor_with_buffer_size(2048)?;

        let buf_clone = shared_buffer.clone();
        let onaudioprocess = Closure::wrap(Box::new(move |event: web_sys::AudioProcessingEvent| {
            if let Ok(input_buffer) = event.input_buffer() {
                if let Ok(channel_data) = input_buffer.get_channel_data(0) {
                    let mut buf = buf_clone.borrow_mut();
                    buf.clear();
                    buf.extend_from_slice(&channel_data);
                }
            }
        }) as Box<dyn FnMut(web_sys::AudioProcessingEvent)>);

        script_processor.set_onaudioprocess(Some(onaudioprocess.as_ref().unchecked_ref()));
        onaudioprocess.forget();

        source.connect_with_audio_node(&script_processor)?;
        script_processor.connect_with_audio_node(&context.destination())?;

        Ok(Self {
            context,
            _shared_buffer: shared_buffer,
        })
    }

    #[allow(dead_code)]
    pub fn resume(&self) {
        let _ = self.context.resume();
    }
}
