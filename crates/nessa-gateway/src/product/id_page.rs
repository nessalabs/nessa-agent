use super::socket::success;
use nessa_protocol::protocol::MAX_PAYLOAD_BYTES;
use serde::Serialize;
use serde_json::json;

pub(super) fn page<T: Serialize>(
    request_id: &str,
    field: &str,
    rows: Vec<(String, T)>,
    after: Option<&str>,
    max_rows: usize,
) -> Result<(Vec<T>, Option<String>), &'static str> {
    let empty = success(request_id, &json!({(field): []})).to_wire_text();
    let empty = empty.map_err(|_| "internal_error")?.len();
    let room = (MAX_PAYLOAD_BYTES as usize).saturating_sub(empty);
    nessa_gateway_frame::page(rows, after, max_rows, room).ok_or("response_too_large")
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
