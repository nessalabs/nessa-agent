use super::DirectoryEntry;
use serde_json::{json, Value};

pub fn fits_in(room: usize, value: &Value) -> bool {
    serde_json::to_string(value).is_ok_and(|text| text.len() <= room)
}

pub fn most_that_fits(mut low: usize, mut high: usize, fits: impl Fn(usize) -> bool) -> usize {
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        if fits(middle) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

pub fn listed_page(room: usize, entries: &[DirectoryEntry], after: Option<&str>) -> Value {
    let start = after.map_or(0, |after| {
        entries.partition_point(|entry| entry.name.as_str() <= after)
    });
    let rest = &entries[start..];
    let page = |count: usize| {
        json!({
            "entries": rest[..count]
                .iter()
                .map(|entry| json!({
                    "name": entry.name,
                    "kind": if entry.directory { "folder" } else if entry.file { "file" } else { "other" },
                }))
                .collect::<Vec<_>>(),
            "after": (count < rest.len()).then(|| {
                rest[..count]
                    .last()
                    .map_or(after.unwrap_or_default(), |entry| entry.name.as_str())
            }),
        })
    };
    page(most_that_fits(0, rest.len(), |count| {
        fits_in(room, &page(count))
    }))
}

pub fn read_page(room: usize, text: &str, offset: usize, base: &Value) -> Result<Value, String> {
    if !text.is_char_boundary(offset) {
        return Err("bad_offset".to_owned());
    }
    let boundary = |mut end: usize| {
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        end
    };
    let page = |end: usize| {
        let end = boundary(end);
        let mut page = base.clone();
        page["content"] = json!(&text[offset..end]);
        page["offset"] = json!(offset);
        page["bytes"] = json!(text.len());
        page["next"] = json!((end < text.len()).then_some(end));
        page
    };
    Ok(page(most_that_fits(offset, text.len(), |end| {
        fits_in(room, &page(end))
    })))
}
