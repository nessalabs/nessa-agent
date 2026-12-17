//! Where a scope's sync stands: the provider's side of an opaque cursor.
//!
//! A pass lists the repository's issues, oldest created first, through
//! GitHub's own page cursor. The first pass from a null cursor lists every
//! issue (a full scan); each later pass lists the issues updated since the
//! previous pass began, less a margin for GitHub's own lag. GitHub never
//! says that an issue was deleted or transferred out, so after
//! [`MAX_ROUNDS`] passes the cursor expires and the gateway runs a full scan,
//! the only evidence that an issue is gone
//! (docs/state/services/gateway/provider-scopes.md).

/// How far before a pass's start the next pass looks back, in seconds.
/// GitHub's listing by update time can lag a write by a few seconds; five
/// minutes covers it and a machine clock that is off.
pub const MARGIN_SECONDS: i64 = 5 * 60;

/// Passes after the last full scan before the cursor expires.
pub const MAX_ROUNDS: u32 = 96;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    repository: u64,
    /// `owner/name` when the pass began: a different name now means every
    /// address changed, so the pass starts again as a full listing.
    name: String,
    /// `None` lists every issue.
    since: Option<i64>,
    /// GitHub's time when this pass read its first page.
    began: Option<i64>,
    /// GitHub's page cursor inside this pass.
    after: Option<String>,
    rounds: u32,
}

/// Why a cursor cannot be resumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resume {
    /// The cursor names another repository, or its time is up.
    Expired,
}

/// What the gateway is told after a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turned {
    pub bookmark: Bookmark,
    pub more: bool,
}

impl Bookmark {
    /// A full scan of `repository` from its first issue.
    pub fn start(repository: u64, name: &str) -> Self {
        Self {
            repository,
            name: name.to_owned(),
            since: None,
            began: None,
            after: None,
            rounds: 0,
        }
    }

    /// Rebuild a saved bookmark; `None` for one that cannot have been ours.
    pub fn restore(
        repository: u64,
        name: String,
        since: Option<i64>,
        began: Option<i64>,
        after: Option<String>,
        rounds: u32,
    ) -> Option<Self> {
        if repository == 0 || name.is_empty() || rounds > MAX_ROUNDS || after.as_deref() == Some("")
        {
            return None;
        }
        Some(Self {
            repository,
            name,
            since,
            began,
            after,
            rounds,
        })
    }

    /// Resume against the repository as it is now. A different repository
    /// expires the cursor; a new name restarts the pass as a full listing,
    /// so every address is read again under the same handles.
    pub fn resume(mut self, repository: u64, name: &str) -> Result<Self, Resume> {
        if self.repository != repository {
            return Err(Resume::Expired);
        }
        if self.after.is_none() && self.rounds >= MAX_ROUNDS {
            return Err(Resume::Expired);
        }
        if self.name != name {
            self.name = name.to_owned();
            self.since = None;
            self.began = None;
            self.after = None;
        }
        Ok(self)
    }

    /// The page read at GitHub time `server_time` ended at `end` (GitHub's
    /// page cursor) with `has_next` more pages in this pass.
    pub fn turn(mut self, server_time: i64, end: Option<String>, has_next: bool) -> Option<Turned> {
        let began = self.began.unwrap_or(server_time);
        if has_next {
            let end = end.filter(|end| !end.is_empty())?;
            if self.after.as_deref() == Some(end.as_str()) {
                return None;
            }
            self.began = Some(began);
            self.after = Some(end);
            return Some(Turned {
                bookmark: self,
                more: true,
            });
        }
        self.rounds = if self.since.is_none() {
            0
        } else {
            self.rounds.checked_add(1)?
        };
        self.since = Some(began.checked_sub(MARGIN_SECONDS)?);
        self.began = None;
        self.after = None;
        Some(Turned {
            bookmark: self,
            more: false,
        })
    }

    pub fn repository(&self) -> u64 {
        self.repository
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn since(&self) -> Option<i64> {
        self.since
    }
    pub fn began(&self) -> Option<i64> {
        self.began
    }
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }
    pub fn rounds(&self) -> u32 {
        self.rounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(bookmark: Bookmark, pages: &[(i64, Option<&str>, bool)]) -> Bookmark {
        let mut bookmark = bookmark;
        for (time, end, more) in pages {
            let turned = bookmark.turn(*time, end.map(str::to_owned), *more).unwrap();
            assert_eq!(turned.more, *more);
            bookmark = turned.bookmark;
        }
        bookmark
    }

    #[test]
    fn a_pass_keeps_its_start_and_the_next_looks_back_from_it() {
        let scanned = pass(
            Bookmark::start(7, "acme/api"),
            &[(1_000, Some("p1"), true), (1_050, Some("p2"), false)],
        );
        assert_eq!(scanned.since(), Some(1_000 - MARGIN_SECONDS));
        assert_eq!(
            (scanned.after(), scanned.began(), scanned.rounds()),
            (None, None, 0)
        );
        let next = pass(scanned, &[(2_000, None, false)]);
        assert_eq!(next.since(), Some(2_000 - MARGIN_SECONDS));
        assert_eq!(next.rounds(), 1);
    }

    #[test]
    fn a_page_that_does_not_move_ends_the_pass_as_unavailable() {
        let first = pass(Bookmark::start(7, "acme/api"), &[(1_000, Some("p1"), true)]);
        assert!(first.clone().turn(1_001, Some("p1".into()), true).is_none());
        assert!(first.turn(1_001, None, true).is_none());
    }

    #[test]
    fn the_cursor_expires_after_its_rounds_and_for_another_repository() {
        let mut bookmark = pass(Bookmark::start(7, "acme/api"), &[(1_000, None, false)]);
        for round in 1..=MAX_ROUNDS {
            bookmark = bookmark.resume(7, "acme/api").unwrap();
            bookmark = pass(bookmark, &[(1_000 + i64::from(round), None, false)]);
        }
        assert_eq!(bookmark.rounds(), MAX_ROUNDS);
        assert_eq!(bookmark.clone().resume(7, "acme/api"), Err(Resume::Expired));
        let fresh = Bookmark::start(7, "acme/api");
        assert_eq!(fresh.resume(8, "acme/api"), Err(Resume::Expired));
    }

    #[test]
    fn a_renamed_repository_restarts_the_pass_as_a_full_listing() {
        let middle = pass(
            pass(Bookmark::start(7, "acme/api"), &[(1_000, None, false)]),
            &[(2_000, Some("p1"), true)],
        );
        let renamed = middle.resume(7, "acme/backend").unwrap();
        assert_eq!(
            (
                renamed.name(),
                renamed.since(),
                renamed.after(),
                renamed.began()
            ),
            ("acme/backend", None, None, None)
        );
        // Ending that listing resets the rounds: it was a full scan.
        assert_eq!(pass(renamed, &[(3_000, None, false)]).rounds(), 0);
    }

    #[test]
    fn restore_refuses_what_cannot_have_been_saved() {
        assert!(Bookmark::restore(0, "a/b".into(), None, None, None, 0).is_none());
        assert!(Bookmark::restore(7, String::new(), None, None, None, 0).is_none());
        assert!(Bookmark::restore(7, "a/b".into(), None, None, None, MAX_ROUNDS + 1).is_none());
        assert!(Bookmark::restore(7, "a/b".into(), None, None, Some(String::new()), 0).is_none());
        assert!(
            Bookmark::restore(7, "a/b".into(), Some(1), Some(2), Some("p".into()), 3).is_some()
        );
    }
}
