//! Windows: Media Foundation.
//!
//! A video or a sound is an `IMFMediaEngine`, the engine behind the web's media elements: it
//! decodes and plays with its own clock. A video engine runs in frame-server mode on a Direct3D
//! 11 device: each frame is transferred into a texture of that device, copied to a staging
//! texture and read into memory (the frame reaches the renderer's GPU through a copy; it does not
//! stay on the decoder's surface). The microphone is WASAPI's capture of the default device,
//! drained as PCM when the program asks for the level and kept as a WAV.
//!
//! The engine reads no caption track of a file, so a video has only the tracks a program gives
//! it (`Video::captions`).

use std::path::PathBuf;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Foundation::{E_ACCESSDENIED, HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D10::ID3D10Multithread;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_CPU_ACCESS_READ,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
    D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eConsole,
};
use windows::Win32::Media::MediaFoundation::{
    CLSID_MFMediaEngineClassFactory, IMFAttributes, IMFDXGIDeviceManager, IMFMediaEngine,
    IMFMediaEngineClassFactory, IMFMediaEngineNotify, IMFMediaEngineNotify_Impl,
    MF_MEDIA_ENGINE_AUDIOONLY, MF_MEDIA_ENGINE_CALLBACK, MF_MEDIA_ENGINE_DXGI_MANAGER,
    MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, MF_VERSION, MFCreateAttributes, MFCreateDXGIDeviceManager,
    MFSTARTUP_FULL, MFStartup,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::core::{BSTR, Interface, implement};

use super::{
    AudioPlayer, AudioPoll, Backend, CaptionTrack, Frame, MediaError, Permission, Pixels, Poll,
    Recorder, Recording, Source, VideoDecoder, level_of, wav_16,
};

pub(super) struct Windows;

static FILES: AtomicU64 = AtomicU64::new(0);

const TEMP_ATTEMPTS: usize = 16;

/// A file the bytes of a source were written to, so that the engine can open them; removed when
/// the player that read it is dropped.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn random_token() -> u128 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};

    let seq = FILES.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u32(pid);
    h1.write_u64(seq);
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(seq.wrapping_add(1));
    h2.write_u32(pid);
    (u128::from(h1.finish()) << 64) | u128::from(h2.finish())
}

fn sanitize_extension(ext: &str) -> String {
    let trimmed = ext.trim_start_matches('.');
    if trimmed.is_empty()
        || trimmed.len() > 16
        || !trimmed.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return "bin".to_string();
    }
    trimmed.to_ascii_lowercase()
}

fn validate_url(u: &str) -> Result<(), MediaError> {
    let has_http_scheme = u
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        || u.get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"));
    if !has_http_scheme || u.bytes().any(|b| b.is_ascii_control()) {
        return Err(MediaError::Failed(
            "only http:// and https:// URLs are allowed".into(),
        ));
    }
    Ok(())
}

