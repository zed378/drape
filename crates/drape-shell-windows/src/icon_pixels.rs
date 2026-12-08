//! Pure bottom-up DIB conversion; native channel and alpha semantics remain unverified.
#![forbid(unsafe_code)]

use drape_core::domain::{IconBitmap, PixelFormat};
use drape_core::ports::PortError;

#[cfg(windows)]
pub use crate::shell_items::ShellIconDib;

/// Portable input counterpart while the native `shell_items` module is Windows-only.
#[cfg(not(windows))]
#[derive(Debug)]
pub struct ShellIconDib {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub bottom_up_bgrx: Vec<u8>,
}

/// Caller-selected interpretation of the fourth byte in each B,G,R,A/X pixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DibAlpha {
    /// BGRX data: preserve colour and replace every alpha byte with 255.
    Opaque,
    /// Independent colour channels and alpha.
    Straight,
    /// Colour channels already multiplied by alpha / 255.
    Premultiplied,
}

/// Suggest an alpha interpretation, ignoring row padding.
///
/// All alpha bytes zero means `Opaque` (BGRX), taking precedence over colour.
/// Otherwise, any colour channel greater than its alpha means `Straight`;
/// the remaining cases mean `Premultiplied`. This heuristic is unverified
/// against native output and cannot distinguish every straight-alpha image.
/// The caller decides the interpretation passed to `normalize_dib`.
/// Malformed layouts return `Opaque`; normalization still rejects them.
pub fn classify_alpha(dib: &ShellIconDib) -> DibAlpha {
    let Ok((stride, row_bytes)) = dib_layout(dib, usize::MAX) else {
        return DibAlpha::Opaque;
    };
    let mut all_zero = true;
    let mut straight = false;
    for row in dib.bottom_up_bgrx.chunks_exact(stride) {
        for pixel in row[..row_bytes].chunks_exact(4) {
            all_zero &= pixel[3] == 0;
            straight |= pixel[..3].iter().any(|&channel| channel > pixel[3]);
        }
    }
    if all_zero {
        DibAlpha::Opaque
    } else if straight {
        DibAlpha::Straight
    } else {
        DibAlpha::Premultiplied
    }
}

/// Produce owned, tightly packed, top-down BGRA pixels with straight alpha.
///
/// Premultiplied colour is rounded to nearest, clamped to 255, and cleared
/// completely when alpha is zero. The input is borrowed without mutation.
/// `byte_limit` bounds both the padded source and the packed output separately.
///
/// # Errors
/// Returns `PortError::LimitExceeded` for invalid dimensions, stride or exact
/// buffer length, arithmetic overflow, an exceeded byte limit, or failed reserve.
/// Layout and size checks complete before any output allocation.
pub fn normalize_dib(
    dib: &ShellIconDib,
    alpha: DibAlpha,
    byte_limit: usize,
) -> Result<IconBitmap, PortError> {
    let (source_stride, row_bytes) = dib_layout(dib, byte_limit)?;
    let stride = dib.width.checked_mul(4).ok_or(PortError::LimitExceeded)?;
    let required = IconBitmap::required_bytes(dib.width, dib.height, stride, byte_limit)
        .map_err(|_| PortError::LimitExceeded)?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(required)
        .map_err(|_| PortError::LimitExceeded)?;
    for row in dib.bottom_up_bgrx.chunks_exact(source_stride).rev() {
        for pixel in row[..row_bytes].chunks_exact(4) {
            let mut output = [pixel[0], pixel[1], pixel[2], pixel[3]];
            match alpha {
                DibAlpha::Opaque => output[3] = 255,
                DibAlpha::Straight => {}
                DibAlpha::Premultiplied if pixel[3] == 0 => output = [0; 4],
                DibAlpha::Premultiplied => {
                    let alpha = u32::from(pixel[3]);
                    for channel in &mut output[..3] {
                        *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
                    }
                }
            }
            pixels.extend_from_slice(&output);
        }
    }
    IconBitmap::new(
        dib.width,
        dib.height,
        stride,
        PixelFormat::Bgra8,
        pixels,
        byte_limit,
    )
    .map_err(|_| PortError::LimitExceeded)
}

fn dib_layout(dib: &ShellIconDib, byte_limit: usize) -> Result<(usize, usize), PortError> {
    let required = IconBitmap::required_bytes(dib.width, dib.height, dib.stride, byte_limit)
        .map_err(|_| PortError::LimitExceeded)?;
    if dib.bottom_up_bgrx.len() != required {
        return Err(PortError::LimitExceeded);
    }
    let stride = usize::try_from(dib.stride).map_err(|_| PortError::LimitExceeded)?;
    let row_bytes = dib.width.checked_mul(4).ok_or(PortError::LimitExceeded)?;
    let row_bytes = usize::try_from(row_bytes).map_err(|_| PortError::LimitExceeded)?;
    Ok((stride, row_bytes))
}

