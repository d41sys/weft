//! macOS: AVFoundation.
//!
//! A video is an `AVPlayer` with an `AVPlayerItemVideoOutput` that has the player's frames made as
//! BGRA pixel buffers on IOSurfaces. A frame is not copied: the buffer is wrapped in a Metal
//! texture by a `CVMetalTextureCache` when the renderer first draws it ([`Surface`]), and the
//! texture holds the buffer until the GPU is done with it. A sound is an `AVAudioPlayer`, prepared
//! when it is opened so that starting it has no wait. The microphone is an `AVAudioRecorder` with
//! metering, asked for through `AVCaptureDevice`.
//!
//! The framework crates here are the 0.3 generation, built on objc2 0.6 (`objc6`), as wgpu's Metal
//! back end is: the texture is handed to it as the type it uses. The rest of the platform is
//! still on objc2 0.5.

use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use block6::RcBlock;
use dispatch2::DispatchQueue;
use foundation6::{
    NSArray, NSAttributedString, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSString,
    NSURL,
};
use metal6::{MTLDevice, MTLPixelFormat, MTLTextureType};
use objc2_av_foundation::{
    AVAsset, AVAuthorizationStatus, AVCaptureDevice,
    AVMediaCharacteristicContainsOnlyForcedSubtitles, AVMediaCharacteristicLegible,
    AVMediaSelectionGroup, AVMediaSelectionOption, AVMediaTypeAudio, AVPlayer,
    AVPlayerActionAtItemEnd, AVPlayerItem, AVPlayerItemLegibleOutput,
    AVPlayerItemLegibleOutputPushDelegate, AVPlayerItemOutputPushDelegate, AVPlayerItemStatus,
    AVPlayerItemVideoOutput,
};
use objc2_avf_audio::{AVAudioPlayer, AVAudioRecorder};
use objc2_core_media::CMTime;
use objc2_core_video::{
    CVMetalTexture, CVMetalTextureCache, CVMetalTextureGetTexture, CVPixelBuffer,
    CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight,
    CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferUnlockBaseAddress, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferMetalCompatibilityKey, kCVPixelBufferPixelFormatTypeKey,
    kCVPixelFormatType_32BGRA,
};
use objc6::rc::Retained;
use objc6::runtime::{AnyObject, Bool, ProtocolObject};
use objc6::{AllocAnyThread, DefinedClass, MainThreadMarker, define_class};
use weft_gfx::NativeTexture;

use super::{
    AudioPlayer, AudioPoll, Backend, CaptionTrack, Frame, MediaError, Permission, Pixels, Poll,
    Recorder, Recording, Source, VideoDecoder,
};

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}

static FILES: AtomicU64 = AtomicU64::new(0);

/// A file the bytes of a source were written to, so that the system can open them; removed
/// when the player that read it is dropped.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The URL to open for `source`, and the file to remove afterwards when it was made for it.
fn locate(source: &Source) -> Result<(Retained<NSURL>, Option<TempFile>), MediaError> {
    match source {
        Source::File(p) => {
            if !p.exists() {
                return Err(MediaError::NotFound);
            }
            let s = NSString::from_str(&p.to_string_lossy());
            Ok((NSURL::fileURLWithPath(&s), None))
        }
        Source::Url(u) => NSURL::URLWithString(&NSString::from_str(u))
            .map(|url| (url, None))
            .ok_or_else(|| MediaError::Failed(format!("{u} is not an address"))),
        Source::Bytes(bytes, ext) => {
            if bytes.is_empty() {
                return Err(MediaError::Failed("no bytes".into()));
            }
            let name = format!(
                "weft-media-{}-{}.{}",
                std::process::id(),
                FILES.fetch_add(1, Ordering::Relaxed),
                if ext.is_empty() { "bin" } else { ext.as_str() }
            );
            let path = std::env::temp_dir().join(name);
            std::fs::write(&path, bytes).map_err(|e| MediaError::Failed(e.to_string()))?;
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
            Ok((url, Some(TempFile(path))))
        }
    }
}

