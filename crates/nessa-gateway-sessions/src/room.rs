use nessa_product_values::SharedRefusal;
use nessa_protocol::protocol::{OutgoingMessage, ResponseFrame, MAX_PAYLOAD_BYTES};
use serde::Serialize;

pub(crate) struct Room {
    left: usize,
}

impl Room {
    pub(crate) fn beside<T: Serialize>(frame: &str, answer: &T) -> Result<Self, SharedRefusal> {
        let taken = ResponseFrame::success(frame, answer)
            .map(OutgoingMessage::Response)
            .and_then(|message| message.to_wire_text())
            .map_err(|_| SharedRefusal::Unavailable)?
            .len();
        (MAX_PAYLOAD_BYTES as usize)
            .checked_sub(taken)
            .map(|left| Self { left })
            .ok_or(SharedRefusal::TooLarge)
    }

    pub(crate) fn holds(&self, bytes: usize) -> bool {
        bytes <= self.left
    }

    pub(crate) fn takes<T: Serialize>(
        &mut self,
        row: &T,
        around: usize,
    ) -> Result<bool, SharedRefusal> {
        Ok(self.takes_bytes(around.saturating_add(bytes_of(row)?)))
    }

    pub(crate) fn takes_bytes(&mut self, bytes: usize) -> bool {
        let fits = self.holds(bytes);
        if fits {
            self.left -= bytes;
        }
        fits
    }
}

pub(crate) fn bytes_of<T: Serialize>(row: &T) -> Result<usize, SharedRefusal> {
    serde_json::to_string(row)
        .map(|text| text.len())
        .map_err(|_| SharedRefusal::Unavailable)
}

pub(crate) struct Rows<T> {
    rest: std::vec::IntoIter<T>,
    pub(crate) kept: Vec<T>,
    pub(crate) cut: bool,
    follows_another: bool,
}

impl<T: Serialize> Rows<T> {
    pub(crate) fn of(rows: &mut Vec<T>) -> Self {
        Self {
            rest: std::mem::take(rows).into_iter(),
            kept: Vec::new(),
            cut: false,
            follows_another: false,
        }
    }

    pub(crate) fn after_another(self) -> Self {
        Self {
            follows_another: true,
            ..self
        }
    }

    pub(crate) fn peek(&self) -> Option<&T> {
        self.rest.as_slice().first()
    }

    pub(crate) fn take_next(&mut self, room: &mut Room) -> Result<bool, SharedRefusal> {
        let Some(row) = self.rest.next() else {
            return Ok(false);
        };
        let comma = usize::from(self.follows_another || !self.kept.is_empty());
        if room.takes(&row, comma)? {
            self.kept.push(row);
            return Ok(true);
        }
        self.cut = true;
        self.rest = Vec::new().into_iter();
        Ok(false)
    }
}
