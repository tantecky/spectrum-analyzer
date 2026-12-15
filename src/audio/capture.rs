use std::cell::{Cell, RefCell};
use std::rc::Rc;

use js_sys::{Array, Float32Array, Object, Promise, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AudioContext, AudioWorkletNode, MediaDevices, MediaStream, MediaStreamAudioSourceNode,
    MediaStreamConstraints, MediaStreamTrack, MessageEvent,
};

use crate::dsp::SpectrumEngine;

const WORKLET_URL: &str = "/audio-capture-worklet.js";
const PROCESSOR_NAME: &str = "spectrum-capture";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptureErrorKind {
    InsecureContext,
    Unsupported,
    PermissionDenied,
    NoDevice,
    DeviceBusy,
    Disconnected,
    AudioContextFailed,
    WorkletFailed,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaptureError {
    pub kind: CaptureErrorKind,
    pub detail: Option<String>,
}

impl CaptureError {
    fn new(kind: CaptureErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: Some(detail.into()),
        }
    }

    pub fn title(&self) -> &'static str {
        match self.kind {
            CaptureErrorKind::InsecureContext => "Secure connection required",
            CaptureErrorKind::Unsupported => "Browser not supported",
            CaptureErrorKind::PermissionDenied => "Microphone access blocked",
            CaptureErrorKind::NoDevice => "No microphone found",
            CaptureErrorKind::DeviceBusy => "Microphone is busy",
            CaptureErrorKind::Disconnected => "Microphone disconnected",
            CaptureErrorKind::AudioContextFailed => "Audio could not start",
            CaptureErrorKind::WorkletFailed => "Audio engine unavailable",
            CaptureErrorKind::Other => "Could not start the microphone",
        }
    }

    pub fn message(&self) -> &'static str {
        match self.kind {
            CaptureErrorKind::InsecureContext => {
                "Microphone access requires HTTPS (localhost is allowed for development). Open the app from a secure address and try again."
            }
            CaptureErrorKind::Unsupported => {
                "This browser does not expose the microphone and AudioWorklet APIs this app needs. Try a current version of Chrome, Edge, Firefox or Safari."
            }
            CaptureErrorKind::PermissionDenied => {
                "Your browser or system denied microphone access. Allow microphone permission for this site, then try again."
            }
            CaptureErrorKind::NoDevice => {
                "No audio input device was found. Connect a microphone and try again."
            }
            CaptureErrorKind::DeviceBusy => {
                "Another application may be using the microphone. Close it and try again."
            }
            CaptureErrorKind::Disconnected => {
                "The audio input stopped unexpectedly. Reconnect your microphone and start again."
            }
            CaptureErrorKind::AudioContextFailed => {
                "The browser could not create an audio context. Check that audio is allowed on this device."
            }
            CaptureErrorKind::WorkletFailed => {
                "The browser could not load the audio processor. Reload the page, or try a current version of Chrome, Edge, Firefox or Safari."
            }
            CaptureErrorKind::Other => {
                "The microphone could not be started. Check your device and browser settings, then try again."
            }
        }
    }

    pub fn hint(&self) -> Option<&'static str> {
        match self.kind {
            CaptureErrorKind::PermissionDenied => {
                Some("Use the site controls next to the address bar to change the microphone permission.")
            }
            CaptureErrorKind::InsecureContext => {
                Some("When deployed, serve this app over HTTPS.")
            }
            _ => None,
        }
    }
}

impl From<CaptureErrorKind> for CaptureError {
    fn from(kind: CaptureErrorKind) -> Self {
        Self { kind, detail: None }
    }
}

/// Creates and immediately resumes an AudioContext. Must be called from a user
/// gesture so browser autoplay policies allow audio processing to begin.
pub fn create_context() -> Result<AudioContext, CaptureError> {
    let context = AudioContext::new().map_err(|error| {
        CaptureError::new(
            CaptureErrorKind::AudioContextFailed,
            format!("AudioContext: {}", js_message(&error)),
        )
    })?;
    // The promise is awaited again once the worklet is ready; calling resume
    // here is what consumes the user activation.
    if let Ok(promise) = context.resume() {
        let _ = promise;
    }
    Ok(context)
}

pub struct AudioSession {
    context: AudioContext,
    source: MediaStreamAudioSourceNode,
    worklet: AudioWorkletNode,
    stream: MediaStream,
    on_message: Option<Closure<dyn FnMut(MessageEvent)>>,
    on_ended: Option<Closure<dyn FnMut()>>,
    ended: Rc<Cell<bool>>,
}