fn create_temp_file(bytes: &[u8], ext: &str) -> Result<TempFile, MediaError> {
    use std::io::Write;
    let base = std::env::temp_dir();
    for _ in 0..TEMP_ATTEMPTS {
        let path = base.join(format!("weft-media-{:032x}.{ext}", random_token()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                let temp = TempFile(path);
                file.write_all(bytes)
                    .map_err(|e| MediaError::Failed(e.to_string()))?;
                return Ok(temp);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(MediaError::Failed(e.to_string())),
        }
    }
    Err(MediaError::Failed(
        "could not allocate temporary media file".into(),
    ))
}

fn sanitize_volume(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_seek(seconds: f64) -> f64 {
    if seconds.is_finite() {
        seconds.max(0.0)
    } else {
        0.0
    }
}

fn sanitize_level(level: f32) -> f32 {
    if level.is_finite() {
        level.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Validates D3D11 video frame dimensions fit in positive `i32` coordinates for `RECT`.
fn checked_frame_dims(size: (u32, u32)) -> Option<(i32, i32)> {
    if size.0 == 0 || size.1 == 0 {
        return None;
    }
    Some((i32::try_from(size.0).ok()?, i32::try_from(size.1).ok()?))
}

/// Validates BGRA mapped-texture readback geometry and returns `(row_bytes, total_bytes)`.
fn checked_readback_layout(w: usize, h: usize, pitch: usize) -> Option<(usize, usize)> {
    if w == 0 || h == 0 {
        return None;
    }
    let row = w.checked_mul(4)?;
    if pitch < row {
        return None;
    }
    let total = row.checked_mul(h)?;
    let span = (h - 1).checked_mul(pitch)?.checked_add(row)?;
    if span > isize::MAX as usize {
        return None;
    }
    Some((row, total))
}

/// Downmixes interleaved native-endian PCM bytes (`f32` when `float`, `i16` otherwise)
/// into mono `f32` samples without requiring sample alignment on `bytes`.
fn downmix_pcm_bytes(bytes: &[u8], channels: usize, float: bool, out: &mut Vec<f32>) {
    if channels == 0 {
        return;
    }
    if float {
        let Some(frame_bytes) = channels.checked_mul(4) else {
            return;
        };
        let denom = channels as f32;
        out.extend(bytes.chunks_exact(frame_bytes).map(|frame| {
            let sum: f32 = frame
                .chunks_exact(4)
                .map(|b| {
                    let s = f32::from_ne_bytes([b[0], b[1], b[2], b[3]]);
                    if s.is_finite() { s } else { 0.0 }
                })
                .sum();
            sum / denom
        }));
    } else {
        let Some(frame_bytes) = channels.checked_mul(2) else {
            return;
        };
        let denom = channels as f32 * f32::from(i16::MAX);
        out.extend(bytes.chunks_exact(frame_bytes).map(|frame| {
            let sum: f32 = frame
                .chunks_exact(2)
                .map(|b| f32::from(i16::from_ne_bytes([b[0], b[1]])))
                .sum();
            sum / denom
        }));
    }
}

fn failed(e: windows::core::Error) -> MediaError {
    MediaError::Failed(e.message())
}

/// The location the engine is to open, and the file to remove afterwards when it was made for it.
fn locate(source: &Source) -> Result<(String, Option<TempFile>), MediaError> {
    match source {
        Source::File(p) => {
            if !p.exists() {
                return Err(MediaError::NotFound);
            }
            Ok((p.to_string_lossy().into_owned(), None))
        }
        Source::Url(u) => {
            validate_url(u)?;
            Ok((u.clone(), None))
        }
        Source::Bytes(bytes, ext) => {
            if bytes.is_empty() {
                return Err(MediaError::Failed("no bytes".into()));
            }
            let ext = sanitize_extension(ext);
            let temp = create_temp_file(bytes, &ext)?;
            let location = temp.0.to_string_lossy().into_owned();
            Ok((location, Some(temp)))
        }
    }
}

fn startup() -> Result<(), MediaError> {
    static STARTED: LazyLock<Result<(), String>> = LazyLock::new(|| {
        // SAFETY: plain calls into the system; COM may already be set up on this thread, in
        // which case the answer is a harmless one.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)
        }
        .map_err(|e| e.message())
    });
    STARTED.clone().map_err(MediaError::Failed)
}

/// The engine tells what happens to it with events; the program reads its state when it polls, so
/// the events are not kept.
#[implement(IMFMediaEngineNotify)]
struct Notify;

impl IMFMediaEngineNotify_Impl for Notify_Impl {
    fn EventNotify(&self, _event: u32, _param1: usize, _param2: u32) -> windows::core::Result<()> {
        Ok(())
    }
}

/// The Direct3D 11 device the engines of video write their frames on.
struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    manager: IMFDXGIDeviceManager,
}

fn gpu() -> Result<Gpu, MediaError> {
    // SAFETY: calls into the system with out parameters that live through each call.
    unsafe {
        let mut device = None;
        let mut context = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(failed)?;
        let (device, context) = device.zip(context).ok_or(MediaError::Unsupported)?;
        // The engine uses the device from its own threads.
        if let Ok(guard) = device.cast::<ID3D10Multithread>() {
            let _ = guard.SetMultithreadProtected(true);
        }
        let mut token = 0u32;
        let mut manager = None;
        MFCreateDXGIDeviceManager(&mut token, &mut manager).map_err(failed)?;
        let manager = manager.ok_or(MediaError::Unsupported)?;
        manager.ResetDevice(&device, token).map_err(failed)?;
        Ok(Gpu {
            device,
            context,
            manager,
        })
    }
}

fn engine(source: &str, gpu: Option<&Gpu>) -> Result<IMFMediaEngine, MediaError> {
    startup()?;
    // SAFETY: calls into the system; every pointer is to a value that lives through its call.
    unsafe {
        let factory: IMFMediaEngineClassFactory =
            CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_ALL).map_err(failed)?;
        let mut attributes: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attributes, 3).map_err(failed)?;
        let attributes = attributes.ok_or(MediaError::Unsupported)?;
        let notify: IMFMediaEngineNotify = Notify.into();
        attributes
            .SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)
            .map_err(failed)?;
        let mut flags = 0u32;
        match gpu {
            Some(g) => {
                attributes
                    .SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &g.manager)
                    .map_err(failed)?;
                attributes
                    .SetUINT32(
                        &MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT,
                        DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32,
                    )
                    .map_err(failed)?;
            }
            None => flags = MF_MEDIA_ENGINE_AUDIOONLY.0 as u32,
        }
        let engine = factory.CreateInstance(flags, &attributes).map_err(failed)?;
        engine.SetSource(&BSTR::from(source)).map_err(failed)?;
        engine.Load().map_err(failed)?;
        Ok(engine)
    }
}

