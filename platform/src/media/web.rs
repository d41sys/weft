//! A page: the page's own media elements.
//!
//! A video is an `HtmlVideoElement` that is not in the document; the browser decodes and plays it
//! with its own clock. A frame reaches the GPU from the element itself
//! (`Queue::copy_external_image_to_texture`), without being read into memory; where that is not
//! possible the frame is drawn on a canvas and read from there. A sound is an `HtmlAudioElement`
//! that is loaded when it is opened. The microphone is `getUserMedia`; its samples are read
//! as PCM by an audio graph and kept as a WAV, so that finishing a recording needs no waiting.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use js_sys::{Array, Function, Object, Reflect, Uint8Array};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AudioContext, AudioProcessingEvent, Blob, BlobPropertyBag, CanvasRenderingContext2d,
    DomException, HtmlAudioElement, HtmlCanvasElement, HtmlMediaElement, HtmlVideoElement,
    MediaStream, MediaStreamConstraints, ScriptProcessorNode, TextTrack, TextTrackMode, Url,
    VttCue,
};
use weft_gfx::{NativeTexture, RendererId};

use super::{
    AudioPlayer, AudioPoll, Backend, CaptionTrack, Frame, MediaError, Permission, Pixels, Poll,
    Recorder, Recording, Source, VideoDecoder, level_of, wav_16,
};

/// The page's one thread owns every object here. The traits ask for `Send` and `Sync` where the
/// system's objects may be used from any thread, which a page's are never.
#[derive(Debug)]
struct OnPage<T>(T);

// SAFETY: a page runs the program on one thread; nothing here is handed to another.
unsafe impl<T> Send for OnPage<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for OnPage<T> {}

thread_local! {
    /// What the person has said of the microphone, as far as this page has seen.
    static MICROPHONE: Cell<Permission> = const { Cell::new(Permission::Undetermined) };
    static QUERIED: Cell<bool> = const { Cell::new(false) };
}

pub(super) struct Page;

fn mime(extension: Option<&str>) -> &'static str {
    match extension {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("mov") => "video/quicktime",
        Some("ogv") => "video/ogg",
        Some("wav") => "audio/wav",
        Some("mp3") => "audio/mpeg",
        Some("ogg") | Some("oga") | Some("opus") => "audio/ogg",
        Some("m4a") => "audio/mp4",
        Some("aac") => "audio/aac",
        Some("flac") => "audio/flac",
        _ => "application/octet-stream",
    }
}

/// An address made for bytes, let go when the element that plays it is.
struct ObjectUrl(String);

impl Drop for ObjectUrl {
    fn drop(&mut self) {
        let _ = Url::revoke_object_url(&self.0);
    }
}

fn failed(e: JsValue) -> MediaError {
    MediaError::Failed(
        e.dyn_ref::<DomException>()
            .map(DomException::message)
            .or_else(|| e.as_string())
            .unwrap_or_else(|| "the page could not do it".to_string()),
    )
}

/// What the element is to load for `source`.
fn locate(source: &Source) -> Result<(String, Option<ObjectUrl>), MediaError> {
    match source {
        Source::File(p) => Ok((p.to_string_lossy().into_owned(), None)),
        Source::Url(u) => Ok((u.clone(), None)),
        Source::Bytes(bytes, _) => {
            let array = Uint8Array::from(&bytes[..]);
            let parts = Array::of1(&array);
            let options = BlobPropertyBag::new();
            options.set_type(mime(source.extension().as_deref()));
            let blob =
                Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(failed)?;
            let url = Url::create_object_url_with_blob(&blob).map_err(failed)?;
            Ok((url.clone(), Some(ObjectUrl(url))))
        }
    }
}

fn element<T: JsCast>(tag: &str) -> Result<T, MediaError> {
    web_sys::window()
        .and_then(|w| w.document())
        .ok_or(MediaError::Unsupported)?
        .create_element(tag)
        .map_err(failed)?
        .dyn_into::<T>()
        .map_err(|_| MediaError::Unsupported)
}

