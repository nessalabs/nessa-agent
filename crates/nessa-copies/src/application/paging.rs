use crate::domain::CloudProblem;

pub(super) const MOST_SHELF_PAGES: usize = 100;
pub(super) const MOST_COPY_PAGES: usize = 2_000;

pub(super) struct Pages {
    after: Option<String>,
    left: usize,
}

impl Pages {
    pub(super) fn at_most(pages: usize) -> Self {
        Self {
            after: None,
            left: pages,
        }
    }

    pub(super) fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }

    pub(super) fn has_more(&mut self, next: Option<String>) -> Result<bool, CloudProblem> {
        if next.is_none() {
            return Ok(false);
        }
        self.left = self.left.saturating_sub(1);
        if self.left == 0 || next == self.after {
            return Err(CloudProblem::Malformed);
        }
        self.after = next;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_never_ends_is_malformed() {
        let mut pages = Pages::at_most(3);
        assert_eq!(pages.has_more(Some("a".into())), Ok(true));
        assert_eq!(pages.after(), Some("a"));
        assert_eq!(pages.has_more(Some("b".into())), Ok(true));
        let endless = pages.has_more(Some("a".into()));
        assert_eq!(endless, Err(CloudProblem::Malformed));
        let mut pages = Pages::at_most(9);
        assert_eq!(pages.has_more(Some("a".into())), Ok(true));
        let repeated = pages.has_more(Some("a".into()));
        assert_eq!(repeated, Err(CloudProblem::Malformed));
        assert_eq!(pages.has_more(None), Ok(false));
    }
}
