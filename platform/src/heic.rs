//! HEIC decoding through the host's native image decoder (ImageIO on macOS).
//!
//! This isolates the Apple ImageIO / CoreGraphics FFI seam inside `weft-platform` so `weft`
//! remains `#![forbid(unsafe_code)]` and free of platform bindings.

/// A decoded still HEIC frame: original upright dimensions, decoded bitmap dimensions, and
/// premultiplied sRGB RGBA8 pixels.
pub struct DecodedHeic {
    /// Original upright image dimensions in pixels `(width, height)`.
    pub natural_size: (u32, u32),
    /// Decoded bitmap dimensions in pixels `(width, height)`.
    pub bitmap_size: (u32, u32),
    /// Premultiplied sRGB RGBA8 pixel data.
    pub rgba: Vec<u8>,
}

/// Rejects zero decode limits before touching any system decoder.
fn validate_bounds(max_side: u32, max_pixels: u64) -> Result<(), String> {
    if max_side == 0 || max_pixels == 0 {
        return Err("the HEIC decode limits must be non-zero".into());
    }
    Ok(())
}

/// Applies EXIF orientation (`1..=8`) to declared pixel dimensions `(w, h)`.
///
/// Orientations `5..=8` rotate by 90° or 270°, swapping `(w, h)` to `(h, w)`.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn oriented_size((w, h): (u32, u32), orientation: u32) -> (u32, u32) {
    match orientation {
        5..=8 => (h, w),
        _ => (w, h),
    }
}

/// Decodes a HEIC image with strict pixel and side bounds checked before pixel allocation.
#[cfg(not(target_os = "macos"))]
pub fn decode(
    _bytes: &[u8],
    _want: u32,
    max_side: u32,
    max_pixels: u64,
) -> Result<DecodedHeic, String> {
    validate_bounds(max_side, max_pixels)?;
    Err("HEIC pictures are decoded by the system on macOS only".into())
}

