use crate::{
    Answer, Column, Field, Refusal, Rows, TableName, Tables, MAX_ANSWER_BYTES, MOST_COLUMNS,
    MOST_TABLES,
};
use nessa_databases_talk::{is_a_name, MAX_CELL_CHARS, ROWS_IN_A_PART};

pub(crate) const ROOM_FOR_THE_REST: usize = 1024;
const ROOM_FOR_COLUMNS: usize = MAX_ANSWER_BYTES / 2;
const AROUND_A_FIELD: usize = 26;
const SMALLEST_FIELD: usize = AROUND_A_FIELD + 3;
const AROUND_A_COLUMN: usize = 90;

pub(crate) fn listed(mut tables: Vec<TableName>) -> Answer {
    let named = tables.len();
    tables.retain(|table| is_a_name(&table.name) && table.schema.as_deref().is_none_or(is_a_name));
    let mut left = MAX_ANSWER_BYTES - ROOM_FOR_THE_REST;
    let fits = tables
        .iter()
        .take(MOST_TABLES)
        .take_while(|table| {
            let schema = table.schema.as_deref().map_or(0, on_the_wire);
            let size = AROUND_A_FIELD + schema + on_the_wire(&table.name);
            let fits = size <= left;
            left = left.saturating_sub(size);
            fits
        })
        .count();
    let has_more = fits < named;
    tables.truncate(fits);
    Answer::Tables {
        tables: Tables { tables, has_more },
    }
}

pub(crate) struct Part {
    rows: Rows,
    left: usize,
}

impl Part {
    pub fn new(columns: Vec<Column>, sql: String, can_go_on: bool) -> Result<Self, Refusal> {
        let columns: Result<Vec<_>, _> = columns.into_iter().map(Column::that_fits).collect();
        let columns = columns?;
        let taken: usize = columns.iter().map(described).sum();
        if taken > ROOM_FOR_COLUMNS || columns.len() > MOST_COLUMNS {
            return Err(Refusal::query(
                "There are too many columns to show. Name the ones to look at in SQL.",
            ));
        }
        let taken = taken + on_the_wire(&sql) + ROOM_FOR_THE_REST;
        let left = MAX_ANSWER_BYTES.checked_sub(taken);
        let left = left.filter(|left| *left >= columns.len() * SMALLEST_FIELD);
        let left = left.ok_or_else(|| {
            Refusal::query("This SQL leaves no room for its answer. Make it shorter.")
        })?;
        Ok(Self {
            left,
            rows: Rows {
                columns,
                rows: Vec::new(),
                has_more: false,
                can_go_on,
                sql,
            },
        })
    }

    pub fn takes(&mut self, mut fields: Vec<Field>) -> bool {
        if self.rows.rows.is_empty() {
            let each = self.left / fields.len().max(1);
            if fields.iter().map(size).sum::<usize>() > self.left {
                fields.iter_mut().for_each(|field| cut_to(field, each));
            }
        }
        let size: usize = fields.iter().map(size).sum();
        let is_first = self.rows.rows.is_empty();
        if self.rows.rows.len() == ROWS_IN_A_PART || (size > self.left && !is_first) {
            self.rows.has_more = true;
            return false;
        }
        self.left = self.left.saturating_sub(size);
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

fn cut_to(field: &mut Field, room: usize) {
    let Some(text) = &mut field.text else {
        return;
    };
    let mut left = room.saturating_sub(SMALLEST_FIELD);
    let end = text.char_indices().find(|(at, letter)| {
        let size = on_the_wire(&text[*at..at + letter.len_utf8()]) - 3;
        let is_over = size > left;
        left = left.saturating_sub(size);
        is_over
    });
    if let Some((end, _)) = end {
        text.truncate(end);
        field.is_cut = true;
    }
}

fn size(field: &Field) -> usize {
    AROUND_A_FIELD + field.text.as_deref().map_or(0, on_the_wire)
}

fn described(column: &Column) -> usize {
    let points = column.points_to.as_ref();
    let words = [
        Some(column.name.as_str()),
        column.kind.as_deref(),
        points.and_then(|to| to.schema.as_deref()),
        points.map(|to| to.table.as_str()),
        points.map(|to| to.column.as_str()),
    ];
    AROUND_A_COLUMN + words.into_iter().flatten().map(on_the_wire).sum::<usize>()
}

pub(crate) fn on_the_wire(text: &str) -> usize {
    let escaped = |byte: u8| match byte {
        b'"' | b'\\' | b'\n' | b'\r' | b'\t' => 2,
        0..=0x1f => 6,
        _ => 1,
    };
    text.bytes().map(escaped).sum::<usize>() + 3
}
