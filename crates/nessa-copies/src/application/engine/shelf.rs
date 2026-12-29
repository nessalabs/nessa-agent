use super::{CopyHost, Entry, ListedCopy, Session};
use crate::application::SignedIn;
use crate::application::{CopyService, NewPart};
use crate::domain::{CloudProblem, Place};
use nessa_cloud_contract::{Copy, CopyPart, SaveCopyRequest};
use nessa_sync::publishing::application::{
    self as engine, Attempt, Begun, Listed, OnShelf, OpenRun, Page, Shelf, ShelfProblem,
};
use nessa_sync::publishing::domain::Id;
use nessa_sync::replication::domain::ValidationError;
use std::sync::Arc;
use std::time::Duration;

pub struct CloudShelf {
    pub service: Arc<dyn CopyService>,
    pub lists_details: bool,
}

pub fn place_of(place: &engine::Place) -> Place {
    Place {
        owner: place.account.as_str().to_owned(),
        gateway: place.device.as_str().to_owned(),
        artifact: place.item.as_str().to_owned(),
    }
}

fn failed(problem: CloudProblem) -> ShelfProblem {
    match problem {
        CloudProblem::Unavailable | CloudProblem::Paused => ShelfProblem::Unreachable,
        CloudProblem::Malformed => ShelfProblem::Malformed,
        CloudProblem::SlowDown { seconds } => {
            ShelfProblem::SlowDown(Duration::from_secs(seconds.into()))
        }
        CloudProblem::SignInRequired => ShelfProblem::SignedOut,
        CloudProblem::CopiesStopped => ShelfProblem::AnotherRun,
        CloudProblem::AttemptReplaced
        | CloudProblem::Changed
        | CloudProblem::PartsMissing
        | CloudProblem::CursorExpired => ShelfProblem::Changed,
        CloudProblem::LimitReached => ShelfProblem::Full,
        CloudProblem::NotFound => ShelfProblem::NotThere,
        CloudProblem::Refused { code } => ShelfProblem::Refused(code),
    }
}

fn malformed(_: ValidationError) -> ShelfProblem {
    ShelfProblem::Malformed
}

fn on_shelf(copy: Copy) -> OnShelf<Entry> {
    OnShelf {
        revision: copy.revision,
        entry: Entry {
            details: copy.details,
            parts: copy.parts,
        },
    }
}

fn who(session: &Session) -> &SignedIn {
    &session.signed_in
}

impl Shelf<CopyHost> for CloudShelf {
    async fn start(&self, session: &Session, request: &Id) -> Result<u64, ShelfProblem> {
        let shelf = self
            .service
            .start_copies(who(session), request.as_str())
            .await;
        Ok(shelf.map_err(failed)?.run)
    }

    async fn stop(&self, session: &Session, run: u64, request: &Id) -> Result<(), ShelfProblem> {
        let stopped =
            self.service
                .stop_copies(who(session), &who(session).gateway, run, request.as_str());
        stopped.await.map_err(failed)
    }

    async fn runs(
        &self,
        session: &Session,
        after: Option<&str>,
    ) -> Result<Page<OpenRun>, ShelfProblem> {
        let page = self
            .service
            .shelves(who(session), after)
            .await
            .map_err(failed)?;
        let runs = page.items.into_iter().map(|one| {
            Ok(OpenRun {
                device: Id::new(one.gateway)?,
                run: one.run,
                entries: one.copies.into(),
            })
        });
        Ok(Page {
            items: runs.collect::<Result<_, _>>().map_err(malformed)?,
            next: page.next,
        })
    }

    async fn begin(
        &self,
        session: &Session,
        place: &engine::Place,
        run: u64,
        request: &Id,
    ) -> Result<Begun, ShelfProblem> {
        let place = place_of(place);
        let started = self
            .service
            .start_copy(who(session), &place, run, request.as_str())
            .await
            .map_err(failed)?;
        Ok(Begun {
            attempt: started.attempt,
            revision: started.revision,
        })
    }

    async fn entry(
        &self,
        session: &Session,
        place: &engine::Place,
    ) -> Result<Option<OnShelf<Entry>>, ShelfProblem> {
        let copy = self.service.copy(who(session), &place_of(place)).await;
        Ok(copy.map_err(failed)?.map(on_shelf))
    }

    async fn entries(
        &self,
        session: &Session,
        device: Option<&Id>,
        after: Option<&str>,
    ) -> Result<Page<Listed<Option<ListedCopy>>>, ShelfProblem> {
        let page = self
            .service
            .copies(who(session), device.map(Id::as_str), after)
            .await
            .map_err(failed)?;
        let listed = page.items.into_iter().map(|one| {
            Ok(Listed {
                place: engine::Place {
                    account: Id::new(&who(session).account)?,
                    device: Id::new(one.gateway)?,
                    item: Id::new(one.artifact)?,
                },
                revision: one.revision,
                summary: self.lists_details.then_some(ListedCopy {
                    details: one.details,
                    saved_at_ms: one.saved_at_ms,
                }),
            })
        });
        Ok(Page {
            items: listed.collect::<Result<_, _>>().map_err(malformed)?,
            next: page.next,
        })
    }

    async fn put_part(
        &self,
        session: &Session,
        place: &engine::Place,
        at: Attempt,
        part: &CopyPart,
        bytes: &[u8],
    ) -> Result<(), ShelfProblem> {
        let new = NewPart {
            run: at.run,
            attempt: at.attempt,
            digest: &part.digest,
            bytes,
        };
        let put = self
            .service
            .put_part(who(session), &place_of(place), new)
            .await;
        put.map_err(failed)
    }

    async fn part(
        &self,
        session: &Session,
        place: &engine::Place,
        part: &CopyPart,
    ) -> Result<Vec<u8>, ShelfProblem> {
        let place = place_of(place);
        let bytes = self.service.part(who(session), &place, &part.digest);
        bytes.await.map_err(failed)
    }

    async fn save(
        &self,
        session: &Session,
        place: &engine::Place,
        at: Attempt,
        after: Option<u64>,
        request: &Id,
        entry: &Entry,
    ) -> Result<u64, ShelfProblem> {
        let save = SaveCopyRequest {
            request_id: request.as_str().to_owned(),
            run: at.run,
            attempt: at.attempt,
            revision: after,
            details: entry.details.clone(),
            parts: entry.parts.clone(),
        };
        let place = place_of(place);
        let saved = self.service.save_copy(who(session), &place, &save).await;
        let saved = saved.map_err(failed)?;
        if saved.details != entry.details || saved.parts != entry.parts {
            return Err(ShelfProblem::Malformed);
        }
        Ok(saved.revision)
    }

    async fn remove(
        &self,
        session: &Session,
        place: &engine::Place,
        revision: u64,
        request: &Id,
    ) -> Result<(), ShelfProblem> {
        let place = place_of(place);
        let removed = self
            .service
            .remove_copy(who(session), &place, revision, request.as_str());
        removed.await.map_err(failed)
    }
}
