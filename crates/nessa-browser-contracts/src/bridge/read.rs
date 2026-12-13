//! Capped page reads and screenshots.

use crate::caps::{
    MAX_ELEMENT_FIELD_BYTES, MAX_READ_ELEMENTS, MAX_READ_TEXT_BYTES, MAX_SCREENSHOT_BYTES,
    MAX_SCREENSHOT_LONG_EDGE_PX,
};
use crate::identity::DocumentToken;

/// Why a read or a screenshot was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    /// Text or an element field is over its cap, or a field contains a control character.
    Text,
    /// The element list is over its cap, not numbered from 1, or claims a remainder it did not fill.
    Elements,
    /// The image is empty, over the byte cap, or its edge or scale is outside the cap.
    Image,
}

/// Whether the read is the page or the change since the previous read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadShape {
    /// The page text and elements.
    Page,
    /// A diff the host computed. This crate does not define a patch format.
    Diff,
}

/// One numbered accessibility element.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessibilityElement {
    number: u32,
    role: String,
    name: String,
}

impl AccessibilityElement {
    /// Element `number` (from 1), with a non-empty role and a name.
    pub fn new(number: u32, role: &str, name: &str) -> Result<Self, ReadError> {
        if number == 0 || !field(role) || role.is_empty() || !field(name) {
            return Err(ReadError::Elements);
        }
        Ok(Self {
            number,
            role: role.to_string(),
            name: name.to_string(),
        })
    }

    /// The number an act step cites. Numbers in a read start at 1 and increase by one.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The accessible role.
    pub fn role(&self) -> &str {
        &self.role
    }

    /// The accessible name.
    pub fn name(&self) -> &str {
        &self.name
    }
}

fn field(text: &str) -> bool {
    text.len() <= MAX_ELEMENT_FIELD_BYTES && !text.chars().any(char::is_control)
}

/// A capped read of one document.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadResult {
    document: DocumentToken,
    shape: ReadShape,
    text: String,
    text_omitted_bytes: usize,
    elements: Vec<AccessibilityElement>,
    elements_omitted: usize,
}

impl ReadResult {
    /// Build a read that fits the caps.
    ///
    /// `text_omitted_bytes` is how much of the page text was left out.
    /// `elements_omitted` is how many elements were left out. A remainder of
    /// elements requires the returned list to be full.
    pub fn try_new(
        document: DocumentToken,
        shape: ReadShape,
        text: &str,
        text_omitted_bytes: usize,
        elements: Vec<AccessibilityElement>,
        elements_omitted: usize,
    ) -> Result<Self, ReadError> {
        if text.len() > MAX_READ_TEXT_BYTES || text.chars().any(|character| character == '\0') {
            return Err(ReadError::Text);
        }
        if elements.len() > MAX_READ_ELEMENTS {
            return Err(ReadError::Elements);
        }
        if elements_omitted > 0 && elements.len() != MAX_READ_ELEMENTS {
            return Err(ReadError::Elements);
        }
        for (index, element) in elements.iter().enumerate() {
            if element.number() != index as u32 + 1 {
                return Err(ReadError::Elements);
            }
        }
        Ok(Self {
            document,
            shape,
            text: text.to_string(),
            text_omitted_bytes,
            elements,
            elements_omitted,
        })
    }

    /// The document this read was taken from.
    pub fn document(&self) -> DocumentToken {
        self.document
    }

    /// Whether this is the page or a diff.
    pub fn shape(&self) -> ReadShape {
        self.shape
    }

    /// The returned text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Bytes of page text left out of [`Self::text`]. Zero means the text is whole.
    pub fn text_omitted_bytes(&self) -> usize {
        self.text_omitted_bytes
    }

    /// The numbered elements that fit.
    pub fn elements(&self) -> &[AccessibilityElement] {
        &self.elements
    }

    /// Elements left out. Zero means the list is whole.
    pub fn elements_omitted(&self) -> usize {
        self.elements_omitted
    }
}

/// Cut `text` and `elements` to the read caps. This is the one place a read is shortened.
pub fn present_read(
    document: DocumentToken,
    shape: ReadShape,
    text: &str,
    elements: &[AccessibilityElement],
) -> ReadResult {
    let (kept, text_omitted_bytes) = cap_text(text);
    let mut kept_elements = Vec::new();
    let elements_omitted = elements.len().saturating_sub(MAX_READ_ELEMENTS);
    for (index, element) in elements.iter().take(MAX_READ_ELEMENTS).enumerate() {
        kept_elements.push(
            AccessibilityElement::new(index as u32 + 1, element.role(), element.name())
                .expect("stored element fields fit"),
        );
    }
    ReadResult::try_new(
        document,
        shape,
        &kept,
        text_omitted_bytes,
        kept_elements,
        elements_omitted,
    )
    .expect("capped read fits")
}

