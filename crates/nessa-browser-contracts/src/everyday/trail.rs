//! A tab's pages one way, nearest first.
//!
//! The tab's kept history says which pages there are. The view's own history
//! only says which of them it can go to without loading.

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

/// The pages of `kept`, each placed in `view` where the view has it in the same
/// order. Both are nearest first. `view` carries each page's distance in the
/// view's history. A view outside any tab keeps nothing, and its own history is
/// the trail.
pub fn trail(view: Vec<(usize, PageUrl, String)>, kept: Option<&[PageUrl]>) -> Vec<TrailPage> {
    let Some(kept) = kept else {
        return view
            .into_iter()
            .map(|(steps, url, title)| TrailPage {
                url,
                title,
                place: TrailPlace::View(steps),
            })
            .collect();
    };
    let mut from = 0;
    kept.iter()
        .map(|url| {
            let found = view[from..].iter().position(|(_, page, _)| page == url);
            let Some((steps, _, title)) = found.map(|at| &view[from + at]) else {
                return TrailPage {
                    url: url.clone(),
                    title: String::new(),
                    place: TrailPlace::Kept,
                };
            };
            from += found.map_or(0, |at| at + 1);
            TrailPage {
                url: url.clone(),
                title: title.clone(),
                place: TrailPlace::View(*steps),
            }
        })
        .collect()
}

/// The pages the view went through since `last`, oldest first. `back` is the
/// view's history behind it, nearest first. Nothing when `last` is not there.
pub fn missed(back: Vec<PageUrl>, last: &PageUrl) -> Vec<PageUrl> {
    let Some(at) = back.iter().position(|page| page == last) else {
        return Vec::new();
    };
    back.into_iter().take(at).rev().collect()
}

#[cfg(test)]
mod tests {
    use super::{missed, trail, TrailPlace};
    use crate::page::PageUrl;

    fn page(name: &str) -> PageUrl {
        PageUrl::parse(&format!("https://{name}.test/")).expect("page")
    }

    fn pages(names: &[&str]) -> Vec<PageUrl> {
        names.iter().map(|name| page(name)).collect()
    }

    fn joined(view: &[&str], kept: Option<&[&str]>) -> Vec<(PageUrl, TrailPlace)> {
        let view = view
            .iter()
            .enumerate()
            .map(|(at, name)| (at + 1, page(name), format!("{name} title")))
            .collect();
        trail(view, kept.map(pages).as_deref())
            .into_iter()
            .map(|row| (row.url, row.place))
            .collect()
    }

    fn at(name: &str, place: TrailPlace) -> (PageUrl, TrailPlace) {
        (page(name), place)
    }

    #[test]
    fn spec_pageswipe_007_the_kept_pages_are_the_trail_and_the_view_places_them() {
        use TrailPlace::{Kept, View};
        assert_eq!(
            joined(&["b", "a"], Some(&["b", "a", "z", "y"])),
            [
                at("b", View(1)),
                at("a", View(2)),
                at("z", Kept),
                at("y", Kept)
            ]
        );
        assert_eq!(
            joined(&[], Some(&["b", "a"])),
            [at("b", Kept), at("a", Kept)]
        );
        assert_eq!(joined(&["b"], Some(&[])), []);
    }

    #[test]
    fn spec_pageswipe_007_a_restored_tab_does_not_go_back_to_the_page_after() {
        assert_eq!(joined(&["c"], Some(&["a"])), [at("a", TrailPlace::Kept)]);
    }

    #[test]
    fn spec_pageswipe_007_a_view_outside_a_tab_has_its_own_history() {
        use TrailPlace::View;
        assert_eq!(
            joined(&["b", "a"], None),
            [at("b", View(1)), at("a", View(2))]
        );
    }

    #[test]
    fn spec_pageswipe_007_a_page_seen_twice_is_placed_at_its_own_turn() {
        use TrailPlace::{Kept, View};
        assert_eq!(
            joined(&["a", "b", "a"], Some(&["a", "b", "a", "c"])),
            [
                at("a", View(1)),
                at("b", View(2)),
                at("a", View(3)),
                at("c", Kept)
            ]
        );
        assert_eq!(
            joined(&["b"], Some(&["moved", "b", "a"])),
            [at("moved", Kept), at("b", View(1)), at("a", Kept)]
        );
    }

    #[test]
    fn spec_pageswipe_007_pages_passed_quickly_are_not_lost() {
        let back = pages(&["d", "c", "b", "a"]);
        assert_eq!(missed(back.clone(), &page("b")), pages(&["c", "d"]));
        assert_eq!(missed(back.clone(), &page("d")), []);
        assert_eq!(missed(back, &page("other")), []);
    }
}
