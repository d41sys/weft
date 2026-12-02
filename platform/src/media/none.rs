//! Linux: no media library is linked, so a program builds without one and every call says so.
//! A video or a sound is `Unsupported`, and so is the microphone.

use super::{AudioPlayer, Backend, MediaError, Permission, Recorder, Source, VideoDecoder};

pub(super) struct Nothing;

impl Backend for Nothing {
    fn open_video(&self, _: &Source) -> Result<Box<dyn VideoDecoder>, MediaError> {
        Err(MediaError::Unsupported)
    }

    fn open_audio(&self, _: &Source) -> Result<Box<dyn AudioPlayer>, MediaError> {
        Err(MediaError::Unsupported)
    }

    fn microphone_permission(&self) -> Permission {
        Permission::Unsupported
    }

    fn request_microphone(&self, done: Box<dyn FnOnce(Permission) + Send>) {
        done(Permission::Unsupported);
    }

    fn start_recording(&self, _: f64) -> Result<Box<dyn Recorder>, MediaError> {
        Err(MediaError::Unsupported)
    }
}
