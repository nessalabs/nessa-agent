use super::*;
use crate::application::{ImageNormalizer, NormalizeError};
use image::{Rgba, RgbaImage};
use nessa_images::DecodedImage;

const HEIC: [u8; 16] = [
    0, 0, 0, 24, b'f', b't', b'y', b'p', b'h', b'e', b'i', b'c', 0, 0, 0, 0,
];

struct Refusing;
impl PlatformDecoder for Refusing {
    fn decode(&self, _: &[u8], _: u32) -> Result<DecodedImage, Error> {
        Err(Error::UnsupportedEncoding)
    }
}
static REFUSING: Refusing = Refusing;

struct Oversized;
impl PlatformDecoder for Oversized {
    fn decode(&self, _: &[u8], _: u32) -> Result<DecodedImage, Error> {
        Ok(DecodedImage {
            pixels: RgbaImage::from_fn(900, 600, |x, y| {
                Rgba([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8, 255])
            }),
        })
    }
}
static OVERSIZED: Oversized = Oversized;

struct Panicking;
impl PlatformDecoder for Panicking {
    fn decode(&self, _: &[u8], _: u32) -> Result<DecodedImage, Error> {
        panic!("the system decoder stopped")
    }
}
static PANICKING: Panicking = Panicking;

struct Fixed(Option<ImageInputLimits>);
impl ModelImageLimits for Fixed {
    fn image_limits(&self, _: &ImageModel) -> Option<ImageInputLimits> {
        self.0.clone()
    }
}

fn limited(
    model: Option<&ImageInputLimits>,
    platform: Option<&'static dyn PlatformDecoder>,
) -> ModelImageNormalizer {
    ModelImageNormalizer::new(Arc::new(Fixed(model.cloned())), platform)
}

fn image_model() -> ImageModel {
    ImageModel::new(nessa_types::agents::AgentId::CLAUDE, "claude-sonnet-5")
}

fn fitting(model: &ImageInputLimits) -> ModelImageNormalizer {
    limited(Some(model), None)
}

fn model(
    media_types: Vec<ImageMediaType>,
    max_encoded_bytes: u64,
    long_edge: u32,
) -> ImageInputLimits {
    ImageInputLimits::new(media_types, max_encoded_bytes, 8000, 2000, long_edge).unwrap()
}
fn claude() -> ImageInputLimits {
    use ImageMediaType::{Gif, Jpeg, Png, Webp};
    model(vec![Jpeg, Png, Gif, Webp], 5_000_000, 2576)
}

fn bitmap(width: u32, height: u32, mut pixel: impl FnMut() -> [u8; 3]) -> Vec<u8> {
    let row = (width * 3).div_ceil(4) * 4;
    let mut bytes = b"BM".to_vec();
    bytes.extend((54 + row * height).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(54_u32.to_le_bytes());
    bytes.extend(40_u32.to_le_bytes());
    bytes.extend(width.to_le_bytes());
    bytes.extend(height.to_le_bytes());
    bytes.extend(1_u16.to_le_bytes());
    bytes.extend(24_u16.to_le_bytes());
    bytes.extend([0; 24]);
    for _ in 0..height {
        for _ in 0..width {
            bytes.extend(pixel());
        }
        bytes.resize(bytes.len() + (row - width * 3) as usize, 0);
    }
    bytes
}
fn noise() -> impl FnMut() -> [u8; 3] {
    let mut state = 0x2545_f491_u32;
    move || {
        let mut channel = || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        };
        [channel(), channel(), channel()]
    }
}

const PNG_MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";

#[tokio::test]
async fn an_encoding_the_model_does_not_take_is_kept_as_one_it_does() {
    let kept = fitting(&claude())
        .normalize(&image_model(), bitmap(40, 20, || [10, 20, 30]))
        .await
        .unwrap();
    assert_eq!(kept.media_type, "image/png");
    assert!(kept.bytes.starts_with(PNG_MAGIC));

    let again = fitting(&claude())
        .normalize(&image_model(), kept.bytes.clone())
        .await
        .unwrap();
    assert_eq!(again, kept);
}

#[tokio::test]
async fn the_long_edge_kept_is_the_smaller_of_what_the_model_sees_and_the_many_image_ceiling() {
    let kept = fitting(&claude())
        .normalize(&image_model(), bitmap(2400, 10, || [1, 2, 3]))
        .await
        .unwrap();
    assert_eq!(
        &kept.bytes[16..24],
        [2000_u32.to_be_bytes(), 8_u32.to_be_bytes()].concat()
    );

    let standard = model(vec![ImageMediaType::Png], 5_000_000, 1568);
    let kept = fitting(&standard)
        .normalize(&image_model(), bitmap(2400, 10, || [1, 2, 3]))
        .await
        .unwrap();
    assert_eq!(kept.bytes[16..20], 1568_u32.to_be_bytes());
}

