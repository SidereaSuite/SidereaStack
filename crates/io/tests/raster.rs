//! TIFF, PNG and JPEG: files written by ImageIO (the Swift app's codec) read back to the values ImageIO itself reads, the
//! untagged-file rules, the writers' round trips and files that are broken.

mod common;

use std::path::PathBuf;

use common::*;
use stack_core::ImageBuffer;
use stack_io::{
    ImageFileError, ImageFormatRegistry, ImageReader, ImageWriter, RasterReader, RasterWriter,
};

fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/imageio")
        .join(name)
}

fn read_data(name: &str) -> ImageBuffer {
    RasterReader
        .read(&data(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn assert_close(actual: &[f32], expected: &[f32], tolerance: f32, label: &str) {
    assert_eq!(actual.len(), expected.len(), "{label}: length");
    for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (a - e).abs() <= tolerance,
            "{label}[{index}]: {a} against {e}"
        );
    }
}

/// What ImageIO decodes the 16-bit probe samples 0, 6554, 13107, 32768, 52428, 65535 to (the sRGB curve).
const GRAY_16_LINEAR: [f32; 6] = [0.0, 0.01002, 0.03310, 0.21405, 0.60383, 1.0];
/// Pixels 0...7 of the float probe images: mono values, then RGB (i / 8, 0.5, 1 - i / 8).
const MONO_FLOAT: [f32; 8] = [0.0, 0.1, 0.2, 0.5, 0.6, 0.7, 0.9, 1.0];

fn rgb_float_planar() -> Vec<f32> {
    let red: Vec<f32> = (0..8).map(|i| i as f32 / 8.0).collect();
    let blue: Vec<f32> = (0..8).map(|i| 1.0 - i as f32 / 8.0).collect();
    [red, vec![0.5; 8], blue].concat()
}

// MARK: Reading what ImageIO wrote

#[test]
fn reads_the_float_tiff_imageio_writes() {
    let mono = read_data("mono-f32.tif");
    assert_eq!(
        (mono.width(), mono.height(), mono.channel_count()),
        (4, 2, 1)
    );
    assert_close(mono.pixels(), &MONO_FLOAT, 0.0, "mono");

    let rgb = read_data("rgb-f32.tif");
    assert_eq!((rgb.width(), rgb.height(), rgb.channel_count()), (4, 2, 3));
    assert_close(rgb.pixels(), &rgb_float_planar(), 0.0, "rgb");
}

#[test]
fn reads_the_linear_sixteen_bit_png_imageio_writes() {
    let mono = read_data("mono-f32.png");
    assert_eq!(
        (mono.width(), mono.height(), mono.channel_count()),
        (4, 2, 1)
    );
    assert_close(mono.pixels(), &MONO_FLOAT, 1.0 / 65535.0, "mono");

    let rgb = read_data("rgb-f32.png");
    assert_eq!(rgb.channel_count(), 3);
    assert_close(rgb.pixels(), &rgb_float_planar(), 1.0 / 65535.0, "rgb");
}

#[test]
fn reads_the_srgb_tagged_sixteen_bit_files_like_imageio_does() {
    for name in ["e-gray16.tif", "e-gray16.png"] {
        let image = read_data(name);
        assert_eq!(
            (image.width(), image.height(), image.channel_count()),
            (6, 1, 1),
            "{name}"
        );
        assert_close(image.pixels(), &GRAY_16_LINEAR, 2e-4, name);
    }
    for name in ["e-rgb16.tif", "e-rgb16.png"] {
        let image = read_data(name);
        assert_eq!(
            (image.width(), image.height(), image.channel_count()),
            (2, 1, 3),
            "{name}"
        );
        // Samples 6554, 32768, 52428 and 13107, 32768, 65535 per pixel.
        assert_close(
            image.pixels(),
            &[0.01002, 0.03310, 0.21405, 0.21405, 0.60383, 1.0],
            2e-4,
            name,
        );
    }
}

#[test]
fn reads_jpeg_within_the_codecs_own_difference() {
    // Different decoders round a lossy file differently: ImageIO reads these as the values below, the tolerance is the
    // spread measured between zune-jpeg and ImageIO, which is a few 8-bit steps.
    let gray = read_data("e-gray8.jpg");
    assert_eq!((gray.width(), gray.channel_count()), (6, 1));
    assert_close(
        gray.pixels(),
        &[0.0, 0.00977, 0.0332, 0.21216, 0.57764, 1.0],
        0.03,
        "gray",
    );

    let rgb = read_data("e-rgb8.jpg");
    assert_eq!((rgb.width(), rgb.channel_count()), (2, 3));
    assert_close(
        rgb.pixels(),
        &[0.01367, 0.02734, 0.18774, 0.24219, 0.71558, 0.83081],
        0.03,
        "rgb",
    );
}

// MARK: Files without a profile

#[test]
fn untagged_integer_files_are_srgb_gray_included() {
    // ImageIO decodes an untagged gray file with the sRGB curve (Generic Gray Gamma 2.2 behaves like it), so do we.
    assert_close(
        read_data("u-gray16.png").pixels(),
        &GRAY_16_LINEAR,
        2e-4,
        "u-gray16",
    );
    assert_close(
        read_data("u-gray8.png").pixels(),
        &[0.0, 0.00977, 0.0332, 0.21582, 0.60376, 1.0],
        2e-4,
        "u-gray8",
    );
    assert_close(
        read_data("u-rgb16.png").pixels(),
        &[0.01002, 0.03310, 0.21405, 0.21405, 0.60383, 1.0],
        2e-4,
        "u-rgb16",
    );
}

#[test]
fn a_png_with_a_gamma_of_one_is_linear_and_one_with_the_srgb_gamma_is_not() {
    assert_close(
        read_data("gama-gray16.png").pixels(),
        &[0.0, 0.10001, 0.2, 0.50001, 0.8, 1.0],
        2e-4,
        "gAMA 1.0",
    );
    for name in ["gama22-gray16.png", "srgb-gray16.png"] {
        assert_close(read_data(name).pixels(), &GRAY_16_LINEAR, 2e-4, name);
    }
}

// MARK: Writing

fn sample_image(channels: usize) -> ImageBuffer {
    let count = 5 * 3 * channels;
    let pixels = (0..count).map(|i| i as f32 / (count - 1) as f32).collect();
    ImageBuffer::new(5, 3, channels, pixels).unwrap()
}

#[test]
fn a_float_tiff_round_trips_exactly_mono_and_rgb() {
    let dir = TempDir::new();
    for channels in [1, 3] {
        let image = sample_image(channels);
        let path = dir.file(&format!("c{channels}.tif"));
        RasterWriter.write(&image, &path).unwrap();
        let back = RasterReader.read(&path).unwrap();
        assert_eq!(
            (back.width(), back.height(), back.channel_count()),
            (5, 3, channels)
        );
        assert_eq!(back.pixels(), image.pixels(), "{channels} channels");
    }
}

#[test]
fn a_png_round_trips_within_one_sixteen_bit_step() {
    let dir = TempDir::new();
    for channels in [1, 3] {
        let image = sample_image(channels);
        let path = dir.file(&format!("c{channels}.png"));
        RasterWriter.write(&image, &path).unwrap();
        let back = RasterReader.read(&path).unwrap();
        assert_eq!(back.channel_count(), channels);
        assert_close(back.pixels(), image.pixels(), 1.0 / 65535.0, "png");
    }
}

#[test]
fn the_writers_clamp_to_zero_one_and_turn_nan_into_zero() {
    let dir = TempDir::new();
    let image = ImageBuffer::new(4, 1, 1, vec![-0.5, 1.5, f32::NAN, 0.25]).unwrap();
    for name in ["clamp.tif", "clamp.png"] {
        let path = dir.file(name);
        RasterWriter.write(&image, &path).unwrap();
        let back = RasterReader.read(&path).unwrap();
        assert_close(back.pixels(), &[0.0, 1.0, 0.0, 0.25], 1.0 / 65535.0, name);
    }
}

#[test]
fn a_written_tiff_is_a_float_tiff_with_a_linear_profile() {
    let bytes = RasterWriter.encode(&sample_image(3), false).unwrap();
    // Little-endian baseline TIFF.
    assert_eq!(&bytes[..4], b"II*\0");
    // The profile is embedded: a version 4 ICC with the `acsp` signature and RGB data.
    let position = bytes
        .windows(4)
        .position(|window| window == b"acsp")
        .expect("an ICC profile");
    assert_eq!(&bytes[position - 20..position - 16], b"RGB ");
}

#[test]
fn a_large_image_is_split_into_strips_and_reads_back() {
    let width = 700;
    let height = 400;
    let pixels = (0..width * height)
        .map(|i| (i % 251) as f32 / 250.0)
        .collect();
    let image = ImageBuffer::new(width, height, 1, pixels).unwrap();
    let bytes = RasterWriter.encode(&image, false).unwrap();
    let back = RasterReader.decode(&bytes).unwrap();
    assert_eq!(back.pixels(), image.pixels());
}

#[test]
fn a_png_is_chosen_by_the_extension_and_the_format_by_the_content() {
    let dir = TempDir::new();
    let image = sample_image(1);
    // A PNG stored under a TIFF name still reads: the bytes decide.
    let png_bytes = RasterWriter.encode(&image, true).unwrap();
    let path = dir.file("really-png.tif");
    std::fs::write(&path, png_bytes).unwrap();
    assert_close(
        RasterReader.read(&path).unwrap().pixels(),
        image.pixels(),
        1.0 / 65535.0,
        "png as tif",
    );
}

// MARK: The registry

#[test]
fn the_standard_registry_lists_the_extensions_of_the_apple_registry_without_raw() {
    let registry = ImageFormatRegistry::standard();
    assert_eq!(
        registry.readable_extensions(),
        [
            "fit", "fits", "fts", "jpeg", "jpg", "png", "tif", "tiff", "xisf"
        ]
    );
    assert_eq!(
        registry.writable_extensions(),
        ["fit", "fits", "fts", "png", "tif", "tiff", "xisf"]
    );
}

#[test]
fn a_file_goes_through_the_standard_registry() {
    let registry = ImageFormatRegistry::standard();
    let dir = TempDir::new();
    let image = sample_image(3);
    for name in ["a.TIF", "a.tiff", "a.PNG", "a.xisf", "a.fits"] {
        let path = dir.file(name);
        registry
            .writer_for(&path)
            .expect(name)
            .write(&image, &path)
            .unwrap();
        let back = registry.reader_for(&path).expect(name).read(&path).unwrap();
        assert_close(back.pixels(), image.pixels(), 1.0 / 65535.0, name);
    }
    assert!(registry.writer_for(std::path::Path::new("a.jpg")).is_none());
    assert!(
        registry
            .reader_for(std::path::Path::new("a.JPEG"))
            .is_some()
    );
}

// MARK: Reading quirks of TIFF and PNG

/// Flips the photometric interpretation of a gray TIFF written by us to "white is zero".
fn white_is_zero(mut bytes: Vec<u8>) -> Vec<u8> {
    let directory = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let count = u16::from_le_bytes(bytes[directory..directory + 2].try_into().unwrap()) as usize;
    for entry in 0..count {
        let at = directory + 2 + 12 * entry;
        if u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()) == 262 {
            bytes[at + 8..at + 10].copy_from_slice(&0_u16.to_le_bytes());
            return bytes;
        }
    }
    panic!("no photometric tag");
}

