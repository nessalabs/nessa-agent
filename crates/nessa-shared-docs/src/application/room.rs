use nessa_docs::application::{DocMerge, MergedDoc};
use nessa_docs::domain::WriterId;
use nessa_shared_docs_core::carry::Carry;

const NOBODY: WriterId = WriterId::new(0);

pub(super) struct Ours {
    pub(super) request: String,
    pub(super) change: Vec<u8>,
}

pub(super) struct Room {
    pub(super) id: String,
    pub(super) carry: Carry,
    pub(super) mirror: Box<dyn MergedDoc>,
    pub(super) ours: Option<Ours>,
}

pub(super) fn empty(merge: &dyn DocMerge) -> Option<Box<dyn MergedDoc>> {
    merge.open(NOBODY).ok()
}

impl Room {
    pub(super) fn new(id: String, merge: &dyn DocMerge) -> Option<Self> {
        Some(Self {
            id,
            carry: Carry::new(),
            mirror: empty(merge)?,
            ours: None,
        })
    }

    pub(super) fn take(&mut self, change: Option<&[u8]>) -> bool {
        let fits = change.is_some_and(|change| self.mirror.merge(change).is_ok());
        self.carry.dealt(fits);
        fits
    }

    pub(super) fn take_ours(&mut self) {
        if let Some(ours) = self.ours.take() {
            self.take(Some(&ours.change));
        }
        self.carry.answered();
    }

    pub(super) fn forget_ours(&mut self) {
        self.ours = None;
        self.carry.answered();
    }

    pub(super) fn is_ours(&self, request: &str) -> bool {
        self.ours
            .as_ref()
            .is_some_and(|ours| ours.request == request)
    }
}