impl Backend for Windows {
    fn open_video(&self, source: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
        let (location, temp) = locate(source)?;
        startup()?;
        let gpu = gpu()?;
        let engine = engine(&location, Some(&gpu))?;
        Ok(Box::new(Video {
            engine,
            gpu,
            _temp: temp,
            target: None,
            sent: None,
        }))
    }

    fn open_audio(&self, source: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
        let (location, temp) = locate(source)?;
        let engine = engine(&location, None)?;
        Ok(Box::new(Sound {
            engine,
            _temp: temp,
        }))
    }

    fn microphone_permission(&self) -> Permission {
        match open_capture() {
            Ok(_) => Permission::Granted,
            Err(MediaError::Denied) => Permission::Denied,
            Err(_) => Permission::Unsupported,
        }
    }

    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>) {
        // A desktop program is not asked: the privacy setting of the system allows it or not.
        done(self.microphone_permission());
    }

    fn start_recording(&self, _now: f64) -> Result<Box<dyn Recorder>, MediaError> {
        let capture = open_capture()?;
        // SAFETY: the client was initialised by `open_capture`.
        unsafe { capture.client.Start().map_err(failed)? };
        Ok(Box::new(capture))
    }
}

// ---- Video ----

struct Video {
    engine: IMFMediaEngine,
    gpu: Gpu,
    _temp: Option<TempFile>,
    /// The texture the engine writes a frame to, and the staging texture it is read from.
    target: Option<Target>,
    /// The time of the frame sent last; `None` until one is, and after a seek.
    sent: Option<i64>,
}

struct Target {
    size: (u32, u32),
    draw: ID3D11Texture2D,
    staging: ID3D11Texture2D,
}

fn texture(
    device: &ID3D11Device,
    (width, height): (u32, u32),
    staging: bool,
) -> Result<ID3D11Texture2D, MediaError> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: width,
        Height: height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: if staging {
            D3D11_USAGE_STAGING
        } else {
            D3D11_USAGE_DEFAULT
        },
        BindFlags: if staging {
            0
        } else {
            (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32
        },
        CPUAccessFlags: if staging {
            D3D11_CPU_ACCESS_READ.0 as u32
        } else {
            0
        },
        MiscFlags: 0,
    };
    let mut out = None;
    // SAFETY: `desc` and `out` live through the call.
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut out)) }.map_err(failed)?;
    out.ok_or(MediaError::Unsupported)
}

