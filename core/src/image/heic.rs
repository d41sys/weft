//! HEIC through the system's decoder: ImageIO on macOS. It reads the profile the picture
//! carries and draws it into an sRGB bitmap, so the colours come out converted, and it turns the
//! picture upright. Elsewhere there is no decoder yet and the picture fails, saying so.

use super::decoded::Decoded;

/// Whether the bytes are a HEIF container of the kinds a phone writes for HEVC pictures.
pub(crate) fn is_heic(bytes: &[u8]) -> bool {
    bytes.len() >= 12
        && &bytes[4..8] == b"ftyp"
        && matches!(
            &bytes[8..12],
            b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1"
        )
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn decode(_bytes: &[u8], _want: u32) -> Result<Decoded, String> {
    Err("HEIC pictures are decoded by the system on macOS only".into())
}

#[cfg(target_os = "macos")]
pub(crate) fn decode(bytes: &[u8], want: u32) -> Result<Decoded, String> {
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

    use super::decode::{MAX_SIDE, check_size};

    let data = CFData::from_bytes(bytes);
    // SAFETY: no options are given.
    let source = unsafe { CGImageSource::with_data(&data, None) }
        .ok_or("the system cannot read this HEIC picture")?;
    if unsafe { source.count() } == 0 {
        return Err("the HEIC picture has no image".into());
    }
    // The size is known before any pixel is decoded.
    // SAFETY: no options are given.
    let props =
        unsafe { source.properties_at_index(0, None) }.ok_or("the HEIC picture has no size")?;
    // SAFETY: ImageIO's property dictionaries have string keys and values that are CF types.
    let props = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(props) };
    let side = |key: &CFString| -> Option<u32> {
        let v = props.get(key)?.downcast::<CFNumber>().ok()?;
        u32::try_from(v.as_i64()?).ok()
    };
    // SAFETY: statics of the framework.
    let (w, h) = unsafe {
        (
            side(kCGImagePropertyPixelWidth),
            side(kCGImagePropertyPixelHeight),
        )
    };
    let (w, h) = w.zip(h).ok_or("the HEIC picture has no size")?;
    check_size(w, h)?;

    // The system makes the picture at the size asked for, so no more is decoded than is wanted.
    let own = w.max(h);
    let longest = own.min(MAX_SIDE).min(want.max(1));
    let yes = CFBoolean::new(true);
    let max = CFNumber::new_i64(i64::from(longest));
    // SAFETY: statics of the framework.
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
    // The thumbnail is the picture itself, at `longest` px on its longer side, upright.
    // SAFETY: the options are the dictionary ImageIO documents.
    let image = unsafe { source.thumbnail_at_index(0, Some(options.as_opaque())) }
        .ok_or("the system could not decode this HEIC picture")?;

    let (w, h) = (CGImage::width(Some(&image)), CGImage::height(Some(&image)));
    if w == 0 || h == 0 {
        return Err("the HEIC picture has no size".into());
    }
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or("no sRGB colour space")?;
    let mut rgba = vec![0u8; w * h * 4];
    // SAFETY: the buffer holds `h` rows of `w * 4` bytes and outlives the context.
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
    // The picture's own size, upright, from the proportions of the thumbnail.
    let (tw, th) = (w as u64, h as u64);
    let size = if tw >= th {
        (own, ((u64::from(own) * th).div_ceil(tw)).max(1) as u32)
    } else {
        ((u64::from(own) * tw).div_ceil(th).max(1) as u32, own)
    };
    Ok(Decoded::still(size, (w as u32, h as u32), rgba))
}