impl AudioSession {
    /// Requests the microphone and connects it to the Rust analyzer.
    ///
    /// `context` must come from [`create_context`], called synchronously in the
    /// click handler that started capture.
    pub async fn start(
        context: AudioContext,
        engine: Rc<RefCell<SpectrumEngine>>,
    ) -> Result<Self, CaptureError> {
        let window =
            web_sys::window().ok_or_else(|| CaptureError::from(CaptureErrorKind::Other))?;
        if !window.is_secure_context() {
            let _ = context.close();
            return Err(CaptureErrorKind::InsecureContext.into());
        }

        let media_devices: MediaDevices = match window.navigator().media_devices() {
            Ok(devices) => devices,
            Err(error) => {
                let _ = context.close();
                return Err(CaptureError::new(
                    CaptureErrorKind::Unsupported,
                    format!("mediaDevices: {}", js_message(&error)),
                ));
            }
        };

        let stream = match request_microphone(&media_devices).await {
            Ok(stream) => stream,
            Err(error) => {
                let _ = context.close();
                return Err(error);
            }
        };

        let track = match first_audio_track(&stream) {
            Some(track) => track,
            None => {
                abort_stream(&stream, &context);
                return Err(CaptureError::new(
                    CaptureErrorKind::NoDevice,
                    "stream contained no audio track",
                ));
            }
        };

        {
            let mut engine = engine.borrow_mut();
            engine.set_sample_rate(context.sample_rate());
            engine.reset();
        }

        let setup_result = setup_graph(&context, &stream, &track, engine).await;
        match setup_result {
            Ok((source, worklet, on_message, on_ended, ended)) => {
                if let Ok(promise) = context.resume() {
                    if let Err(error) = JsFuture::from(promise).await {
                        disconnect_graph(&context, &stream, &track, &source, &worklet);
                        return Err(CaptureError::new(
                            CaptureErrorKind::AudioContextFailed,
                            format!("resume: {}", js_message(&error)),
                        ));
                    }
                }
                Ok(Self {
                    context,
                    source,
                    worklet,
                    stream,
                    on_message: Some(on_message),
                    on_ended: Some(on_ended),
                    ended,
                })
            }
            Err(error) => {
                abort_stream(&stream, &context);
                Err(error)
            }
        }
    }

    pub fn has_ended(&self) -> bool {
        self.ended.get()
    }

    pub fn suspend(&self) -> Result<Promise, JsValue> {
        self.context.suspend()
    }

    pub fn resume(&self) -> Result<Promise, JsValue> {
        self.context.resume()
    }

    /// Stops tracks, disconnects nodes and closes the audio context.
    pub fn shutdown(mut self) {
        if let Ok(port) = self.worklet.port() {
            port.set_onmessage(None);
            port.close();
        }
        let _ = self.source.disconnect();
        let _ = self.worklet.disconnect();
        for_each_track(&self.stream, |track| {
            track.set_onended(None);
            track.stop();
        });
        let _ = self.context.close();
        self.on_message = None;
        self.on_ended = None;
    }
}

async fn setup_graph(
    context: &AudioContext,
    stream: &MediaStream,
    track: &MediaStreamTrack,
    engine: Rc<RefCell<SpectrumEngine>>,
) -> Result<
    (
        MediaStreamAudioSourceNode,
        AudioWorkletNode,
        Closure<dyn FnMut(MessageEvent)>,
        Closure<dyn FnMut()>,
        Rc<Cell<bool>>,
    ),
    CaptureError,
