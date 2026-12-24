//! A tab's pages one way, nearest first: the view's own history, then what the
//! tab kept from before the view.

use crate::page::PageUrl;

/// Where a page of the trail is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrailPlace {
    /// This many entries away in the view's own history.
    View(usize),
    /// Only in the tab's kept history. Going there loads it.
    Kept,
}

/// One page a tab can go straight to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrailPage {
    /// Its address.
    pub url: PageUrl,
    /// Its title, or nothing when it had none.
    pub title: String,
    /// Where it is.
    pub place: TrailPlace,
}

/// Join the two histories, both nearest first. `view` carries each page's
/// distance in the view's history. The kept pages come after the last page of
/// `view` they agree on, and not at all when that page is not among them.
pub fn trail(view: Vec<(usize, PageUrl, String)>, kept: &[PageUrl]) -> Vec<TrailPage> {
    let mut beyond = 0;
    let mut joined = view.is_empty();
    for (_, url, _) in &view {
        let at = kept[beyond..].iter().position(|page| page == url);
        joined = at.is_some();
        beyond += at.map_or(0, |at| at + 1);
    }
    let rest = if joined { &kept[beyond..] } else { &[] };
    view.into_iter()
        .map(|(steps, url, title)| TrailPage {
            url,
            title,
            place: TrailPlace::View(steps),
        })
        .chain(rest.iter().map(|url| TrailPage {
            url: url.clone(),
            title: String::new(),
            place: TrailPlace::Kept,
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{trail, TrailPlace};
    use crate::page::PageUrl;

    fn page(name: &str) -> PageUrl {
        PageUrl::parse(&format!("https://{name}.test/")).expect("page")
    }

    fn joined(view: &[&str], kept: &[&str]) -> Vec<(String, TrailPlace)> {
        let view = view
            .iter()
            .enumerate()
            .map(|(at, name)| (at + 1, page(name), format!("{name} title")))
            .collect();
        let kept: Vec<PageUrl> = kept.iter().map(|name| page(name)).collect();
        trail(view, &kept)
            .into_iter()
            .map(|row| {
                let host = row.url.as_str().trim_start_matches("https://").to_owned();
                (host.trim_end_matches(".test/").to_owned(), row.place)
            })
            .collect()
    }

    fn at(name: &str, place: TrailPlace) -> (String, TrailPlace) {
        (name.to_owned(), place)
    }

    #[test]
    fn spec_pageswipe_007_the_kept_pages_follow_the_views_own() {
        use TrailPlace::{Kept, View};
        assert_eq!(
            joined(&["b", "a"], &["b", "a", "z", "y"]),
            [
                at("b", View(1)),
                at("a", View(2)),
                at("z", Kept),
                at("y", Kept)
            ]
        );
        assert_eq!(joined(&[], &["b", "a"]), [at("b", Kept), at("a", Kept)]);
        assert_eq!(joined(&["b"], &[]), [at("b", View(1))]);
        assert_eq!(joined(&[], &[]), []);
    }

    #[test]
    fn spec_pageswipe_007_a_page_seen_twice_joins_at_its_own_turn() {
        use TrailPlace::{Kept, View};
        assert_eq!(
            joined(&["a", "b", "a"], &["a", "b", "a", "c"]),
            [
                at("a", View(1)),
                at("b", View(2)),
                at("a", View(3)),
                at("c", Kept)
            ]
        );
    }

    #[test]
    fn spec_pageswipe_007_a_page_the_tab_has_not_kept_yet_does_not_hide_the_rest() {
        use TrailPlace::{Kept, View};
        assert_eq!(
            joined(&["new", "b"], &["b", "a"]),
            [at("new", View(1)), at("b", View(2)), at("a", Kept)]
        );
    }

    #[test]
    fn spec_pageswipe_007_histories_that_do_not_meet_are_not_joined() {
        assert_eq!(
            joined(&["b", "other"], &["b", "a"]),
            [
                at("b", TrailPlace::View(1)),
                at("other", TrailPlace::View(2))
            ]
        );
    }
}