#[tokio::test]
async fn the_byte_limit_is_the_models_base64_limit_counted_in_stored_bytes() {
    let tight = model(
        vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        400_000,
        2576,
    );
    let kept = fitting(&tight)
        .normalize(&image_model(), bitmap(400, 400, noise()))
        .await
        .unwrap();
    assert_eq!(kept.media_type, "image/jpeg");
    assert!(kept.bytes.len() <= 300_000, "{}", kept.bytes.len());
    assert!(kept.bytes.len().div_ceil(3) * 4 <= 400_000);
}

#[tokio::test]
async fn refusals_are_typed_by_whether_the_image_or_its_size_is_the_problem() {
    let normalizer = fitting(&claude());
    for unreadable in [&b"not an image"[..], b"", b"%PDF-1.7"] {
        assert_eq!(
            normalizer
                .normalize(&image_model(), unreadable.to_vec())
                .await,
            Err(NormalizeError::Unsupported),
            "{unreadable:?}"
        );
    }
    let truncated = bitmap(400, 400, noise())[..1000].to_vec();
    assert_eq!(
        normalizer.normalize(&image_model(), truncated).await,
        Err(NormalizeError::Unsupported)
    );

    let tiny = model(vec![ImageMediaType::Png, ImageMediaType::Jpeg], 2_000, 2576);
    assert_eq!(
        fitting(&tiny)
            .normalize(&image_model(), bitmap(400, 400, noise()))
            .await,
        Err(NormalizeError::TooLarge)
    );
}

#[tokio::test]
async fn a_model_with_no_recorded_image_limits_is_offered_none_and_prepares_none() {
    let normalizer = limited(None, None);
    assert!(!normalizer.offers_images(&image_model()));
    assert_eq!(
        normalizer
            .normalize(&image_model(), bitmap(4, 4, || [0, 0, 0]))
            .await,
        Err(NormalizeError::NotOffered)
    );
    assert!(fitting(&claude()).offers_images(&image_model()));
}

#[test]
fn a_model_that_takes_neither_png_nor_jpeg_cannot_be_prepared_for() {
    let only_gif = model(vec![ImageMediaType::Gif], 5_000_000, 2576);
    assert!(fitted_limits(&only_gif).is_err());
    assert!(!fitting(&only_gif).offers_images(&image_model()));
}

#[tokio::test]
async fn an_encoding_only_the_system_reads_goes_to_the_decoder_composition_supplied() {
    assert_eq!(
        limited(Some(&claude()), None)
            .normalize(&image_model(), HEIC.to_vec())
            .await,
        Err(NormalizeError::Unsupported)
    );

    let normalizer = limited(Some(&claude()), Some(&OVERSIZED));
    let kept = normalizer
        .normalize(&image_model(), HEIC.to_vec())
        .await
        .unwrap();
    assert_eq!(kept.media_type, "image/jpeg");
    let decoded = image::load_from_memory(&kept.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (900, 600));

    let narrow = model(
        vec![ImageMediaType::Jpeg, ImageMediaType::Png],
        5_000_000,
        300,
    );
    let normalizer = limited(Some(&narrow), Some(&OVERSIZED));
    let kept = normalizer
        .normalize(&image_model(), HEIC.to_vec())
        .await
        .unwrap();
    let decoded = image::load_from_memory(&kept.bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (300, 200));
}

#[tokio::test]
async fn a_system_decoder_that_refuses_or_stops_is_this_uploads_failure_only() {
    let refusing = limited(Some(&claude()), Some(&REFUSING));
    assert_eq!(
        refusing.normalize(&image_model(), HEIC.to_vec()).await,
        Err(NormalizeError::Unsupported)
    );
    assert_eq!(
        refusing
            .normalize(&image_model(), bitmap(40, 20, || [10, 20, 30]))
            .await
            .unwrap()
            .media_type,
        "image/png"
    );

    let panicking = limited(Some(&claude()), Some(&PANICKING));
    assert_eq!(
        panicking.normalize(&image_model(), HEIC.to_vec()).await,
        Err(NormalizeError::Failed)
    );
    assert_eq!(
        panicking
            .normalize(&image_model(), bitmap(40, 20, || [10, 20, 30]))
            .await
            .unwrap()
            .media_type,
        "image/png"
    );
}