> {
    let worklet = context
        .audio_worklet()
        .map_err(|error| CaptureError::new(CaptureErrorKind::WorkletFailed, js_message(&error)))?;
    let module_promise = worklet
        .add_module(WORKLET_URL)
        .map_err(|error| CaptureError::new(CaptureErrorKind::WorkletFailed, js_message(&error)))?;
    JsFuture::from(module_promise)
        .await
        .map_err(|error| CaptureError::new(CaptureErrorKind::WorkletFailed, js_message(&error)))?;

    let node = AudioWorkletNode::new(context, PROCESSOR_NAME)
        .map_err(|error| CaptureError::new(CaptureErrorKind::WorkletFailed, js_message(&error)))?;
    let source = context
        .create_media_stream_source(stream)
        .map_err(|error| CaptureError::new(CaptureErrorKind::Other, js_message(&error)))?;

    let port = node
        .port()
        .map_err(|error| CaptureError::new(CaptureErrorKind::WorkletFailed, js_message(&error)))?;

    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        let data = event.data();
        if let Ok(samples) = data.dyn_into::<Float32Array>() {
            engine.borrow_mut().push_samples(&samples.to_vec());
        }
    });
    port.set_onmessage(Some(on_message.as_ref().unchecked_ref()));

    let ended = Rc::new(Cell::new(false));
    let ended_flag = ended.clone();
    let on_ended = Closure::<dyn FnMut()>::new(move || {
        ended_flag.set(true);
    });
    track.set_onended(Some(on_ended.as_ref().unchecked_ref()));

    source
        .connect_with_audio_node(&node)
        .map_err(|error| CaptureError::new(CaptureErrorKind::Other, js_message(&error)))?;
    node.connect_with_audio_node(&context.destination())
        .map_err(|error| CaptureError::new(CaptureErrorKind::Other, js_message(&error)))?;

    Ok((source, node, on_message, on_ended, ended))
}

async fn request_microphone(media_devices: &MediaDevices) -> Result<MediaStream, CaptureError> {
    // Raw-ish input: disable browser voice processing where it is supported.
    // Plain booleans are non-failing constraints, unlike `exact`.
    let audio = Object::new();
    let _ = Reflect::set(&audio, &"echoCancellation".into(), &JsValue::FALSE);
    let _ = Reflect::set(&audio, &"noiseSuppression".into(), &JsValue::FALSE);
    let _ = Reflect::set(&audio, &"autoGainControl".into(), &JsValue::FALSE);

    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&audio);
    constraints.set_video(&JsValue::FALSE);

    let promise = media_devices
        .get_user_media_with_constraints(&constraints)
        .map_err(|error| classify_get_user_media_error(&error))?;
    let stream = JsFuture::from(promise)
        .await
        .map_err(|error| classify_get_user_media_error(&error))?;
    stream
        .dyn_into::<MediaStream>()
        .map_err(|error| CaptureError::new(CaptureErrorKind::Other, js_message(&error)))
}

fn classify_get_user_media_error(error: &JsValue) -> CaptureError {
    let name = js_name(error);
    let detail = format!("{}: {}", name, js_message(error));
    let kind = match name.as_str() {
        "NotAllowedError" | "PermissionDeniedError" | "SecurityError" => {
            CaptureErrorKind::PermissionDenied
        }
        "NotFoundError" | "DevicesNotFoundError" => CaptureErrorKind::NoDevice,
        "NotReadableError" | "TrackStartError" => CaptureErrorKind::DeviceBusy,
        "NotSupportedError" | "TypeError" => CaptureErrorKind::Unsupported,
        _ => CaptureErrorKind::Other,
    };
    CaptureError::new(kind, detail)
}

fn first_audio_track(stream: &MediaStream) -> Option<MediaStreamTrack> {
    stream
        .get_audio_tracks()
        .get(0)
        .dyn_into::<MediaStreamTrack>()
        .ok()
}

fn for_each_track(stream: &MediaStream, mut action: impl FnMut(MediaStreamTrack)) {
    let tracks: Array = stream.get_tracks();
    for value in tracks.iter() {
        if let Ok(track) = value.dyn_into::<MediaStreamTrack>() {
            action(track);
        }
    }
}

fn disconnect_graph(
    context: &AudioContext,
    stream: &MediaStream,
    track: &MediaStreamTrack,
    source: &MediaStreamAudioSourceNode,
    worklet: &AudioWorkletNode,
) {
    track.set_onended(None);
    if let Ok(port) = worklet.port() {
        port.set_onmessage(None);
        port.close();
    }
    let _ = source.disconnect();
    let _ = worklet.disconnect();
    for_each_track(stream, |track| track.stop());
    let _ = context.close();
}

fn abort_stream(stream: &MediaStream, context: &AudioContext) {
    for_each_track(stream, |track| track.stop());
    let _ = context.close();
}

fn js_name(value: &JsValue) -> String {
    Reflect::get(value, &JsValue::from_str("name"))
        .ok()
        .and_then(|name| name.as_string())
        .unwrap_or_default()
}

fn js_message(value: &JsValue) -> String {
    Reflect::get(value, &JsValue::from_str("message"))
        .ok()
        .and_then(|message| message.as_string())
        .or_else(|| value.as_string())
        .unwrap_or_else(|| "unknown browser error".to_string())
}
