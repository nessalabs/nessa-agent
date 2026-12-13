//! Fit a screenshot to the bridge caps, then refuse one that still does not.

use std::io::Cursor;

use nessa_images::{normalize, Encoding, Limits};

use super::{ReadError, ScreenshotResult, ScreenshotScale};
use crate::caps::{MAX_SCREENSHOT_BYTES, MAX_SCREENSHOT_LONG_EDGE_PX};

/// A screenshot that already fits, and the media type of its bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FittedScreenshot {
    image: ScreenshotResult,
    mime: &'static str,
    changed: bool,
}

impl FittedScreenshot {
    /// The fitted image.
    pub fn image(&self) -> &ScreenshotResult {
        &self.image
    }

    /// `image/png` or `image/jpeg`.
    pub fn mime(&self) -> &'static str {
        self.mime
    }

    /// Whether fitting had to scale or re-encode the input.
    pub fn changed(&self) -> bool {
        self.changed
    }
}

fn limits() -> Limits {
    Limits::new(
        vec![Encoding::Png, Encoding::Jpeg],
        MAX_SCREENSHOT_BYTES as u64,
        MAX_SCREENSHOT_LONG_EDGE_PX,
    )
    .expect("screenshot limits accept png or jpeg")
}

fn source_long_edge(bytes: &[u8]) -> Result<u32, ReadError> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| ReadError::Image)?;
    let (width, height) = reader.into_dimensions().map_err(|_| ReadError::Image)?;
    Ok(width.max(height))
}

/// Decode `bytes` and return an image inside the screenshot caps.
///
/// An empty input, a non-image, or an image that cannot be fitted is
/// [`ReadError::Image`]. The returned bytes are the fitted image, never a
/// prefix of an image that did not fit.
pub fn fit_screenshot(bytes: &[u8]) -> Result<FittedScreenshot, ReadError> {
    if bytes.is_empty() {
        return Err(ReadError::Image);
    }
    let source_long = source_long_edge(bytes)?;
    if source_long == 0 {
        return Err(ReadError::Image);
    }
    let normalized = normalize(bytes, &limits()).map_err(|_| ReadError::Image)?;
    let mime = match normalized.encoding {
        Encoding::Png => "image/png",
        Encoding::Jpeg => "image/jpeg",
        _ => return Err(ReadError::Image),
    };
    let out_long = normalized.width.max(normalized.height).max(1);
    let per_mille = if normalized.changed {
        u16::try_from((u64::from(out_long) * 1000 / u64::from(source_long)).clamp(1, 1000))
            .unwrap_or(1)
    } else {
        1000
    };
    let scale = ScreenshotScale::per_mille(per_mille)?;
    let image =
        ScreenshotResult::try_new(normalized.bytes, normalized.width, normalized.height, scale)?;
    Ok(FittedScreenshot {
        image,
        mime,
        changed: normalized.changed,
    })
}

/// `bytes` that already fit. An image that still needs scaling or re-encoding is rejected.
pub fn accept_screenshot(bytes: &[u8]) -> Result<FittedScreenshot, ReadError> {
    let fitted = fit_screenshot(bytes)?;
    if fitted.changed {
        Err(ReadError::Image)
    } else {
        Ok(fitted)
    }
}