#[cfg(test)]
mod tests {
    use super::{DibAlpha, ShellIconDib, classify_alpha, normalize_dib};
    use drape_core::domain::PixelFormat;
    use drape_core::ports::PortError;

    fn dib(width: u32, height: u32, stride: u32, bytes: &[u8]) -> ShellIconDib {
        ShellIconDib {
            width,
            height,
            stride,
            bottom_up_bgrx: bytes.to_vec(),
        }
    }

    #[test]
    fn bottom_up_rows_are_flipped_top_down() {
        let source = dib(1, 2, 4, &[10, 20, 30, 255, 40, 50, 60, 128]);
        let bitmap = normalize_dib(&source, DibAlpha::Straight, 8).unwrap();
        assert_eq!(
            (bitmap.width(), bitmap.height(), bitmap.stride()),
            (1, 2, 4)
        );
        assert_eq!(bitmap.format(), PixelFormat::Bgra8);
        assert_eq!(bitmap.pixels(), &[40, 50, 60, 128, 10, 20, 30, 255]);
        assert_eq!(source.bottom_up_bgrx, [10, 20, 30, 255, 40, 50, 60, 128]);
    }

    #[test]
    fn zero_alpha_dib_is_opaque() {
        let source = dib(2, 1, 8, &[17, 29, 43, 0, 0, 0, 0, 0]);
        assert_eq!(classify_alpha(&source), DibAlpha::Opaque);
        let bitmap = normalize_dib(&source, DibAlpha::Opaque, 8).unwrap();
        assert_eq!(bitmap.pixels(), &[17, 29, 43, 255, 0, 0, 0, 255]);
    }

    #[test]
    fn premultiplied_pixels_are_unpremultiplied_with_rounding() {
        let source = dib(3, 1, 12, &[1, 2, 3, 6, 0, 0, 0, 0, 17, 29, 43, 255]);
        assert_eq!(classify_alpha(&source), DibAlpha::Premultiplied);
        let bitmap = normalize_dib(&source, DibAlpha::Premultiplied, 12).unwrap();
        assert_eq!(
            bitmap.pixels(),
            &[43, 85, 128, 6, 0, 0, 0, 0, 17, 29, 43, 255]
        );
        // The explicit caller choice also handles hidden colour and out-of-range channels.
        let source = dib(2, 1, 8, &[8, 9, 10, 0, 255, 128, 1, 1]);
        let bitmap = normalize_dib(&source, DibAlpha::Premultiplied, 8).unwrap();
        assert_eq!(bitmap.pixels(), &[0, 0, 0, 0, 255, 255, 255, 1]);
    }

    #[test]
    fn straight_alpha_passes_through() {
        let bytes = [1, 2, 3, 128, 200, 4, 5, 64, 7, 8, 9, 0];
        let source = dib(3, 1, 12, &bytes);
        assert_eq!(classify_alpha(&source), DibAlpha::Straight);
        let bitmap = normalize_dib(&source, DibAlpha::Straight, 12).unwrap();
        assert_eq!(bitmap.pixels(), &bytes);
        for bytes in [[129, 0, 0, 128], [0, 129, 0, 128], [0, 0, 129, 128]] {
            assert_eq!(classify_alpha(&dib(1, 1, 4, &bytes)), DibAlpha::Straight);
        }
    }

    #[test]
    fn padded_stride_is_dropped() {
        let source = dib(
            1,
            2,
            8,
            &[1, 2, 3, 0, 255, 255, 255, 255, 4, 5, 6, 0, 9, 9, 9, 128],
        );
        assert_eq!(classify_alpha(&source), DibAlpha::Opaque);
        let bitmap = normalize_dib(&source, DibAlpha::Opaque, 16).unwrap();
        assert_eq!(bitmap.stride(), 4);
        assert_eq!(bitmap.pixels(), &[4, 5, 6, 255, 1, 2, 3, 255]);
    }

    #[test]
    fn invalid_stride_length_or_limit_is_rejected_before_allocation() {
        for (source, limit) in [
            (dib(0, 1, 4, &[]), usize::MAX),
            (dib(1, 0, 4, &[]), usize::MAX),
            (dib(2, 1, 4, &[0; 4]), usize::MAX),
            (dib(1, 2, 4, &[0; 7]), usize::MAX),
            (dib(1, 1, 4, &[0; 5]), usize::MAX),
            (dib(1, 1, 4, &[0; 4]), 3),
            (dib(1, 1, 8, &[0; 8]), 7),
            (dib(u32::MAX, 1, u32::MAX, &[]), usize::MAX),
            (dib(1, u32::MAX, u32::MAX, &[]), usize::MAX),
        ] {
            assert_eq!(
                normalize_dib(&source, DibAlpha::Opaque, limit),
                Err(PortError::LimitExceeded)
            );
        }
        assert!(normalize_dib(&dib(1, 1, 4, &[0; 4]), DibAlpha::Opaque, 4).is_ok());
    }
}