impl Video {
    fn size(&self) -> Option<(u32, u32)> {
        let (mut w, mut h) = (0u32, 0u32);
        // SAFETY: the pointers live through the call.
        unsafe { self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h)) }.ok()?;
        (w > 0 && h > 0).then_some((w, h))
    }
}

impl VideoDecoder for Video {
    fn play(&mut self, _: f64) {
        // SAFETY: a call on a live engine.
        let _ = unsafe { self.engine.Play() };
    }

    fn pause(&mut self, _: f64) {
        // SAFETY: as above.
        let _ = unsafe { self.engine.Pause() };
    }

    fn seek(&mut self, seconds: f64, _: f64) {
        let pos = sanitize_seek(seconds);
        // SAFETY: as above.
        let _ = unsafe { self.engine.SetCurrentTime(pos) };
        self.sent = None;
    }

    fn set_volume(&mut self, volume: f32) {
        let vol = f64::from(sanitize_volume(volume));
        // SAFETY: as above.
        let _ = unsafe { self.engine.SetVolume(vol) };
    }

    fn set_muted(&mut self, muted: bool) {
        // SAFETY: as above.
        let _ = unsafe { self.engine.SetMuted(muted) };
    }

    fn poll(&mut self, _: f64) -> Poll {
        let size = self.size();
        // SAFETY: calls on a live engine.
        unsafe {
            let duration = self.engine.GetDuration();
            Poll {
                position: sanitize_seek(self.engine.GetCurrentTime()),
                duration: (duration.is_finite() && duration > 0.0).then_some(duration),
                size,
                // Enough is loaded for the frame at the position.
                ready: self.engine.GetReadyState() >= 2 && size.is_some(),
                ended: self.engine.IsEnded().as_bool(),
                error: engine_error(&self.engine),
                caption: None,
            }
        }
    }

    fn frame(&mut self) -> Option<Frame> {
        let size = self.size()?;
        let (right, bottom) = checked_frame_dims(size)?;
        // SAFETY: calls on a live engine and the device it writes to; the mapped memory is read
        // inside the validated row bounds and always unmapped before the function ends.
        unsafe {
            if self.engine.IsSeeking().as_bool() {
                return None;
            }
            let time = self.engine.OnVideoStreamTick().ok()?;
            if self.sent == Some(time) {
                return None;
            }
            if self.target.as_ref().is_none_or(|t| t.size != size) {
                self.target = Some(Target {
                    size,
                    draw: texture(&self.gpu.device, size, false).ok()?,
                    staging: texture(&self.gpu.device, size, true).ok()?,
                });
            }
            let target = self.target.as_ref()?;
            let area = RECT {
                left: 0,
                top: 0,
                right,
                bottom,
            };
            self.engine
                .TransferVideoFrame(&target.draw, None, &area, None)
                .ok()?;
            self.gpu.context.CopyResource(&target.staging, &target.draw);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.gpu
                .context
                .Map(&target.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
                .ok()?;
            let pixels = (!mapped.pData.is_null())
                .then(|| {
                    checked_readback_layout(
                        size.0 as usize,
                        size.1 as usize,
                        mapped.RowPitch as usize,
                    )
                })
                .flatten()
                .map(|(row, total)| {
                    let pitch = mapped.RowPitch as usize;
                    let mut out = Vec::with_capacity(total);
                    for y in 0..size.1 as usize {
                        let line = (mapped.pData as *const u8).add(y * pitch);
                        out.extend_from_slice(std::slice::from_raw_parts(line, row));
                    }
                    out
                });
            self.gpu.context.Unmap(&target.staging, 0);
            let pixels = pixels?;
            self.sent = Some(time);
            Some(Frame {
                width: size.0,
                height: size.1,
                pixels: Pixels::Bgra(pixels),
            })
        }
    }

    fn captions(&self) -> Vec<CaptionTrack> {
        Vec::new()
    }

    fn select_caption(&mut self, _: Option<usize>) {}
}

impl Drop for Video {
    fn drop(&mut self) {
        // SAFETY: the last call on the engine.
        let _ = unsafe { self.engine.Shutdown() };
    }
}

/// Why the engine cannot play what it was given, once it has said.
fn engine_error(engine: &IMFMediaEngine) -> Option<String> {
    // SAFETY: calls on a live engine and the error it returns.
    unsafe {
        let error = engine.GetError().ok()?;
        match error.GetErrorCode() {
            0 => None,
            1 => Some("loading was stopped".to_string()),
            2 => Some("the network failed".to_string()),
            3 => Some("the file could not be decoded".to_string()),
            _ => Some("the file or the address cannot be played".to_string()),
        }
    }
}

// ---- Sound ----

struct Sound {
    engine: IMFMediaEngine,
    _temp: Option<TempFile>,
}

impl AudioPlayer for Sound {
    fn play(&mut self, _: f64) {
        // SAFETY: calls on a live engine.
        unsafe {
            if self.engine.IsEnded().as_bool() {
                let _ = self.engine.SetCurrentTime(0.0);
            }
            let _ = self.engine.Play();
        }
    }