fn media_error(el: &HtmlMediaElement) -> Option<String> {
    el.error().map(|e| {
        let message = e.message();
        if message.is_empty() {
            match e.code() {
                1 => "loading was stopped",
                2 => "the network failed",
                3 => "the file could not be decoded",
                _ => "the file or the address cannot be played",
            }
            .to_string()
        } else {
            message
        }
    })
}

fn duration_of(el: &HtmlMediaElement) -> Option<f64> {
    let d = el.duration();
    (d.is_finite() && d > 0.0).then_some(d)
}

/// What the browser's promise of `play` said: a refusal (no click yet) leaves the element paused,
/// as the player will see.
fn play(el: &HtmlMediaElement) {
    if let Ok(promise) = el.play() {
        spawn_local(async move {
            let _ = JsFuture::from(promise).await;
        });
    }
}

impl Backend for Page {
    fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
        let (url, object) = locate(source)?;
        let el: HtmlVideoElement = element("video")?;
        el.set_preload("auto");
        let _ = el.set_attribute("playsinline", "");
        el.set_src(&url);
        el.load();
        Ok(Box::new(Video {
            el,
            _object: object,
            tracks: RefCell::new(Vec::new()),
            chosen: None,
            sent: None,
        }))
    }

    fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
        let (url, object) = locate(source)?;
        let el: HtmlAudioElement = element("audio")?;
        el.set_preload("auto");
        el.set_src(&url);
        el.load();
        Ok(Box::new(Sound {
            el,
            _object: object,
        }))
    }

    fn microphone_permission(&self) -> Permission {
        let has_devices = web_sys::window().is_some_and(|w| w.navigator().media_devices().is_ok());
        if !has_devices {
            return Permission::Unsupported;
        }
        if !QUERIED.replace(true) {
            spawn_local(async {
                if let Some(p) = query_permission().await {
                    MICROPHONE.set(p);
                }
            });
        }
        MICROPHONE.get()
    }

    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>) {
        spawn_local(async move {
            let p = match grab().await {
                Ok(stream) => {
                    stop_tracks(&stream);
                    Permission::Granted
                }
                Err(e) => refused(&e),
            };
            MICROPHONE.set(p);
            done(p);
        });
    }

    fn start_recording(&self, _now: f64) -> Result<Box<dyn Recorder>, MediaError> {
        if web_sys::window().is_none_or(|w| w.navigator().media_devices().is_err()) {
            return Err(MediaError::Unsupported);
        }
        let shared = Rc::new(RefCell::new(Mic::default()));
        let task = Rc::clone(&shared);
        spawn_local(async move {
            match grab().await {
                Ok(stream) => {
                    if task.borrow().stopped {
                        stop_tracks(&stream);
                        return;
                    }
                    match open_graph(&stream, &task) {
                        Ok(graph) => {
                            MICROPHONE.set(Permission::Granted);
                            let mut mic = task.borrow_mut();
                            mic.stream = Some(stream);
                            mic.graph = Some(graph);
                        }
                        Err(e) => {
                            stop_tracks(&stream);
                            task.borrow_mut().error = Some(e);
                        }
                    }
                }
                Err(e) => {
                    let p = refused(&e);
                    MICROPHONE.set(p);
                    task.borrow_mut().error = Some(if p == Permission::Denied {
                        MediaError::Denied
                    } else {
                        MediaError::Unsupported
                    });
                }
            }
        });
        Ok(Box::new(Microphone { shared }))
    }
}

// ---- Video ----

struct Video {
    el: HtmlVideoElement,
    _object: Option<ObjectUrl>,
    tracks: RefCell<Vec<TextTrack>>,
    chosen: Option<usize>,
    /// The time and size of the frame handed over last.
    sent: Option<(f64, u32, u32)>,
}

