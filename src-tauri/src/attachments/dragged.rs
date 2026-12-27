use std::sync::{Arc, Mutex};

use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DraggedText {
    pub plain: String,
    pub uri_list: String,
    pub html: String,
}

impl DraggedText {
    pub(super) fn is_empty(&self) -> bool {
        self.plain.is_empty() && self.uri_list.is_empty() && self.html.is_empty()
    }
}

pub trait DraggedContent: Send + Sync {
    fn entered(&self) -> DraggedText;
}

pub struct DragBoard {
    reader: Arc<dyn Fn() -> DraggedText + Send + Sync>,
    held: Mutex<DraggedText>,
}

impl DragBoard {
    pub fn entering(&self) {
        *self.held.lock().expect("the drag board") = (self.reader)();
    }

    pub fn left(&self) {
        *self.held.lock().expect("the drag board") = DraggedText::default();
    }
}

impl DraggedContent for DragBoard {
    fn entered(&self) -> DraggedText {
        self.held.lock().expect("the drag board").clone()
    }
}

impl DragBoard {
    pub(super) fn reading(reader: impl Fn() -> DraggedText + Send + Sync + 'static) -> Self {
        Self {
            reader: Arc::new(reader),
            held: Mutex::new(DraggedText::default()),
        }
    }
}

pub fn drag_board() -> Arc<DragBoard> {
    Arc::new(DragBoard::reading(platform::dragged_text))
}

#[cfg(target_os = "macos")]
mod platform {
    use super::DraggedText;
    use objc2_app_kit::{
        NSPasteboard, NSPasteboardTypeHTML, NSPasteboardTypeString, NSPasteboardTypeURL,
    };

    pub(super) fn dragged_text() -> DraggedText {
        unsafe {
            let board = NSPasteboard::pasteboardWithName(objc2_app_kit::NSPasteboardNameDrag);
            let read = |kind| {
                board
                    .stringForType(kind)
                    .map(|value| value.to_string())
                    .unwrap_or_default()
            };
            DraggedText {
                plain: read(NSPasteboardTypeString),
                uri_list: read(NSPasteboardTypeURL),
                html: read(NSPasteboardTypeHTML),
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::DraggedText;

    pub(super) fn dragged_text() -> DraggedText {
        DraggedText::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(answers: DraggedText) -> DragBoard {
        DragBoard::reading(move || answers.clone())
    }

    fn prose() -> DraggedText {
        DraggedText {
            plain: "some prose".to_string(),
            uri_list: String::new(),
            html: "<p>some prose</p>".to_string(),
        }
    }

    #[test]
    fn a_drop_reads_what_was_there_when_the_drag_entered() {
        let board = board(prose());

        assert_eq!(board.entered(), DraggedText::default());
        board.entering();
        assert_eq!(board.entered(), prose());
    }

    #[test]
    fn a_drag_that_left_leaves_nothing_behind() {
        let board = board(prose());
        board.entering();

        board.left();

        assert_eq!(board.entered(), DraggedText::default());
        assert!(board.entered().is_empty());
    }

    #[test]
    fn a_second_drag_replaces_what_the_first_was_carrying() {
        let first = board(prose());
        first.entering();
        let second = board(DraggedText {
            plain: "different".to_string(),
            ..DraggedText::default()
        });

        second.entering();

        assert_eq!(second.entered().plain, "different");
        assert!(second.entered().html.is_empty());
    }

    #[test]
    fn a_drag_carrying_nothing_says_so() {
        assert!(DraggedText::default().is_empty());
        assert!(!prose().is_empty());
        assert!(!DraggedText {
            uri_list: "https://example.com/".to_string(),
            ..DraggedText::default()
        }
        .is_empty());
    }
}