/// Decodes a HEIC image via macOS ImageIO into an upright, premultiplied sRGB RGBA8 bitmap.
#[cfg(target_os = "macos")]
pub fn decode(
    bytes: &[u8],
    want: u32,
    max_side: u32,
    max_pixels: u64,
) -> Result<DecodedHeic, String> {
    use std::ffi::c_void;

    use objc2_core_foundation::{
        CFBoolean, CFData, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect,
        CGSize,
    };
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
        kCGColorSpaceSRGB,
    };
    use objc2_image_io::{
        CGImageSource, kCGImagePropertyOrientation, kCGImagePropertyPixelHeight,
        kCGImagePropertyPixelWidth, kCGImageSourceCreateThumbnailFromImageAlways,
        kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
    };

    const MAX_COMPRESSED_BYTES: usize = 64 << 20;
    const MAX_DIMENSION: u32 = 32_768;
    validate_bounds(max_side, max_pixels)?;
    if bytes.len() > MAX_COMPRESSED_BYTES {
        return Err(format!(
            "the HEIC picture is too large: {} bytes",
            bytes.len()
        ));
    }
    let data = CFData::from_bytes(bytes);
    // SAFETY: `data` is a valid retained `CFData` and no options dictionary is passed.
    let source = unsafe { CGImageSource::with_data(&data, None) }
        .ok_or("the system cannot read this HEIC picture")?;
    // SAFETY: `source` is a live `CGImageSource` returned above.
    if unsafe { source.count() } == 0 {
        return Err("the HEIC picture has no image".into());
    }
    // Check declared header dimensions before decoding any pixels.
    // SAFETY: index 0 is in bounds (count > 0) and no options are passed.
    let props =
        unsafe { source.properties_at_index(0, None) }.ok_or("the HEIC picture has no size")?;
    // SAFETY: ImageIO's property dictionaries always use `CFString` keys and `CFType` values.
    let props = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(props) };
    let side = |key: &CFString| -> Option<u32> {
        let v = props.get(key)?.downcast::<CFNumber>().ok()?;
        u32::try_from(v.as_i64()?).ok()
    };
    // SAFETY: `kCGImagePropertyPixelWidth`, `kCGImagePropertyPixelHeight`, and
    // `kCGImagePropertyOrientation` are immutable framework statics provided by ImageIO.
    let (w, h, orientation) = unsafe {
        (
            side(kCGImagePropertyPixelWidth),
            side(kCGImagePropertyPixelHeight),
            side(kCGImagePropertyOrientation),
        )
    };
    let (w, h) = w.zip(h).ok_or("the HEIC picture has no size")?;
    if w == 0 || h == 0 {
        return Err("the picture has no size".into());
    }
    if w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(format!("the picture dimension is too large: {w} x {h} px"));
    }
    let pixels = u64::from(w) * u64::from(h);
    if pixels > max_pixels {
        return Err(format!(
            "the picture is too large: {w} x {h} px (at most {} million pixels)",
            max_pixels / 1_000_000
        ));
    }

    let natural_size = oriented_size((w, h), orientation.unwrap_or(1));
    // Ask ImageIO to produce the upright image scaled to at most `longest` on its longer side.
    let own = w.max(h);
    let longest = own.min(max_side).min(want.max(1));
    let yes = CFBoolean::new(true);
    let max = CFNumber::new_i64(i64::from(longest));
    // SAFETY: these option keys are immutable framework statics provided by ImageIO.
    let (k_always, k_transform, k_max) = unsafe {
        (
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        )
    };
    let options: CFRetained<CFDictionary<CFString, CFType>> = CFDictionary::from_slices(
        &[k_always, k_transform, k_max],
        &[yes.as_ref(), yes.as_ref(), max.as_ref()],
    );
    // SAFETY: index 0 is valid and `options` contains only documented ImageIO keys/values.
    let image = unsafe { source.thumbnail_at_index(0, Some(options.as_opaque())) }
        .ok_or("the system could not decode this HEIC picture")?;

    let (tw, th) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    if tw == 0 || th == 0 {
        return Err("the HEIC picture has no size".into());
    }
    let out_pixels = (tw as u64).saturating_mul(th as u64);
    if out_pixels > max_pixels || tw > max_side as usize || th > max_side as usize {
        return Err(format!(
            "the decoded HEIC picture is too large: {tw} x {th} px"
        ));
    }
    let byte_len = tw
        .checked_mul(th)
        .and_then(|n| n.checked_mul(4))
        .ok_or("the HEIC picture buffer size overflows")?;
    // SAFETY: `kCGColorSpaceSRGB` is an immutable framework static provided by CoreGraphics.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or("no sRGB colour space")?;
    let mut rgba = vec![0u8; byte_len];
    // SAFETY: `rgba` is a live mutable allocation of `th` rows of `tw * 4` bytes, aligned for u8,
    // and outlives `ctx` (which is explicitly dropped before `rgba` is returned).
    let ctx = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast::<c_void>(),
            tw,
            th,
            8,
            tw * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }
    .ok_or("the system could not make a bitmap")?;
    CGContext::draw_image(
        Some(&ctx),
        CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: tw as f64,
                height: th as f64,
            },
        },
        Some(&image),
    );
    drop(ctx);

    Ok(DecodedHeic {
        natural_size,
        bitmap_size: (tw as u32, th as u32),
        rgba,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oriented_size_swaps_only_for_90_and_270_degree_exif_orientations() {
        for orientation in [0, 1, 2, 3, 4, 9, u32::MAX] {
            assert_eq!(oriented_size((1000, 333), orientation), (1000, 333));
        }
        for orientation in 5..=8 {
            assert_eq!(oriented_size((1000, 333), orientation), (333, 1000));
        }
    }

    #[test]
    fn zero_bounds_are_rejected_before_decoding() {
        assert!(validate_bounds(0, 1_000_000).is_err());
        assert!(validate_bounds(1024, 0).is_err());
        assert!(validate_bounds(0, 0).is_err());
        assert!(validate_bounds(1, 1).is_ok());

        let err_side = decode(&[], 64, 0, 1_000_000)
            .err()
            .expect("max_side=0 fails");
        assert!(err_side.contains("non-zero"), "{err_side}");
        let err_pixels = decode(&[], 64, 1024, 0).err().expect("max_pixels=0 fails");
        assert!(err_pixels.contains("non-zero"), "{err_pixels}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn decode_preserves_exact_natural_size_and_exif_orientation() {
        /// Builds a minimal little-endian uncompressed RGB TIFF with the given dimensions and EXIF
        /// orientation tag so ImageIO decodes it without external fixture files.
        fn tiny_tiff(w: u32, h: u32, orientation: u16) -> Vec<u8> {
            let mut buf = Vec::new();
            // Header: "II", magic 42, IFD0 offset = 8.
            buf.extend_from_slice(b"II\x2a\x00\x08\x00\x00\x00");
            let entries: [(u16, u16, u32, u32); 9] = [
                (256, 4, 1, w),                      // ImageWidth (LONG)
                (257, 4, 1, h),                      // ImageLength (LONG)
                (258, 3, 3, 0),                      // BitsPerSample (3x SHORT -> offset patched)
                (259, 3, 1, 1),                      // Compression = None
                (262, 3, 1, 2),                      // PhotometricInterpretation = RGB
                (273, 4, 1, 0),                      // StripOffsets (patched)
                (274, 3, 1, u32::from(orientation)), // Orientation
                (277, 3, 1, 3),                      // SamplesPerPixel = 3
                (279, 4, 1, w * h * 3),              // StripByteCounts
            ];
            let ifd_end = 8 + 2 + entries.len() * 12 + 4;
            let bps_offset = ifd_end as u32;
            let pixel_offset = bps_offset + 6;

            buf.extend_from_slice(&(entries.len() as u16).to_le_bytes());
            for (tag, ty, count, mut val) in entries {
                if tag == 258 {
                    val = bps_offset;
                } else if tag == 273 {
                    val = pixel_offset;
                }
                buf.extend_from_slice(&tag.to_le_bytes());
                buf.extend_from_slice(&ty.to_le_bytes());
                buf.extend_from_slice(&count.to_le_bytes());
                buf.extend_from_slice(&val.to_le_bytes());
            }
            buf.extend_from_slice(&0u32.to_le_bytes()); // Next IFD = 0
            // BitsPerSample = [8, 8, 8]
            buf.extend_from_slice(&8u16.to_le_bytes());
            buf.extend_from_slice(&8u16.to_le_bytes());
            buf.extend_from_slice(&8u16.to_le_bytes());
            // Pixel data
            buf.resize(buf.len() + (w * h * 3) as usize, 128);
            buf
        }

        // 10x3 downscaled to `want = 2` quantizes bitmap to 2x1; natural_size must stay exact (10, 3).
        let upright = decode(&tiny_tiff(10, 3, 1), 2, 100, 10_000).expect("decode upright");
        assert_eq!(upright.natural_size, (10, 3));
        assert!(upright.bitmap_size.0 <= 2 && upright.bitmap_size.1 <= 2);

        // Orientation 6 (90° CW) swaps declared 10x3 to exact upright natural_size (3, 10).
        let rotated = decode(&tiny_tiff(10, 3, 6), 2, 100, 10_000).expect("decode rotated");
        assert_eq!(rotated.natural_size, (3, 10));
        assert!(rotated.bitmap_size.0 <= 2 && rotated.bitmap_size.1 <= 2);
    }
}