impl VideoDecoder for Video {
    fn play(&mut self, _: f64) {
        play(&self.el);
    }

    fn pause(&mut self, _: f64) {
        let _ = self.el.pause();
    }

    fn seek(&mut self, seconds: f64, _: f64) {
        self.el.set_current_time(seconds);
        self.sent = None;
    }

    fn set_volume(&mut self, volume: f32) {
        self.el.set_volume(f64::from(volume));
    }

    fn set_muted(&mut self, muted: bool) {
        self.el.set_muted(muted);
    }

    fn poll(&mut self, _: f64) -> Poll {
        let (w, h) = (self.el.video_width(), self.el.video_height());
        let caption = self
            .chosen
            .and_then(|i| self.tracks.borrow().get(i).cloned())
            .and_then(|t| t.active_cues())
            .and_then(|cues| (cues.length() > 0).then(|| cues.get(0)).flatten())
            .and_then(|cue| cue.dyn_into::<VttCue>().ok())
            .map(|cue| cue.text())
            .filter(|t| !t.is_empty());
        Poll {
            position: self.el.current_time(),
            duration: duration_of(&self.el),
            size: (w > 0 && h > 0).then_some((w, h)),
            // Enough is loaded for the frame at the position.
            ready: self.el.ready_state() >= HtmlMediaElement::HAVE_CURRENT_DATA && w > 0,
            ended: self.el.ended(),
            error: media_error(&self.el),
            caption,
        }
    }

    fn frame(&mut self) -> Option<Frame> {
        let (w, h) = (self.el.video_width(), self.el.video_height());
        if w == 0
            || h == 0
            || self.el.ready_state() < HtmlMediaElement::HAVE_CURRENT_DATA
            || self.el.seeking()
        {
            return None;
        }
        let key = (self.el.current_time(), w, h);
        if self.sent == Some(key) {
            return None;
        }
        self.sent = Some(key);
        Some(Frame {
            width: w,
            height: h,
            pixels: Pixels::Native(Arc::new(PageFrame {
                video: OnPage(self.el.clone()),
                width: w,
                height: h,
            })),
        })
    }

    fn captions(&self) -> Vec<CaptionTrack> {
        let mut tracks = self.tracks.borrow_mut();
        tracks.clear();
        let Some(list) = self.el.text_tracks() else {
            return Vec::new();
        };
        for i in 0..list.length() {
            if let Some(t) = list.get(i) {
                let kind = Reflect::get(&t, &"kind".into())
                    .ok()
                    .and_then(|k| k.as_string())
                    .unwrap_or_default();
                if kind == "subtitles" || kind == "captions" {
                    tracks.push(t);
                }
            }
        }
        tracks
            .iter()
            .map(|t| {
                let language = t.language();
                CaptionTrack {
                    label: if t.label().is_empty() {
                        language.clone()
                    } else {
                        t.label()
                    },
                    language: (!language.is_empty()).then_some(language),
                }
            })
            .collect()
    }

