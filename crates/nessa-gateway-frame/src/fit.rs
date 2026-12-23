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

#[cfg(test)]
mod tests {
    use super::fit;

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
