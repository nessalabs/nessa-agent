use crate::{Answer, Field, Rows, MAX_ANSWER_BYTES};
use nessa_databases_core::{MAX_CELL_CHARS, ROWS_IN_A_PART};

const ROOM_FOR_THE_REST: usize = 64 * 1024;

pub(crate) struct Part {
    rows: Rows,
    left: usize,
}

impl Part {
    pub fn new(columns: Vec<String>, sql: String, can_go_on: bool) -> Self {
        let taken: usize = columns.iter().map(|one| on_the_wire(one)).sum();
        let taken = taken + on_the_wire(&sql) + ROOM_FOR_THE_REST;
        Self {
            left: MAX_ANSWER_BYTES.saturating_sub(taken),
            rows: Rows {
                columns,
                rows: Vec::new(),
                has_more: false,
                can_go_on,
                sql,
            },
        }
    }

    pub fn takes(&mut self, fields: Vec<Field>) -> bool {
        let size: usize = fields.iter().map(size).sum();
        if self.rows.rows.len() == ROWS_IN_A_PART || size > self.left {
            self.rows.has_more = true;
            return false;
        }
        self.left -= size;
        self.rows.rows.push(fields);
        true
    }

    pub fn answer(self) -> Answer {
        Answer::Rows { rows: self.rows }
    }
}

pub(crate) fn field(text: Option<&str>) -> Field {
    let end = text.and_then(|text| text.char_indices().nth(MAX_CELL_CHARS));
    Field {
        text: text.map(|text| end.map_or(text, |(end, _)| &text[..end]).into()),
        is_cut: end.is_some(),
    }
}

fn size(field: &Field) -> usize {
    32 + field.text.as_deref().map_or(4, on_the_wire)
}

fn on_the_wire(text: &str) -> usize {
    let escaped = |byte: u8| match byte {
        0..=0x1f => 6,
        b'"' | b'\\' => 2,
        _ => 1,
    };
    text.bytes().map(escaped).sum::<usize>() + 3
}
