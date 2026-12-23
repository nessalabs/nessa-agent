use std::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use nessa_account_key::application::SignedIn as AccountSignedIn;
use nessa_cloud_contract::{
    Copy, CopyPage, CopyShelf, CopyShelfPage, SaveCopyRequest, StartedCopy,
};
use nessa_copies::application::{CopyService, NewPart};
use nessa_copies::domain::{CloudProblem, Place, SignedIn, Span};

type Answer<Value> = Result<Value, CloudProblem>;

pub struct WhileSignedIn {
    pub service: Arc<dyn CopyService>,
    pub signed_in: Arc<AccountSignedIn>,
}

impl WhileSignedIn {
    async fn lasts<Value>(
        &self,
        span: Span,
        call: impl Future<Output = Answer<Value>> + Send,
    ) -> Answer<Value> {
        if span == Span::default() {
            return call.await;
        }
        let pass = self
            .signed_in
            .present()
            .filter(|pass| pass.number() == span.sign_in)
            .ok_or(CloudProblem::SignInRequired)?;
        let holding = pass.holds().map_err(|_| CloudProblem::SignInRequired)?;
        let answered = holding.while_it_lasts(call).await;
        answered.map_err(|_| CloudProblem::SignInRequired)?
    }
}

#[async_trait]
impl CopyService for WhileSignedIn {
    async fn shelves(&self, signed_in: &SignedIn, after: Option<&str>) -> Answer<CopyShelfPage> {
        self.lasts(signed_in.span, self.service.shelves(signed_in, after))
            .await
    }

    async fn start_copies(&self, signed_in: &SignedIn, request: &str) -> Answer<CopyShelf> {
        self.lasts(
            signed_in.span,
            self.service.start_copies(signed_in, request),
        )
        .await
    }

    async fn stop_copies(&self, signed_in: &SignedIn, run: u64, request: &str) -> Answer<()> {
        self.lasts(
            signed_in.span,
            self.service.stop_copies(signed_in, run, request),
        )
        .await
    }

    async fn copies(
        &self,
        signed_in: &SignedIn,
        gateway: Option<&str>,
        after: Option<&str>,
    ) -> Answer<CopyPage> {
        self.lasts(
            signed_in.span,
            self.service.copies(signed_in, gateway, after),
        )
        .await
    }

    async fn copy(&self, signed_in: &SignedIn, place: &Place) -> Answer<Option<Copy>> {
        self.lasts(signed_in.span, self.service.copy(signed_in, place))
            .await
    }

    async fn start_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        run: u64,
        request: &str,
    ) -> Answer<StartedCopy> {
        self.lasts(
            signed_in.span,
            self.service.start_copy(signed_in, place, run, request),
        )
        .await
    }

    async fn save_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        save: &SaveCopyRequest,
    ) -> Answer<Copy> {
        self.lasts(
            signed_in.span,
            self.service.save_copy(signed_in, place, save),
        )
        .await
    }

    async fn remove_copy(
        &self,
        signed_in: &SignedIn,
        place: &Place,
        revision: u64,
        request: &str,
    ) -> Answer<()> {
        self.lasts(
            signed_in.span,
            self.service
                .remove_copy(signed_in, place, revision, request),
        )
        .await
    }

    async fn put_part(&self, signed_in: &SignedIn, place: &Place, part: NewPart<'_>) -> Answer<()> {
        self.lasts(
            signed_in.span,
            self.service.put_part(signed_in, place, part),
        )
        .await
    }

    async fn part(&self, signed_in: &SignedIn, place: &Place, digest: &str) -> Answer<Vec<u8>> {
        self.lasts(signed_in.span, self.service.part(signed_in, place, digest))
            .await
    }
}
