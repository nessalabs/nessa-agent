#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LettingIn<Promise, Shown> {
    promise: Promise,
    shown: Option<Shown>,
}

impl<Promise, Shown> LettingIn<Promise, Shown> {
    #[must_use]
    pub fn keeps(promise: Promise) -> Self {
        Self {
            promise,
            shown: None,
        }
    }

    #[must_use]
    pub fn promise(&self) -> &Promise {
        &self.promise
    }

    #[must_use]
    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    #[must_use]
    pub fn reads(self, shown: Shown, fits: impl FnOnce(&Promise, &Shown) -> bool) -> Self {
        if self.shown.is_some() || !fits(&self.promise, &shown) {
            return self;
        }
        Self {
            shown: Some(shown),
            ..self
        }
    }

    #[must_use]
    pub fn may_let_in(
        &self,
        numbers_match: bool,
        now_ms: u64,
        expires_at_ms: u64,
    ) -> Option<&Shown> {
        self.shown
            .as_ref()
            .filter(|_| numbers_match && now_ms < expires_at_ms)
    }
}

#[must_use]
pub fn may_answer(count_until_ms: impl IntoIterator<Item = u64>, now_ms: u64, most: usize) -> bool {
    count_until_ms
        .into_iter()
        .filter(|until| now_ms < *until)
        .count()
        < most
}