    fn pause(&mut self, _: f64) {
        // SAFETY: as above.
        let _ = unsafe { self.engine.Pause() };
    }

    fn stop(&mut self) {
        // SAFETY: as above.
        unsafe {
            let _ = self.engine.Pause();
            let _ = self.engine.SetCurrentTime(0.0);
        }
    }

    fn set_volume(&mut self, volume: f32) {
        let vol = f64::from(sanitize_volume(volume));
        // SAFETY: as above.
        let _ = unsafe { self.engine.SetVolume(vol) };
    }

    fn set_looping(&mut self, looping: bool) {
        // SAFETY: as above.
        let _ = unsafe { self.engine.SetLoop(looping) };
    }

    fn poll(&mut self, _: f64) -> AudioPoll {
        // SAFETY: as above.
        unsafe {
            let duration = self.engine.GetDuration();
            AudioPoll {
                position: sanitize_seek(self.engine.GetCurrentTime()),
                duration: (duration.is_finite() && duration > 0.0).then_some(duration),
                playing: !self.engine.IsPaused().as_bool() && !self.engine.IsEnded().as_bool(),
                error: engine_error(&self.engine),
            }
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        // SAFETY: the last call on the engine.
        let _ = unsafe { self.engine.Shutdown() };
    }
}

// ---- Microphone ----

/// The default capture device, ready to start.
struct Capture {
    client: IAudioClient,
    reader: IAudioCaptureClient,
    channels: usize,
    rate: u32,
    float: bool,
    samples: Vec<i16>,
    level: f32,
}

fn open_capture() -> Result<Capture, MediaError> {
    startup()?;
    // SAFETY: calls into the system; the mix format is read before it is freed.
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(failed)?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eCapture, eConsole)
            .map_err(|_| MediaError::Unsupported)?;
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(|e| {
            if e.code() == E_ACCESSDENIED {
                MediaError::Denied
            } else {
                failed(e)
            }
        })?;
        let format = client.GetMixFormat().map_err(failed)?;
        let (channels, rate, bits) = (
            usize::from((*format).nChannels),
            (*format).nSamplesPerSec,
            (*format).wBitsPerSample,
        );
        let started = client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 10_000_000, 0, format, None);
        CoTaskMemFree(Some(format as *const _));
        started.map_err(failed)?;
        if channels == 0 || !(bits == 32 || bits == 16) {
            return Err(MediaError::Failed(
                "the microphone gives a format this program does not read".to_string(),
            ));
        }
        let reader: IAudioCaptureClient = client.GetService().map_err(failed)?;
        Ok(Capture {
            client,
            reader,
            channels,
            rate,
            float: bits == 32,
            samples: Vec::new(),
            level: 0.0,
        })
    }
}