    fn select_caption(&mut self, track: Option<usize>) {
        self.chosen = track;
        for (i, t) in self.tracks.borrow().iter().enumerate() {
            // Hidden tracks keep their cues active and show nothing: the program draws them.
            t.set_mode(if Some(i) == track {
                TextTrackMode::Hidden
            } else {
                TextTrackMode::Disabled
            });
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.el.pause();
        self.el.set_src("");
        self.el.load();
    }
}

/// A frame still in the video element: it is copied to the GPU when the renderer first draws it.
#[derive(Debug)]
struct PageFrame {
    video: OnPage<HtmlVideoElement>,
    width: u32,
    height: u32,
}

impl NativeTexture for PageFrame {
    fn import(
        &self,
        _: &RendererId,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<wgpu::Texture> {
        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("weft video frame"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        queue.copy_external_image_to_texture(
            &wgpu::CopyExternalImageSourceInfo {
                source: wgpu::ExternalImageSource::HTMLVideoElement(self.video.0.clone()),
                origin: wgpu::Origin2d::ZERO,
                flip_y: false,
            },
            wgpu::CopyExternalImageDestInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
                color_space: wgpu::PredefinedColorSpace::Srgb,
                premultiplied_alpha: true,
            },
            size,
        );
        Some(texture)
    }

    /// The frame drawn on a canvas and read back, for a GPU that cannot take it from the element.
    fn copy(&self) -> Option<Vec<u8>> {
        let canvas: HtmlCanvasElement = element("canvas").ok()?;
        canvas.set_width(self.width);
        canvas.set_height(self.height);
        let context = canvas
            .get_context("2d")
            .ok()??
            .dyn_into::<CanvasRenderingContext2d>()
            .ok()?;
        context
            .draw_image_with_html_video_element(&self.video.0, 0.0, 0.0)
            .ok()?;
        let pixels = context
            .get_image_data(0, 0, self.width as i32, self.height as i32)
            .ok()?
            .data()
            .0;
        let mut bgra = pixels;
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        Some(bgra)
    }
}

// ---- Sound ----

struct Sound {
    el: HtmlAudioElement,
    _object: Option<ObjectUrl>,
}

impl AudioPlayer for Sound {
    fn play(&mut self, _: f64) {
        if self.el.ended() {
            self.el.set_current_time(0.0);
        }
        play(&self.el);
    }

    fn pause(&mut self, _: f64) {
        let _ = self.el.pause();
    }

    fn stop(&mut self) {
        let _ = self.el.pause();
        self.el.set_current_time(0.0);
    }

    fn set_volume(&mut self, volume: f32) {
        self.el.set_volume(f64::from(volume));
    }

    fn set_looping(&mut self, looping: bool) {
        self.el.set_loop(looping);
    }

