use super::socket::success;
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use serde::Serialize;
use serde_json::json;

pub(super) fn page<T: Serialize>(
    request_id: &str,
    field: &str,
    mut rows: Vec<(String, T)>,
    after: Option<&str>,
    max_rows: usize,
) -> Result<(Vec<T>, Option<String>), &'static str> {
    if let Some(after) = after {
        rows.retain(|(key, _)| key.as_str() > after);
    }
    rows.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    let mut bytes = success(request_id, &json!({(field): []}))
        .to_wire_text()
        .map_err(|_| "internal_error")?
        .len();
    let mut page = Vec::new();
    let mut last = None;
    let mut rows = rows.into_iter().peekable();
    while let Some((key, row)) = rows.next() {
        let row_bytes = serde_json::to_vec(&row)
            .map_err(|_| "internal_error")?
            .len();
        let next_bytes = if rows.peek().is_some() {
            r#","next":"#.len()
                + serde_json::to_vec(&key)
                    .map_err(|_| "internal_error")?
                    .len()
        } else {
            0
        };
        bytes += usize::from(!page.is_empty()) + row_bytes;
        if bytes + next_bytes > MAX_PAYLOAD_BYTES as usize {
            return last
                .map(|key| (page, Some(key)))
                .ok_or("response_too_large");
        }
        page.push(row);
        if page.len() == max_rows && rows.peek().is_some() {
            return Ok((page, Some(key)));
        }
        last = Some(key);
    }
    Ok((page, None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_limited_pages_resume_after_a_removed_key() {
        let rows = vec![("c".into(), 3), ("b".into(), 2), ("a".into(), 1)];
        let (values, next) = page("id", "rows", rows.clone(), None, 2).unwrap();
        assert_eq!(values, [1, 2]);
        assert_eq!(next.as_deref(), Some("b"));
        let remaining = rows.into_iter().filter(|(_, value)| *value != 2).collect();
        assert_eq!(
            page("id", "rows", remaining, next.as_deref(), 2).unwrap(),
            (vec![3], None)
        );
    }

    #[test]
    fn exactly_a_page_is_complete_and_an_indivisible_oversized_row_is_refused() {
        assert_eq!(
            page("id", "rows", vec![("a".into(), 1)], None, 1).unwrap(),
            (vec![1], None)
        );
        let rows = vec![("a".into(), "x".repeat(MAX_PAYLOAD_BYTES as usize))];
        assert_eq!(
            page("id", "rows", rows, None, 1000).unwrap_err(),
            "response_too_large"
        );
    }

    #[test]
    fn escaped_rows_and_cursor_fit_the_real_frame() {
        let large = "\n".repeat(MAX_PAYLOAD_BYTES as usize / 4);
        let rows = vec![("\"a".to_owned(), large.clone()), ("\"b".to_owned(), large)];
        let (entries, next) = page("id", "rows", rows, None, 1000).unwrap();
        assert_eq!(next.as_deref(), Some("\"a"));
        let text = success("id", &json!({"rows":entries, "next":next}))
            .to_wire_text()
            .unwrap();
        assert!(text.len() <= MAX_PAYLOAD_BYTES as usize);
    }
}