impl Capture {
    /// Takes in what the device has recorded since the last time, as one channel.
    fn drain(&mut self) {
        // SAFETY: the buffer of a packet is read for the frames it holds and released.
        unsafe {
            while self.reader.GetNextPacketSize().unwrap_or(0) > 0 {
                let mut data = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                if self
                    .reader
                    .GetBuffer(&mut data, &mut frames, &mut flags, None, None)
                    .is_err()
                {
                    return;
                }
                let frames_n = frames as usize;
                let mut mono = Vec::new();
                if flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0 || data.is_null() {
                    mono.resize(frames_n, 0.0f32);
                } else {
                    let sample_bytes = if self.float { 4usize } else { 2usize };
                    if let Some(byte_len) = frames_n
                        .checked_mul(self.channels)
                        .and_then(|n| n.checked_mul(sample_bytes))
                        .filter(|&n| n <= isize::MAX as usize)
                    {
                        mono.reserve(frames_n);
                        let raw = std::slice::from_raw_parts(data, byte_len);
                        downmix_pcm_bytes(raw, self.channels, self.float, &mut mono);
                    }
                }
                let _ = self.reader.ReleaseBuffer(frames);
                if !mono.is_empty() {
                    self.level = sanitize_level(level_of(&mono));
                    self.samples.extend(
                        mono.iter()
                            .map(|s| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16),
                    );
                }
            }
        }
    }
}

impl Recorder for Capture {
    fn level(&mut self, _: f64) -> f32 {
        self.drain();
        sanitize_level(self.level)
    }

    fn elapsed(&mut self, _: f64) -> f64 {
        self.drain();
        self.samples.len() as f64 / f64::from(self.rate.max(1))
    }

