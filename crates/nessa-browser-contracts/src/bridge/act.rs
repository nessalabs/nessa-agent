//! Act steps. The batch is the whole list the host will run, up to the cap.

use std::num::NonZeroI32;

use crate::caps::{MAX_ACT_STEPS, MAX_KEY_BYTES, MAX_SELECT_BYTES, MAX_TYPE_BYTES};

/// Why an act step or batch was rejected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActError {
    /// A text, key, or select value is empty, too long, or contains a NUL.
    Field,
    /// The batch is empty or longer than the cap.
    Batch,
}

/// One step in an act batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActStep {
    /// Click the numbered element from the last read.
    Click {
        /// The element number, from 1.
        element: u32,
    },
    /// Type `text` into the numbered element.
    Type {
        /// The element number, from 1.
        element: u32,
        /// The characters to type.
        text: String,
    },
    /// Press a key.
    Press {
        /// The key name.
        key: String,
    },
    /// Scroll vertically. Positive is down.
    Scroll {
        /// Pixels to scroll. Zero is not a scroll.
        delta_y: NonZeroI32,
    },
    /// Choose `value` in the numbered element.
    Select {
        /// The element number, from 1.
        element: u32,
        /// The option value.
        value: String,
    },
    /// Wait until the document has loaded.
    WaitForLoad,
}

impl ActStep {
    /// Click element `element`. The number starts at 1.
    pub fn click(element: u32) -> Result<Self, ActError> {
        nonzero_element(element).map(|element| Self::Click { element })
    }

    /// Type `text` into element `element`.
    pub fn type_text(element: u32, text: &str) -> Result<Self, ActError> {
        let element = nonzero_element(element)?;
        let text = field(text, MAX_TYPE_BYTES, false)?;
        Ok(Self::Type { element, text })
    }

    /// Press `key`.
    pub fn press(key: &str) -> Result<Self, ActError> {
        Ok(Self::Press {
            key: field(key, MAX_KEY_BYTES, false)?,
        })
    }

    /// Scroll by `delta_y` pixels. Zero is rejected.
    pub fn scroll(delta_y: i32) -> Result<Self, ActError> {
        NonZeroI32::new(delta_y)
            .map(|delta_y| Self::Scroll { delta_y })
            .ok_or(ActError::Field)
    }

    /// Select `value` in element `element`.
    pub fn select(element: u32, value: &str) -> Result<Self, ActError> {
        let element = nonzero_element(element)?;
        let value = field(value, MAX_SELECT_BYTES, false)?;
        Ok(Self::Select { element, value })
    }
}

fn nonzero_element(element: u32) -> Result<u32, ActError> {
    if element == 0 {
        Err(ActError::Field)
    } else {
        Ok(element)
    }
}

fn field(text: &str, max: usize, allow_empty: bool) -> Result<String, ActError> {
    if text.len() > max || text.chars().any(|character| character == '\0') {
        return Err(ActError::Field);
    }
    if !allow_empty && text.is_empty() {
        return Err(ActError::Field);
    }
    Ok(text.to_string())
}

/// The steps of one act, and whether to read the page after they run.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActBatch {
    steps: Vec<ActStep>,
    read_after: bool,
}

impl ActBatch {
    /// A non-empty batch of at most [`MAX_ACT_STEPS`] steps.
    pub fn try_new(steps: Vec<ActStep>, read_after: bool) -> Result<Self, ActError> {
        if steps.is_empty() || steps.len() > MAX_ACT_STEPS {
            return Err(ActError::Batch);
        }
        Ok(Self { steps, read_after })
    }

    /// The steps, in order.
    pub fn steps(&self) -> &[ActStep] {
        &self.steps
    }

    /// Whether the host should read the page after the steps.
    pub fn read_after(&self) -> bool {
        self.read_after
    }
}