fn cap_text(text: &str) -> (String, usize) {
    let without_nul: String = text
        .chars()
        .filter(|character| *character != '\0')
        .collect();
    let nul_bytes = text.len() - without_nul.len();
    if without_nul.len() <= MAX_READ_TEXT_BYTES {
        return (without_nul, nul_bytes);
    }
    let mut end = MAX_READ_TEXT_BYTES;
    while end > 0 && !without_nul.is_char_boundary(end) {
        end -= 1;
    }
    let kept = without_nul[..end].to_string();
    let omitted = without_nul.len() - kept.len() + nul_bytes;
    (kept, omitted)
}

/// Scale of a delivered screenshot, in thousandths. 1000 is the original size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScreenshotScale(u16);

impl ScreenshotScale {
    /// A scale from 1 to 1000 thousandths. Values above 1000 would enlarge the image.
    pub fn per_mille(value: u16) -> Result<Self, ReadError> {
        if (1..=1000).contains(&value) {
            Ok(Self(value))
        } else {
            Err(ReadError::Image)
        }
    }

    /// The scale in thousandths.
    pub const fn get(self) -> u16 {
        self.0
    }
}

/// A screenshot that already fits the byte and edge caps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScreenshotResult {
    bytes: Vec<u8>,
    width_px: u32,
    height_px: u32,
    scale: ScreenshotScale,
}

impl ScreenshotResult {
    /// Build a screenshot. Empty bytes, an edge of zero, an edge over the cap,
    /// a scale outside 1..=1000, or too many bytes is rejected. Bytes are not sliced.
    pub fn try_new(
        bytes: Vec<u8>,
        width_px: u32,
        height_px: u32,
        scale: ScreenshotScale,
    ) -> Result<Self, ReadError> {
        if bytes.is_empty() || bytes.len() > MAX_SCREENSHOT_BYTES {
            return Err(ReadError::Image);
        }
        if width_px == 0
            || height_px == 0
            || width_px > MAX_SCREENSHOT_LONG_EDGE_PX
            || height_px > MAX_SCREENSHOT_LONG_EDGE_PX
        {
            return Err(ReadError::Image);
        }
        Ok(Self {
            bytes,
            width_px,
            height_px,
            scale,
        })
    }

    /// The image bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Width in pixels.
    pub fn width_px(&self) -> u32 {
        self.width_px
    }

    /// Height in pixels.
    pub fn height_px(&self) -> u32 {
        self.height_px
    }

    /// The scale that was applied before this value was built.
    pub fn scale(&self) -> ScreenshotScale {
        self.scale
    }
}

/// Page text and elements, before a diff decides what to send.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageCapture {
    /// The page text, before the read cap.
    pub text: String,
    /// The elements, before the read cap.
    pub elements: Vec<AccessibilityElement>,
    /// Bytes the capture already left out. A non-zero value means the text is not the whole page.
    pub text_omitted: usize,
    /// Elements the capture already left out. A non-zero value means the list is not the whole page.
    pub elements_omitted: usize,
}

/// The read to send for `capture`.
///
/// A diff whose text and elements both match `baseline` sends neither. Any
/// other read sends the page. This function does not store `baseline`.
pub fn present_against(
    document: DocumentToken,
    shape: ReadShape,
    capture: &PageCapture,
    baseline: Option<&PageCapture>,
) -> ReadResult {
    let whole = |page: &PageCapture| page.text_omitted == 0 && page.elements_omitted == 0;
    let same = shape == ReadShape::Diff
        && whole(capture)
        && baseline.is_some_and(|prior| {
            whole(prior) && prior.text == capture.text && prior.elements == capture.elements
        });
    let body = if same {
        present_read(document, shape, "", &[])
    } else {
        present_read(document, shape, &capture.text, &capture.elements)
    };
    let elements_omitted =
        if capture.elements_omitted > 0 && body.elements().len() == MAX_READ_ELEMENTS {
            body.elements_omitted()
                .saturating_add(capture.elements_omitted)
        } else {
            body.elements_omitted()
        };
    ReadResult::try_new(
        body.document(),
        body.shape(),
        body.text(),
        body.text_omitted_bytes()
            .saturating_add(capture.text_omitted),
        body.elements().to_vec(),
        elements_omitted,
    )
    .expect("capped read fits")
}

/// `text` with control characters removed and cut to the element field cap.
pub fn clip_field(text: &str) -> String {
    let mut out = String::new();
    for character in text.chars() {
        if character.is_control() {
            continue;
        }
        if out.len() + character.len_utf8() > MAX_ELEMENT_FIELD_BYTES {
            break;
        }
        out.push(character);
    }
    out
}

/// An element whose role and name fit the field cap.
///
/// An empty role becomes `generic`. [`present_read`] renumbers.
pub fn clipped_element(role: &str, name: &str) -> AccessibilityElement {
    let role = clip_field(role);
    let role = if role.is_empty() {
        "generic".to_string()
    } else {
        role
    };
    AccessibilityElement::new(1, &role, &clip_field(name)).expect("clipped element fields fit")
}