    fn finish(mut self: Box<Self>, _: f64) -> Result<Recording, MediaError> {
        self.drain();
        // SAFETY: a call on a started client.
        let _ = unsafe { self.client.Stop() };
        if self.samples.is_empty() {
            return Err(MediaError::Failed("nothing was recorded".to_string()));
        }
        Ok(Recording {
            duration: self.samples.len() as f64 / f64::from(self.rate.max(1)),
            data: wav_16(self.rate, &self.samples),
            extension: "wav".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn extension_sanitization_and_empty_bytes_rejection() {
        assert_eq!(sanitize_extension("mp4"), "mp4");
        assert_eq!(sanitize_extension(".WAV"), "wav");
        assert_eq!(sanitize_extension(""), "bin");
        assert_eq!(sanitize_extension("/../../tmp/victim"), "bin");
        assert_eq!(sanitize_extension("..\\..\\victim"), "bin");
        assert_eq!(sanitize_extension(&"x".repeat(17)), "bin");

        assert!(matches!(
            locate(&Source::Bytes(Arc::from(&b""[..]), "wav".into())),
            Err(MediaError::Failed(_))
        ));

        let (loc, temp) = locate(&Source::Bytes(
            Arc::from(&b"data"[..]),
            "/../../tmp/victim".into(),
        ))
        .expect("non-empty bytes create temp file");
        let temp = temp.expect("temp file guard");
        assert_eq!(loc, temp.0.to_string_lossy());
        assert!(temp.0.starts_with(std::env::temp_dir()));
        assert_eq!(temp.0.extension().and_then(|e| e.to_str()), Some("bin"));
        let path = temp.0.clone();
        drop(temp);
        assert!(!path.exists());
    }

    #[test]
    fn url_allowlist_permits_http_https_and_rejects_other_schemes_and_controls() {
        assert!(locate(&Source::Url("http://example.com/v.mp4".into())).is_ok());
        assert!(locate(&Source::Url("HTTPS://example.com/v.mp4".into())).is_ok());
        assert!(matches!(
            locate(&Source::Url("file:///C:/Windows/win.ini".into())),
            Err(MediaError::Failed(_))
        ));
        assert!(matches!(
            locate(&Source::Url("smb://server/share/v.mp4".into())),
            Err(MediaError::Failed(_))
        ));
        assert!(matches!(
            locate(&Source::Url("\\\\server\\share\\v.mp4".into())),
            Err(MediaError::Failed(_))
        ));
        assert!(matches!(
            locate(&Source::Url("https://example.com/v\r\n.mp4".into())),
            Err(MediaError::Failed(_))
        ));
    }

    #[test]
    fn d3d11_dims_and_readback_bounds_reject_invalid_layouts() {
        assert_eq!(checked_frame_dims((1920, 1080)), Some((1920, 1080)));
        assert_eq!(checked_frame_dims((0, 1080)), None);
        assert_eq!(checked_frame_dims((1920, 0)), None);
        assert_eq!(checked_frame_dims((i32::MAX as u32 + 1, 1)), None);

        assert_eq!(checked_readback_layout(4, 2, 16), Some((16, 32)));
        assert_eq!(checked_readback_layout(4, 2, 32), Some((16, 32)));
        assert_eq!(checked_readback_layout(0, 2, 16), None);
        assert_eq!(checked_readback_layout(4, 0, 16), None);
        assert_eq!(checked_readback_layout(4, 2, 12), None);
        assert_eq!(checked_readback_layout(usize::MAX, 2, usize::MAX), None);
    }

    #[test]
    fn downmix_pcm_bytes_handles_unaligned_f32_and_i16_buffers() {
        // Offset by 1 byte to guarantee misaligned input for both f32 and i16.
        let mut f32_buf = vec![0xAAu8];
        for sample in [0.5f32, -0.5, 1.0, f32::NAN] {
            f32_buf.extend_from_slice(&sample.to_ne_bytes());
        }
        let mut mono = Vec::new();
        downmix_pcm_bytes(&f32_buf[1..], 2, true, &mut mono);
        assert_eq!(mono.len(), 2);
        assert!((mono[0] - 0.0).abs() < 1e-6);
        assert!((mono[1] - 0.5).abs() < 1e-6);

        let mut i16_buf = vec![0xBBu8];
        for sample in [i16::MAX, i16::MAX, 0i16, i16::MAX] {
            i16_buf.extend_from_slice(&sample.to_ne_bytes());
        }
        let mut mono_i16 = Vec::new();
        downmix_pcm_bytes(&i16_buf[1..], 2, false, &mut mono_i16);
        assert_eq!(mono_i16.len(), 2);
        assert!((mono_i16[0] - 1.0).abs() < 1e-5);
        assert!((mono_i16[1] - 0.5).abs() < 1e-5);

        let mut empty = Vec::new();
        downmix_pcm_bytes(&f32_buf[1..], 0, true, &mut empty);
        assert!(empty.is_empty());
    }

    #[test]
    fn non_finite_volume_seek_and_level_values_are_guarded() {
        assert_eq!(sanitize_volume(f32::NAN), 0.0);
        assert_eq!(sanitize_volume(f32::INFINITY), 0.0);
        assert_eq!(sanitize_volume(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_volume(-1.0), 0.0);
        assert_eq!(sanitize_volume(0.25), 0.25);
        assert_eq!(sanitize_volume(2.0), 1.0);

        assert_eq!(sanitize_seek(f64::NAN), 0.0);
        assert_eq!(sanitize_seek(f64::INFINITY), 0.0);
        assert_eq!(sanitize_seek(f64::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_seek(-1.0), 0.0);
        assert_eq!(sanitize_seek(3.5), 3.5);

        assert_eq!(sanitize_level(f32::NAN), 0.0);
        assert_eq!(sanitize_level(f32::INFINITY), 0.0);
        assert_eq!(sanitize_level(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_level(-0.1), 0.0);
        assert_eq!(sanitize_level(0.75), 0.75);
        assert_eq!(sanitize_level(1.5), 1.0);
    }
}
