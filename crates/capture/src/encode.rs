//! Turning a raw screen capture into a small, readable snapshot.
//!
//! A Retina display hands us a 2880×1800 RGBA bitmap; encoded as PNG that is
//! several megabytes per observation. The journal only reads text, and the
//! desktop client draws the image as a thumbnail or in an aside, so keeping
//! every native pixel is pure disk and network cost. We downscale to a sane
//! width and encode with a configurable format before the frame leaves the
//! capture backend.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::imageops::FilterType as ResizeFilter;
use image::{DynamicImage, ExtendedColorType, ImageEncoder};

use timetrace_core::config::CaptureConfig;
use timetrace_core::{CoreError, Result};

/// Encodes `image` using the capture config's format, quality and width cap.
pub fn encode(image: DynamicImage, config: &CaptureConfig) -> Result<Vec<u8>> {
    let image = downscale(image, config.snapshot_max_width);
    match config.snapshot_format.trim().to_ascii_lowercase().as_str() {
        "png" => encode_png(&image),
        "jpeg" | "jpg" => encode_jpeg(&image, config.snapshot_quality),
        _ => encode_webp(&image, config.snapshot_quality),
    }
}

/// 9×8 difference hash of the screen. It is deliberately small and global:
/// tiny changes (cursor, clock digits) barely move it, while a new page or
/// dialog flips most of the bits.
pub fn visual_hash(image: &DynamicImage) -> u64 {
    let thumb = image.resize_exact(9, 8, ResizeFilter::Triangle).to_luma8();
    let mut hash = 0u64;
    for y in 0..8 {
        for x in 0..8 {
            hash <<= 1;
            if thumb.get_pixel(x, y)[0] > thumb.get_pixel(x + 1, y)[0] {
                hash |= 1;
            }
        }
    }
    hash
}

fn downscale(image: DynamicImage, max_width: u32) -> DynamicImage {
    let width = image.width();
    if max_width == 0 || width <= max_width {
        return image;
    }
    let height = ((image.height() as u64 * max_width as u64) / width as u64).max(1) as u32;
    image.resize_exact(max_width, height, ResizeFilter::Lanczos3)
}

fn encode_jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    // Screenshots are opaque; dropping alpha is what lets JPEG encode them at all.
    let rgb = image.to_rgb8();
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut out, quality.clamp(60, 95));
    encoder
        .encode(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|e| CoreError::Capture(format!("jpeg encode: {e}")))?;
    Ok(out)
}

fn encode_png(image: &DynamicImage) -> Result<Vec<u8>> {
    let rgb = image.to_rgb8();
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Best, FilterType::Adaptive)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            ExtendedColorType::Rgb8,
        )
        .map_err(|e| CoreError::Capture(format!("png encode: {e}")))?;
    Ok(out)
}

fn encode_webp(image: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let rgb = image.to_rgb8();
    let encoder = webp::Encoder::from_rgb(rgb.as_raw(), rgb.width(), rgb.height());
    // libwebp's VP8 handles flat UI panels and sharp text better than JPEG at
    // the same visual quality, and lands roughly 2–3× smaller.
    let memory = encoder.encode(quality.clamp(60, 95) as f32);
    Ok(memory.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgb, RgbImage};

    fn gradient(width: u32, height: u32) -> DynamicImage {
        let mut image = RgbImage::new(width, height);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            let r = (x * 255 / width.max(1)) as u8;
            let g = (y * 255 / height.max(1)) as u8;
            *pixel = Rgb([r, g, 128]);
        }
        DynamicImage::ImageRgb8(image)
    }

    fn config(format: &str, max_width: u32) -> CaptureConfig {
        CaptureConfig {
            snapshot_format: format.into(),
            snapshot_max_width: max_width,
            ..CaptureConfig::default()
        }
    }

    #[test]
    fn downscales_to_the_configured_width() {
        let bytes = encode(gradient(3200, 2000), &config("jpeg", 1600)).unwrap();
        assert!(bytes.starts_with(&[0xFF, 0xD8, 0xFF]));
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (1600, 1000));
    }

    #[test]
    fn zero_width_keeps_the_native_size() {
        let bytes = encode(gradient(800, 500), &config("png", 0)).unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!(decoded.dimensions(), (800, 500));
    }

    #[test]
    fn visual_hash_is_stable_and_notices_changes() {
        let image = gradient(900, 600);
        assert_eq!(
            visual_hash(&image),
            visual_hash(&image.clone()),
            "same pixels, same hash"
        );
        let mut inverted = image.clone();
        inverted.invert();
        let distance = (visual_hash(&image) ^ visual_hash(&inverted)).count_ones();
        assert!(distance >= 32, "inverted screen moved only {distance} bits");
    }

    #[test]
    fn formats_round_trip() {
        for format in ["png", "jpeg", "webp"] {
            let bytes = encode(gradient(640, 400), &config(format, 480)).unwrap();
            let decoded = image::load_from_memory(&bytes).unwrap();
            assert_eq!(decoded.dimensions(), (480, 300), "{format}");
        }
        let webp = encode(gradient(640, 400), &config("webp", 480)).unwrap();
        assert_eq!(&webp[0..4], b"RIFF");
        assert_eq!(&webp[8..12], b"WEBP");
    }

    #[test]
    fn webp_is_smaller_than_jpeg_for_flat_screens() {
        let image = gradient(1280, 800);
        let jpeg = encode(image.clone(), &config("jpeg", 0)).unwrap();
        let webp = encode(image, &config("webp", 0)).unwrap();
        assert!(
            webp.len() < jpeg.len(),
            "webp {} >= jpeg {}",
            webp.len(),
            jpeg.len()
        );
    }
}
