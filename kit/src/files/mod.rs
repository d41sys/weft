//! Files and people: cropping a picture ([`ImageCropper`]), files and their uploads
//! ([`FileCard`], [`AttachmentList`], [`UploadQueue`]), folders and storage, faces made from a
//! name ([`GeneratedAvatar`]) and the marks that say how things stand ([`StatusGlyph`],
//! [`AchievementMedal`], [`StampMark`]).

mod art;
mod awards;
mod crop;
mod crop_model;
mod faces;
mod keep;
mod shelf;
mod status;

pub use art::{AvatarStyle, GeneratedAvatar};
pub use awards::{AchievementMedal, LevelBadge, MedalLabels, Metal, Seal, StampMark, VerifiedMark};
pub use crop::{Crop, CropAspect, CroppedPixels, CropperLabels, ImageCropper, crop_pixels};
pub use crop_model::{CropEvent, CropHandle, CropperModel};
pub use faces::{
    AvatarSpot, AvatarUpload, AvatarUploadLabels, AvatarWithBadge, PresenceRing, RingLabels,
    RingState,
};
pub use keep::{
    AttachmentItem, AttachmentLabels, AttachmentList, FolderCard, StorageBar, StorageLabels,
    StoragePart, UsedWords, storage_shares,
};
pub use shelf::{
    FileCard, FileCardLabels, FileIcon, FileState, QueuedFile, UploadQueue, UploadQueueLabels,
    UploadState, queue_progress,
};
pub use status::{BellModel, NewBadge, NotificationBell, RunState, StatusGlyph, StatusPill};