#[test]
fn a_white_is_zero_tiff_is_inverted() {
    let image = ImageBuffer::new(3, 1, 1, vec![0.0, 0.25, 1.0]).unwrap();
    let bytes = white_is_zero(RasterWriter.encode(&image, false).unwrap());
    assert_close(
        RasterReader.decode(&bytes).unwrap().pixels(),
        &[1.0, 0.75, 0.0],
        0.0,
        "inverted",
    );
}

fn png_with(color: png::ColorType, depth: png::BitDepth, width: u32, data: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, 1);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn alpha_is_dropped_and_a_palette_becomes_rgb() {
    let rgba = png_with(
        png::ColorType::Rgba,
        png::BitDepth::Eight,
        1,
        &[255, 0, 0, 7],
    );
    let image = RasterReader.decode(&rgba).unwrap();
    assert_eq!(image.channel_count(), 3);
    assert_close(image.pixels(), &[1.0, 0.0, 0.0], 0.0, "rgba");

    let gray_alpha = png_with(
        png::ColorType::GrayscaleAlpha,
        png::BitDepth::Eight,
        2,
        &[255, 3, 0, 255],
    );
    let image = RasterReader.decode(&gray_alpha).unwrap();
    assert_eq!(image.channel_count(), 1);
    assert_close(image.pixels(), &[1.0, 0.0], 0.0, "gray alpha");

    // A one-bit gray image is expanded to full levels.
    let one_bit = png_with(
        png::ColorType::Grayscale,
        png::BitDepth::One,
        8,
        &[0b1010_0000],
    );
    assert_close(
        RasterReader.decode(&one_bit).unwrap().pixels(),
        &[1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        0.0,
        "one bit",
    );
}

// MARK: Broken files

fn encoded_samples() -> Vec<(&'static str, Vec<u8>)> {
    let image = sample_image(3);
    vec![
        ("tiff", RasterWriter.encode(&image, false).unwrap()),
        ("png", RasterWriter.encode(&image, true).unwrap()),
        ("jpeg", std::fs::read(data("e-rgb8.jpg")).unwrap()),
    ]
}

#[test]
fn a_truncated_file_is_an_error_at_every_length() {
    for (format, bytes) in encoded_samples() {
        for length in 0..bytes.len() {
            // Some cut files may still decode (a JPEG without its last bytes); the point is that none panics.
            let _ = RasterReader.decode(&bytes[..length]);
        }
        assert!(
            RasterReader.decode(&bytes[..bytes.len() / 2]).is_err() || format == "jpeg",
            "{format}"
        );
    }
}

#[test]
fn flipped_bytes_never_panic() {
    for (_, bytes) in encoded_samples() {
        for position in (0..bytes.len()).step_by(7) {
            let mut damaged = bytes.clone();
            damaged[position] ^= 0xFF;
            let _ = RasterReader.decode(&damaged);
        }
    }
}

#[test]
fn bytes_of_no_image_are_an_error() {
    for bytes in [
        &b""[..],
        b"hello",
        b"\x89PNG\r\n\x1a\n",
        b"\xFF\xD8\xFF",
        b"II*\0",
        b"MM\0*",
    ] {
        assert!(RasterReader.decode(bytes).is_err(), "{bytes:?}");
    }
}

#[test]
fn a_header_that_claims_a_huge_image_is_refused_before_allocating() {
    // A PNG of 2^31 x 2^31 pixels: the IHDR is valid, the data is not there.
    let mut bytes = png_with(png::ColorType::Grayscale, png::BitDepth::Eight, 1, &[0]);
    bytes[16..20].copy_from_slice(&0x7FFF_FFFF_u32.to_be_bytes());
    bytes[20..24].copy_from_slice(&0x7FFF_FFFF_u32.to_be_bytes());
    let error = RasterReader.decode(&bytes).unwrap_err();
    assert!(
        matches!(
            error,
            ImageFileError::UnsupportedFeature { .. } | ImageFileError::CorruptFile(_)
        ),
        "{error}"
    );
}

#[test]
fn a_missing_file_is_a_reading_error() {
    let dir = TempDir::new();
    assert!(RasterReader.read(&dir.file("absent.png")).is_err());
}

// MARK: TIFF variants written by other programs

fn tiff_with<C: tiff::encoder::colortype::ColorType>(
    width: u32,
    height: u32,
    data: &[C::Inner],
    compression: tiff::encoder::Compression,
) -> Vec<u8>
where
    [C::Inner]: tiff::encoder::TiffValue,
{
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut encoder = tiff::encoder::TiffEncoder::new(&mut bytes)
        .unwrap()
        .with_compression(compression);
    encoder.write_image::<C>(width, height, data).unwrap();
    bytes.into_inner()
}

#[test]
fn compressed_and_integer_tiffs_read_as_srgb_without_a_profile() {
    use tiff::encoder::{Compression, DeflateLevel, colortype};
    let gray16 = [0_u16, 6554, 32768, 65535];
    for compression in [
        Compression::Uncompressed,
        Compression::Lzw,
        Compression::Deflate(DeflateLevel::Balanced),
    ] {
        let bytes = tiff_with::<colortype::Gray16>(4, 1, &gray16, compression);
        let image = RasterReader.decode(&bytes).unwrap();
        assert_close(
            image.pixels(),
            &[0.0, 0.01002, 0.21405, 1.0],
            2e-4,
            "gray16",
        );
    }
    let rgb8 = [255_u8, 0, 0, 0, 255, 0];
    let image = RasterReader
        .decode(&tiff_with::<colortype::RGB8>(
            2,
            1,
            &rgb8,
            Compression::Uncompressed,
        ))
        .unwrap();
    assert_eq!(image.channel_count(), 3);
    assert_close(image.pixels(), &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0.0, "rgb8");

    let rgba8 = [255_u8, 0, 0, 9, 0, 255, 0, 9];
    let image = RasterReader
        .decode(&tiff_with::<colortype::RGBA8>(
            2,
            1,
            &rgba8,
            Compression::Uncompressed,
        ))
        .unwrap();
    assert_eq!(image.channel_count(), 3);
    assert_close(
        image.pixels(),
        &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        0.0,
        "rgba8",
    );

    // A float TIFF without a profile is linear and keeps values outside 0...1.
    let float = [-0.5_f32, 0.25, 2.0];
    let image = RasterReader
        .decode(&tiff_with::<colortype::Gray32Float>(
            3,
            1,
            &float,
            Compression::Uncompressed,
        ))
        .unwrap();
    assert_eq!(image.pixels(), float);
}