/// AVFoundation's players are made on the thread that draws; where a caller has no main thread
/// (a test) the marker is taken all the same: a player is used from the thread that made it only.
fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().unwrap_or_else(|| unsafe { MainThreadMarker::new_unchecked() })
}

fn seconds(t: CMTime) -> Option<f64> {
    // Valid, and not indefinite or infinite: flags bit 0 is "valid", bits 2 and 3 the two infinities.
    let valid = t.flags.0 & 1 != 0;
    let infinite = t.flags.0 & (4 | 8 | 16) != 0;
    (valid && !infinite && t.timescale != 0).then(|| unsafe { t.seconds() })
}

fn at(seconds: f64) -> CMTime {
    unsafe { CMTime::with_seconds(seconds, 600) }
}

// ---- Frames ----

/// A frame of a video: the pixel buffer the decoder wrote on an IOSurface.
struct Surface {
    buffer: Retained<CVPixelBuffer>,
}

// A pixel buffer is a reference counted object that its owner may hand to any thread; nothing
// here mutates it.
unsafe impl Send for Surface {}
unsafe impl Sync for Surface {}

impl std::fmt::Debug for Surface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Surface")
    }
}

/// What is kept until the GPU is done with a texture made from a surface.
struct Held(#[allow(dead_code)] Retained<CVMetalTexture>);
unsafe impl Send for Held {}
unsafe impl Sync for Held {}

struct Cache(Retained<CVMetalTextureCache>);
unsafe impl Send for Cache {}

/// The texture cache of the Metal device that last imported a frame.
static CACHE: Mutex<Option<(usize, Cache)>> = Mutex::new(None);

impl NativeTexture for Surface {
    fn import(&self, device: &wgpu::Device, _queue: &wgpu::Queue) -> Option<wgpu::Texture> {
        use wgpu::hal::api::Metal;
        let hal = unsafe { device.as_hal::<Metal>() }?;
        let raw: &ProtocolObject<dyn MTLDevice> = hal.raw_device();
        let key = raw as *const _ as *const c_void as usize;
        let (w, h) = (
            CVPixelBufferGetWidth(&self.buffer),
            CVPixelBufferGetHeight(&self.buffer),
        );
        let texture = {
            let mut slot = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
            if slot.as_ref().is_none_or(|(k, _)| *k != key) {
                let mut out: *mut CVMetalTextureCache = std::ptr::null_mut();
                let rc = unsafe {
                    CVMetalTextureCache::create(
                        None,
                        None,
                        raw,
                        None,
                        NonNull::new(&mut out).expect("a local"),
                    )
                };
                let cache = NonNull::new(out).filter(|_| rc == 0)?;
                *slot = Some((key, Cache(unsafe { Retained::from_raw(cache.as_ptr())? })));
            }
            let (_, cache) = slot.as_ref()?;
            let mut out: *mut CVMetalTexture = std::ptr::null_mut();
            let rc = unsafe {
                CVMetalTextureCache::create_texture_from_image(
                    None,
                    &cache.0,
                    &self.buffer,
                    None,
                    MTLPixelFormat::BGRA8Unorm,
                    w,
                    h,
                    0,
                    NonNull::new(&mut out).expect("a local"),
                )
            };
            if rc != 0 {
                return None;
            }
            unsafe { Retained::from_raw(out)? }
        };
        let mtl = CVMetalTextureGetTexture(&texture)?;
        let held = Held(texture);
        let extent = wgpu::hal::CopyExtent {
            width: w as u32,
            height: h as u32,
            depth: 1,
        };
        let hal_texture = unsafe {
            wgpu::hal::metal::Device::texture_from_raw(
                mtl,
                wgpu::TextureFormat::Bgra8Unorm,
                MTLTextureType::Type2D,
                1,
                1,
                extent,
                Some(Box::new(move || drop(held))),
            )
        };
        let desc = wgpu::TextureDescriptor {
            label: Some("weft video frame"),
            size: wgpu::Extent3d {
                width: w as u32,
                height: h as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        Some(unsafe {
            device.create_texture_from_hal::<Metal>(hal_texture, &desc, wgpu::TextureUses::RESOURCE)
        })
    }

    fn copy(&self) -> Option<Vec<u8>> {
        let b = &self.buffer;
        let (w, h) = (CVPixelBufferGetWidth(b), CVPixelBufferGetHeight(b));
        let flags = CVPixelBufferLockFlags::ReadOnly;
        if unsafe { CVPixelBufferLockBaseAddress(b, flags) } != 0 {
            return None;
        }
        let base = CVPixelBufferGetBaseAddress(b) as *const u8;
        let stride = CVPixelBufferGetBytesPerRow(b);
        let mut out = Vec::with_capacity(w * h * 4);
        if !base.is_null() {
            for y in 0..h {
                // SAFETY: the buffer is locked, and a row of it is `w * 4` bytes at `y * stride`.
                out.extend_from_slice(unsafe {
                    std::slice::from_raw_parts(base.add(y * stride), w * 4)
                });
            }
        }
        unsafe { CVPixelBufferUnlockBaseAddress(b, flags) };
        (out.len() == w * h * 4).then_some(out)
    }
}

// ---- Captions ----

define_class!(
    /// Takes the words of the caption the player shows.
    #[unsafe(super(NSObject))]
    #[thread_kind = AllocAnyThread]
    #[name = "WeftCaptionSink"]
    #[ivars = Arc<Mutex<Option<String>>>]
    struct CaptionSink;

    unsafe impl NSObjectProtocol for CaptionSink {}

    unsafe impl AVPlayerItemOutputPushDelegate for CaptionSink {}

    unsafe impl AVPlayerItemLegibleOutputPushDelegate for CaptionSink {
        #[unsafe(method(legibleOutput:didOutputAttributedStrings:nativeSampleBuffers:forItemTime:))]
        fn legible(
            &self,
            _output: &AVPlayerItemLegibleOutput,
            strings: &NSArray<NSAttributedString>,
            _native: &NSArray,
            _time: CMTime,
        ) {
            let mut text = String::new();
            for s in strings.iter() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&s.string().to_string());
            }
            *self.ivars().lock().unwrap_or_else(PoisonError::into_inner) =
                (!text.is_empty()).then_some(text);
        }
    }
);

// ---- Video ----

struct Video {
    player: Retained<AVPlayer>,
    item: Retained<AVPlayerItem>,
    output: Retained<AVPlayerItemVideoOutput>,
    group: Option<Retained<AVMediaSelectionGroup>>,
    options: Vec<Retained<AVMediaSelectionOption>>,
    legible: Option<Retained<AVPlayerItemLegibleOutput>>,
    sink: Retained<CaptionSink>,
    caption: Arc<Mutex<Option<String>>>,
    playing: bool,
    ended: bool,
    /// A seek asks for the frame at the new place even when the player is paused.
    seeked: bool,
    sized: Option<(u32, u32)>,
    options_read: bool,
    _file: Option<TempFile>,
}

impl Video {
    fn open(source: &Source) -> Result<Video, MediaError> {
        let mtm = main_thread();
        let (url, file) = locate(source)?;
        unsafe {
            let item = AVPlayerItem::playerItemWithURL(&url, mtm);
            let player = AVPlayer::playerWithPlayerItem(Some(&item), mtm);
            player.setActionAtItemEnd(AVPlayerActionAtItemEnd::Pause);
            // Frames on IOSurfaces a Metal texture can be made of.
            let format = NSNumber::new_u32(kCVPixelFormatType_32BGRA);
            let yes = NSNumber::new_bool(true);
            let empty = NSDictionary::<NSString, AnyObject>::new();
            let key = |k: &objc2_core_foundation::CFString| -> &NSString {
                &*(k as *const objc2_core_foundation::CFString as *const NSString)
            };
            let attrs = NSDictionary::<NSString, AnyObject>::from_retained_objects(
                &[
                    key(kCVPixelBufferPixelFormatTypeKey),
                    key(kCVPixelBufferMetalCompatibilityKey),
                    key(kCVPixelBufferIOSurfacePropertiesKey),
                ],
                &[
                    Retained::cast_unchecked::<AnyObject>(format),
                    Retained::cast_unchecked::<AnyObject>(yes),
                    Retained::cast_unchecked::<AnyObject>(empty),
                ],
            );
            let output = AVPlayerItemVideoOutput::initWithPixelBufferAttributes(
                AVPlayerItemVideoOutput::alloc(),
                Some(&attrs),
            );
            item.addOutput(&output);
            let caption = Arc::new(Mutex::new(None));
            let sink = CaptionSink::alloc().set_ivars(Arc::clone(&caption));
            let sink: Retained<CaptionSink> = objc6::msg_send![super(sink), init];
            Ok(Video {
                player,
                item,
                output,
                group: None,
                options: Vec::new(),
                legible: None,
                sink,
                caption,
                playing: false,
                ended: false,
                seeked: true,
                sized: None,
                options_read: false,
                _file: file,
            })
        }
    }

    fn ready(&self) -> bool {
        unsafe { self.item.status() == AVPlayerItemStatus::ReadyToPlay }
    }

    /// Finds the caption tracks once the file is loaded.
    #[allow(deprecated)]
    fn read_options(&mut self) {
        if self.options_read || !self.ready() {
            return;
        }
        self.options_read = true;
        unsafe {
            let asset: Retained<AVAsset> = self.item.asset();
            let Some(legible) = AVMediaCharacteristicLegible else {
                return;
            };
            if let Some(group) = asset.mediaSelectionGroupForMediaCharacteristic(legible) {
                // The system adds a variant of each track that shows only the lines meant for
                // foreign speech; a person chooses among the whole tracks.
                self.options = group
                    .options()
                    .iter()
                    .filter(|o| {
                        !AVMediaCharacteristicContainsOnlyForcedSubtitles
                            .is_some_and(|c| o.hasMediaCharacteristic(c))
                    })
                    .collect();
                self.group = Some(group);
            }
        }
    }
}

impl VideoDecoder for Video {
    fn play(&mut self, _: f64) {
        unsafe {
            if self.ended {
                self.player
                    .seekToTime_toleranceBefore_toleranceAfter(at(0.0), at(0.0), at(0.0));
                self.ended = false;
                self.seeked = true;
            }
            self.playing = true;
            self.player.play();
        }
    }

    fn pause(&mut self, _: f64) {
        self.playing = false;
        unsafe { self.player.pause() };
    }

    fn seek(&mut self, to: f64, _: f64) {
        self.ended = false;
        self.seeked = true;
        unsafe {
            self.player.seekToTime_toleranceBefore_toleranceAfter(
                at(to.max(0.0)),
                at(0.0),
                at(0.0),
            );
        }
    }

    fn set_volume(&mut self, volume: f32) {
        unsafe { self.player.setVolume(volume.clamp(0.0, 1.0)) };
    }

    fn set_muted(&mut self, muted: bool) {
        unsafe { self.player.setMuted(muted) };
    }

    fn poll(&mut self, _: f64) -> Poll {
        self.read_options();
        unsafe {
            let status = self.item.status();
            let error = (status == AVPlayerItemStatus::Failed).then(|| {
                self.item.error().map_or_else(
                    || "the video cannot be played".into(),
                    |e| e.localizedDescription().to_string(),
                )
            });
            let duration = seconds(self.item.duration());
            let position = seconds(self.player.currentTime()).unwrap_or(0.0).max(0.0);
            let size = self.item.presentationSize();
            if size.width > 0.0 && size.height > 0.0 {
                self.sized = Some((size.width.round() as u32, size.height.round() as u32));
            }
            if self.playing
                && self.ready()
                && self.player.rate() == 0.0
                && duration.is_some_and(|d| position >= d - 0.05)
            {
                self.playing = false;
                self.ended = true;
            }
            let caption = self
                .caption
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            Poll {
                position: match (self.ended, duration) {
                    (true, Some(d)) => d,
                    _ => position,
                },
                duration,
                size: self.sized,
                ready: status == AVPlayerItemStatus::ReadyToPlay,
                ended: self.ended,
                error,
                caption,
            }
        }
    }

    fn frame(&mut self) -> Option<Frame> {
        unsafe {
            if !self.ready() {
                return None;
            }
            let t = if self.playing && self.player.rate() != 0.0 {
                self.output.itemTimeForHostTime(CACurrentMediaTime())
            } else {
                self.player.currentTime()
            };
            if !self.output.hasNewPixelBufferForItemTime(t) {
                self.seeked = false;
                return None;
            }
            let buffer = self
                .output
                .copyPixelBufferForItemTime_itemTimeForDisplay(t, std::ptr::null_mut())?;
            self.seeked = false;
            let (width, height) = (
                CVPixelBufferGetWidth(&buffer) as u32,
                CVPixelBufferGetHeight(&buffer) as u32,
            );
            Some(Frame {
                width,
                height,
                pixels: Pixels::Native(Arc::new(Surface { buffer })),
            })
        }
    }

    fn captions(&self) -> Vec<CaptionTrack> {
        self.options
            .iter()
            .map(|o| unsafe {
                CaptionTrack {
                    label: o.displayName().to_string(),
                    language: o.extendedLanguageTag().map(|t| t.to_string()),
                }
            })
            .collect()
    }

    fn select_caption(&mut self, track: Option<usize>) {
        let Some(group) = &self.group else { return };
        unsafe {
            *self.caption.lock().unwrap_or_else(PoisonError::into_inner) = None;
            match track.and_then(|i| self.options.get(i)) {
                Some(option) => {
                    self.item
                        .selectMediaOption_inMediaSelectionGroup(Some(option), group);
                    if self.legible.is_none() {
                        let out = AVPlayerItemLegibleOutput::new();
                        let delegate = ProtocolObject::from_ref(&*self.sink);
                        out.setDelegate_queue(
                            Some(delegate),
                            Some(&DispatchQueue::new("weft.captions", None)),
                        );
                        self.item.addOutput(&out);
                        self.legible = Some(out);
                    }
                }
                None => self
                    .item
                    .selectMediaOption_inMediaSelectionGroup(None, group),
            }
        }
    }
}

// ---- Audio ----

struct Sound {
    player: Retained<AVAudioPlayer>,
    _file: Option<TempFile>,
}

impl AudioPlayer for Sound {
    fn play(&mut self, _: f64) {
        unsafe {
            // A sound played again while it sounds starts over, as a button's click does.
            if self.player.isPlaying() {
                self.player.setCurrentTime(0.0);
            }
            self.player.play();
        }
    }

    fn pause(&mut self, _: f64) {
        unsafe { self.player.pause() };
    }

    fn stop(&mut self) {
        unsafe {
            self.player.stop();
            self.player.setCurrentTime(0.0);
            self.player.prepareToPlay();
        }
    }

    fn set_volume(&mut self, volume: f32) {
        unsafe { self.player.setVolume(volume.clamp(0.0, 1.0)) };
    }

    fn set_looping(&mut self, looping: bool) {
        unsafe { self.player.setNumberOfLoops(if looping { -1 } else { 0 }) };
    }

    fn poll(&mut self, _: f64) -> AudioPoll {
        unsafe {
            AudioPoll {
                position: self.player.currentTime(),
                duration: Some(self.player.duration()),
                playing: self.player.isPlaying(),
                error: None,
            }
        }
    }
}

// ---- The microphone ----

struct Mic {
    recorder: Retained<AVAudioRecorder>,
    path: PathBuf,
}

impl Drop for Mic {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The range of decibels a meter shows: quieter than this is no level.
const FLOOR_DB: f32 = -60.0;

impl Recorder for Mic {
    fn level(&mut self, _: f64) -> f32 {
        let db = unsafe {
            self.recorder.updateMeters();
            self.recorder.peakPowerForChannel(0)
        };
        ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
    }

    fn elapsed(&mut self, _: f64) -> f64 {
        unsafe { self.recorder.currentTime() }
    }

    fn finish(self: Box<Self>, _: f64) -> Result<Recording, MediaError> {
        let duration = unsafe { self.recorder.currentTime() };
        unsafe { self.recorder.stop() };
        let data = std::fs::read(&self.path).map_err(|e| MediaError::Failed(e.to_string()))?;
        Ok(Recording {
            data,
            extension: "m4a".into(),
            duration,
        })
    }
}

fn permission_of(status: AVAuthorizationStatus) -> Permission {
    if status == AVAuthorizationStatus::Authorized {
        Permission::Granted
    } else if status == AVAuthorizationStatus::NotDetermined {
        Permission::Undetermined
    } else {
        Permission::Denied
    }
}

/// A program in an app bundle that does not say why it wants the microphone is stopped by the
/// system when it asks, so it does not ask; a bare executable is the terminal's to answer for.
fn may_ask() -> bool {
    use objc2_foundation::{NSBundle, NSString as OldString};
    let bundle = NSBundle::mainBundle();
    let Some(info) = bundle.infoDictionary() else {
        return true;
    };
    let bundled = unsafe { bundle.bundleIdentifier() }.is_some();
    !bundled
        || unsafe { info.objectForKey(&OldString::from_str("NSMicrophoneUsageDescription")) }
            .is_some()
}

pub(super) struct Mac;

impl Backend for Mac {
    fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
        Video::open(source).map(|v| Box::new(v) as Box<dyn VideoDecoder>)
    }

    fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
        let (url, file) = locate(source)?;
        unsafe {
            let hint = source.extension().map(|e| NSString::from_str(&e));
            let player = AVAudioPlayer::initWithContentsOfURL_fileTypeHint_error(
                AVAudioPlayer::alloc(),
                &url,
                hint.as_deref(),
            )
            .map_err(|e| MediaError::Failed(e.localizedDescription().to_string()))?;
            player.prepareToPlay();
            Ok(Box::new(Sound {
                player,
                _file: file,
            }))
        }
    }

    fn microphone_permission(&self) -> Permission {
        if !may_ask() {
            return Permission::Unsupported;
        }
        unsafe {
            match AVMediaTypeAudio {
                Some(t) => permission_of(AVCaptureDevice::authorizationStatusForMediaType(t)),
                None => Permission::Unsupported,
            }
        }
    }

    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>) {
        let now = self.microphone_permission();
        if now != Permission::Undetermined {
            done(now);
            return;
        }
        let done = Mutex::new(Some(done));
        let block = RcBlock::new(move |granted: Bool| {
            if let Some(done) = done.lock().unwrap_or_else(PoisonError::into_inner).take() {
                done(if granted.as_bool() {
                    Permission::Granted
                } else {
                    Permission::Denied
                });
            }
        });
        unsafe {
            if let Some(t) = AVMediaTypeAudio {
                AVCaptureDevice::requestAccessForMediaType_completionHandler(t, &block);
            }
        }
    }

    fn start_recording(&self, _: f64) -> Result<Box<dyn Recorder>, MediaError> {
        match self.microphone_permission() {
            Permission::Granted => {}
            Permission::Unsupported => return Err(MediaError::Unsupported),
            _ => return Err(MediaError::Denied),
        }
        let path = std::env::temp_dir().join(format!(
            "weft-media-{}-{}.m4a",
            std::process::id(),
            FILES.fetch_add(1, Ordering::Relaxed)
        ));
        unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
            let num = |n: Retained<NSNumber>| Retained::cast_unchecked::<AnyObject>(n);
            // 'aac ', 44.1 kHz, one channel.
            let settings = NSDictionary::<NSString, AnyObject>::from_retained_objects(
                &[
                    &*NSString::from_str("AVFormatIDKey"),
                    &*NSString::from_str("AVSampleRateKey"),
                    &*NSString::from_str("AVNumberOfChannelsKey"),
                ],
                &[
                    num(NSNumber::new_u32(0x6161_6320)),
                    num(NSNumber::new_f64(44100.0)),
                    num(NSNumber::new_i32(1)),
                ],
            );
            let recorder = AVAudioRecorder::initWithURL_settings_error(
                AVAudioRecorder::alloc(),
                &url,
                &settings,
            )
            .map_err(|e| MediaError::Failed(e.localizedDescription().to_string()))?;
            recorder.setMeteringEnabled(true);
            if !recorder.prepareToRecord() || !recorder.record() {
                return Err(MediaError::Failed("the microphone cannot be opened".into()));
            }
            Ok(Box::new(Mic { recorder, path }))
        }
    }
}