    fn poll(&mut self, _: f64) -> AudioPoll {
        AudioPoll {
            position: self.el.current_time(),
            duration: duration_of(&self.el),
            playing: !self.el.paused() && !self.el.ended(),
            error: media_error(&self.el),
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        let _ = self.el.pause();
        self.el.set_src("");
    }
}

// ---- Microphone ----

/// `getUserMedia` for the microphone.
async fn grab() -> Result<MediaStream, JsValue> {
    let devices = web_sys::window()
        .ok_or(JsValue::NULL)?
        .navigator()
        .media_devices()?;
    let constraints = MediaStreamConstraints::new();
    constraints.set_audio(&JsValue::TRUE);
    let promise = devices.get_user_media_with_constraints(&constraints)?;
    JsFuture::from(promise).await?.dyn_into::<MediaStream>()
}

fn stop_tracks(stream: &MediaStream) {
    for t in stream.get_tracks().iter() {
        if let Ok(track) = t.dyn_into::<web_sys::MediaStreamTrack>() {
            track.stop();
        }
    }
}

/// What a refused `getUserMedia` means: no device is not a no from the person.
fn refused(e: &JsValue) -> Permission {
    match e
        .dyn_ref::<DomException>()
        .map(DomException::name)
        .as_deref()
    {
        Some("NotFoundError") | Some("OverconstrainedError") => Permission::Unsupported,
        _ => Permission::Denied,
    }
}

/// What the Permissions API says of the microphone, when the browser has it.
async fn query_permission() -> Option<Permission> {
    let navigator = web_sys::window()?.navigator();
    let permissions = Reflect::get(&navigator, &"permissions".into()).ok()?;
    let query = Reflect::get(&permissions, &"query".into())
        .ok()?
        .dyn_into::<Function>()
        .ok()?;
    let descriptor = Object::new();
    Reflect::set(&descriptor, &"name".into(), &"microphone".into()).ok()?;
    let promise = query.call1(&permissions, &descriptor).ok()?;
    let status = JsFuture::from(promise.dyn_into::<js_sys::Promise>().ok()?)
        .await
        .ok()?;
    match Reflect::get(&status, &"state".into())
        .ok()?
        .as_string()?
        .as_str()
    {
        "granted" => Some(Permission::Granted),
        "denied" => Some(Permission::Denied),
        _ => None,
    }
}

#[derive(Default)]
struct Mic {
    samples: Vec<i16>,
    rate: u32,
    level: f32,
    stopped: bool,
    error: Option<MediaError>,
    stream: Option<MediaStream>,
    graph: Option<Graph>,
}

/// The audio graph that reads the microphone: its source, the node that hands over the samples,
/// and the function the node calls.
struct Graph {
    context: AudioContext,
    source: web_sys::MediaStreamAudioSourceNode,
    node: ScriptProcessorNode,
    _closure: Closure<dyn FnMut(AudioProcessingEvent)>,
}

fn open_graph(stream: &MediaStream, shared: &Rc<RefCell<Mic>>) -> Result<Graph, MediaError> {
    let context = AudioContext::new().map_err(failed)?;
    let _ = context.resume();
    let source = context.create_media_stream_source(stream).map_err(failed)?;
    let node = context
        .create_script_processor_with_buffer_size_and_number_of_input_channels_and_number_of_output_channels(2048, 1, 1)
        .map_err(failed)?;
    shared.borrow_mut().rate = context.sample_rate() as u32;
    let sink = Rc::clone(shared);
    let closure =
        Closure::<dyn FnMut(AudioProcessingEvent)>::new(move |ev: AudioProcessingEvent| {
            let Ok(buffer) = ev.input_buffer() else {
                return;
            };
            let Ok(channel) = buffer.get_channel_data(0) else {
                return;
            };
            let mut mic = sink.borrow_mut();
            if mic.stopped {
                return;
            }
            mic.level = level_of(&channel);
            mic.samples.extend(
                channel
                    .iter()
                    .map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16),
            );
        });
    node.set_onaudioprocess(Some(closure.as_ref().unchecked_ref()));
    source.connect_with_audio_node(&node).map_err(failed)?;
    // The node only runs while it leads somewhere; what it writes out is silence.
    node.connect_with_audio_node(&context.destination())
        .map_err(failed)?;
    Ok(Graph {
        context,
        source,
        node,
        _closure: closure,
    })
}

struct Microphone {
    shared: Rc<RefCell<Mic>>,
}

impl Recorder for Microphone {
    fn level(&mut self, _: f64) -> f32 {
        self.shared.borrow().level
    }

    fn elapsed(&mut self, _: f64) -> f64 {
        let mic = self.shared.borrow();
        if mic.rate == 0 {
            0.0
        } else {
            mic.samples.len() as f64 / f64::from(mic.rate)
        }
    }

    fn finish(self: Box<Self>, _: f64) -> Result<Recording, MediaError> {
        let mut mic = self.shared.borrow_mut();
        mic.stopped = true;
        if let Some(graph) = mic.graph.take() {
            graph.node.set_onaudioprocess(None);
            let _ = graph.source.disconnect();
            let _ = graph.node.disconnect();
            let _ = graph.context.close();
        }
        if let Some(stream) = mic.stream.take() {
            stop_tracks(&stream);
        }
        if let Some(e) = mic.error.take() {
            return Err(e);
        }
        if mic.samples.is_empty() {
            return Err(MediaError::Failed("nothing was recorded".to_string()));
        }
        let duration = mic.samples.len() as f64 / f64::from(mic.rate.max(1));
        Ok(Recording {
            data: wav_16(mic.rate, &mic.samples),
            extension: "wav".to_string(),
            duration,
        })
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        // A recording thrown away: the stream is let go, so the page stops showing that it listens.
        let mut mic = self.shared.borrow_mut();
        mic.stopped = true;
        if let Some(stream) = mic.stream.take() {
            stop_tracks(&stream);
        }
        if let Some(graph) = mic.graph.take() {
            let _ = graph.context.close();
        }
    }
}
