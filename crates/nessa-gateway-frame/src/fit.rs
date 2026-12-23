use serde::Serialize;

pub fn fit<T: Serialize>(listed: Vec<T>, most: usize, room: usize) -> (Vec<T>, bool) {
    let total = listed.len();
    let mut used = 0;
    let kept: Vec<T> = listed
        .into_iter()
        .take(most)
        .take_while(|each| {
            used += serde_json::to_vec(each).map_or(usize::MAX, |bytes| bytes.len() + 1);
            used <= room
        })
        .collect();
    let complete = kept.len() == total;
    (kept, complete)
}

pub type Page<T> = (Vec<T>, Option<String>);

pub fn page<T: Serialize>(
    mut rows: Vec<(String, T)>,
    after: Option<&str>,
    most: usize,
    room: usize,
) -> Option<Page<T>> {
    rows.retain(|(key, _)| after.is_none_or(|after| key.as_str() > after));
    rows.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    let (mut page, mut used, mut last) = (Vec::new(), 0, None);
    let mut rows = rows.into_iter().peekable();
    while let Some((key, row)) = rows.next() {
        if page.len() == most {
            return last.map(|last| (page, Some(last)));
        }
        used += bytes(&row) + usize::from(!page.is_empty());
        let next = rows.peek().map_or(0, |_| bytes(&key) + NEXT_BYTES);
        if used + next > room {
            return last.map(|last| (page, Some(last)));
        }
        page.push(row);
        last = Some(key);
    }
    Some((page, None))
}

const NEXT_BYTES: usize = r#","next":"#.len();

fn bytes<T: Serialize>(value: &T) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX / 4, |bytes| bytes.len())
}

#[cfg(test)]
mod tests {
    use super::{fit, page};

    #[test]
    fn a_page_goes_on_after_a_key_that_is_gone() {
        let rows = || vec![("c".into(), 3), ("b".into(), 2), ("a".into(), 1)];
        assert_eq!(
            page(rows(), None, 2, 99),
            Some((vec![1, 2], Some("b".into())))
        );
        assert_eq!(page(rows(), None, 3, 99), Some((vec![1, 2, 3], None)));
        let left = rows().into_iter().filter(|(_, row)| *row != 2).collect();
        assert_eq!(page(left, Some("b"), 2, 99), Some((vec![3], None)));
        assert_eq!(
            page(Vec::<(String, u8)>::new(), None, 2, 0),
            Some((vec![], None))
        );
    }

    #[test]
    fn a_page_ends_where_the_room_does_and_a_row_that_never_fits_is_refused() {
        let rows = || vec![("a".into(), "xx"), ("b".into(), "xx"), ("c".into(), "xx")];
        assert_eq!(page(rows(), None, 9, 21), Some((vec!["xx"; 3], None)));
        assert_eq!(
            page(rows(), None, 9, 16),
            Some((vec!["xx"], Some("a".into())))
        );
        assert_eq!(page(rows(), None, 9, 15), None);
    }

    #[test]
    fn what_does_not_fit_is_left_out_and_said() {
        let names = || vec!["aa", "bb", "cc"];
        assert_eq!(fit(names(), 3, 15), (names(), true));
        assert_eq!(fit(names(), 3, 14), (vec!["aa", "bb"], false));
        assert_eq!(fit(names(), 2, 15), (vec!["aa", "bb"], false));
        assert_eq!(fit(names(), 3, 4), (vec![], false));
        assert_eq!(fit(Vec::<&str>::new(), 3, 0), (vec![], true));
    }
}
