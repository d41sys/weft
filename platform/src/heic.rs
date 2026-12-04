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

/// Decodes a HEIC image with strict pixel and side bounds checked before pixel allocation.
#[cfg(not(target_os = "macos"))]
pub fn decode(
    _bytes: &[u8],
    _want: u32,
    _max_side: u32,
    _max_pixels: u64,
) -> Result<DecodedHeic, String> {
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
        CGImageSource, kCGImagePropertyPixelHeight, kCGImagePropertyPixelWidth,
        kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
        kCGImageSourceThumbnailMaxPixelSize,
    };

    const MAX_COMPRESSED_BYTES: usize = 64 << 20;
    const MAX_DIMENSION: u32 = 32_768;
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
    // SAFETY: `kCGImagePropertyPixelWidth` and `kCGImagePropertyPixelHeight` are immutable
    // framework statics provided by ImageIO.
    let (w, h) = unsafe {
        (
            side(kCGImagePropertyPixelWidth),
            side(kCGImagePropertyPixelHeight),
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

    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    if w == 0 || h == 0 {
        return Err("the HEIC picture has no size".into());
    }
    let out_pixels = (w as u64).saturating_mul(h as u64);
    if out_pixels > max_pixels || w > max_side as usize || h > max_side as usize {
        return Err(format!(
            "the decoded HEIC picture is too large: {w} x {h} px"
        ));
    }
    let byte_len = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(4))
        .ok_or("the HEIC picture buffer size overflows")?;
    // SAFETY: `kCGColorSpaceSRGB` is an immutable framework static provided by CoreGraphics.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or("no sRGB colour space")?;
    let mut rgba = vec![0u8; byte_len];
    // SAFETY: `rgba` is a live mutable allocation of `h` rows of `w * 4` bytes, aligned for u8,
    // and outlives `ctx` (which is explicitly dropped before `rgba` is returned).
    let ctx = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast::<c_void>(),
            w,
            h,
            8,
            w * 4,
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
                width: w as f64,
                height: h as f64,
            },
        },
        Some(&image),
    );
    drop(ctx);

    let (tw, th) = (w as u64, h as u64);
    let natural_size = if tw >= th {
        (own, ((u64::from(own) * th).div_ceil(tw)).max(1) as u32)
    } else {
        ((u64::from(own) * tw).div_ceil(th).max(1) as u32, own)
    };
    Ok(DecodedHeic {
        natural_size,
        bitmap_size: (w as u32, h as u32),
        rgba,
    })
}
