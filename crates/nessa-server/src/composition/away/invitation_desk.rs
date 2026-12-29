use async_trait::async_trait;
use nessa_account_sign_in::{
    application::{Over, SignedIn, StoreProblem},
    infrastructure::cloud::CloudCalls,
};
use nessa_away::{
    application::{InvitationDesk, Received, SignedInAs},
    domain::AwayError,
};
use nessa_cloud_client::{
    CallError, CallProblem, CloudRequest, Method, RequestProblem, SignedCalls, Target,
};
use nessa_cloud_contract::{
    CancelInvitationRequest, Invitation, InvitationKind, InvitationPage, InvitationState,
    InvitationWithMissing, InvitedPerson, NewParcel, OfferInvitationRequest, ParcelWay, Refusal,
    ReturnInvitationRequest, Route, TakeReturnRequest, ACCEPT_INVITATION, CANCEL_INVITATION,
    DECLINE_INVITATION, FIND_PERSON, LIST_INVITATIONS, OFFER_INVITATION, PUT_PARCEL_PART,
    READ_INVITATION, READ_PARCEL_PART, READ_PERSON, RETURN_INVITATION, TAKE_BACK_INVITATION,
    TAKE_RETURN,
};
use serde::{de::DeserializeOwned, Serialize};
use std::sync::Arc;

const MOST_ANSWER_BYTES: usize = 8 * 1024 * 1024;
const MOST_PART_BYTES: usize = nessa_cloud_contract::MOST_PARCEL_PART_BYTES as usize;
const MOST_PAGES: usize = 20;

pub(super) struct CloudDesk {
    pub(super) signed_in: Arc<SignedIn>,
    pub(super) calls: CloudCalls,
}

fn cannot_be_sent(_: RequestProblem) -> AwayError {
    AwayError::Cloud("this can't be asked".into())
}

fn refusal(refusal: &Refusal) -> AwayError {
    let why = match refusal {
        Refusal::NotFound { .. } => "it isn't there any more",
        Refusal::OverLimit { .. } | Refusal::TooLarge { .. } => {
            "there is no room left for it in your account"
        }
        Refusal::FeaturePaused { for_everyone, .. } if *for_everyone => {
            "handing chats over is paused for everyone"
        }
        Refusal::FeaturePaused { .. } => "handing chats over is paused for your account",
        Refusal::Forbidden { .. } => "another of your computers has this chat",
        _ => "it was refused",
    };
    AwayError::Cloud(why.into())
}

fn problem(error: CallError) -> AwayError {
    problem_of(error.into_problem())
}

fn problem_of(problem: CallProblem) -> AwayError {
    match problem {
        CallProblem::Refused(refused) => refusal(&refused),
        CallProblem::SignInRequired | CallProblem::SignInEnded => {
            AwayError::NoSignIn("Sign in to Nessa on this computer again".into())
        }
        CallProblem::SlowDown { .. } => AwayError::Cloud(
            "it was asked too often, or too many invitations wait for an answer".into(),
        ),
        CallProblem::AnswerNotUnderstood | CallProblem::AnswerTooLarge => {
            AwayError::Cloud("its answer can't be read. Update Nessa".into())
        }
        CallProblem::CannotBeSent => cannot_be_sent(RequestProblem::UnusablePart),
        _ => AwayError::Cloud("it can't be reached".into()),
    }
}

fn found(answer: Result<Vec<u8>, CallError>) -> Result<Option<Vec<u8>>, AwayError> {
    match answer {
        Ok(found) => Ok(Some(found)),
        Err(error) => match error.into_problem() {
            CallProblem::Refused(refused) if matches!(*refused, Refusal::NotFound { .. }) => {
                Ok(None)
            }
            problem => Err(problem_of(problem)),
        },
    }
}

fn read<Answer: DeserializeOwned>(bytes: &[u8]) -> Result<Answer, AwayError> {
    serde_json::from_slice(bytes)
        .map_err(|_| AwayError::Cloud("its answer can't be read. Update Nessa".into()))
}

fn way_word(way: ParcelWay) -> &'static str {
    match way {
        ParcelWay::Out => "out",
        ParcelWay::Back => "back",
    }
}

impl CloudDesk {
    async fn now(&self) -> Result<Option<(SignedInAs, Arc<dyn SignedCalls>)>, AwayError> {
        let locked = || AwayError::NoSignIn("Nessa's vault is locked on this computer".into());
        let pass = self
            .signed_in
            .pass()
            .await
            .map_err(|problem| match problem {
                StoreProblem::Locked => locked(),
                _ => AwayError::Record("the sign-in can't be read".into()),
            })?;
        let holding = match pass.map(|pass| pass.holds()) {
            Some(Ok(holding)) => holding,
            Some(Err(Over::VaultLocked)) => return Err(locked()),
            Some(Err(Over::SignedOut)) | None => return Ok(None),
        };
        let session = holding.pass().session().clone();
        let me = SignedInAs {
            account: session.account,
            device: session.device,
        };
        Ok(Some((
            me,
            Arc::new(self.calls.with(holding.pass().clone())),
        )))
    }

    async fn asks(&self) -> Result<Arc<dyn SignedCalls>, AwayError> {
        let now = self.now().await?;
        now.map(|(_, calls)| calls)
            .ok_or_else(|| AwayError::NoSignIn("Sign in to Nessa on this computer".into()))
    }

    async fn gets(
        &self,
        route: Route,
        values: &[(&str, &str)],
        query: &[(&str, &str)],
    ) -> Result<Result<Vec<u8>, CallError>, AwayError> {
        let target = Target::of_route(route, values, query).map_err(cannot_be_sent)?;
        let request = CloudRequest::get(target).answered_by_at_most(MOST_ANSWER_BYTES);
        Ok(self.asks().await?.send(&request).await)
    }

    async fn finds<Answer: DeserializeOwned>(
        &self,
        route: Route,
        value: (&str, &str),
    ) -> Result<Option<Answer>, AwayError> {
        let answer = found(self.gets(route, &[value], &[]).await?)?;
        answer.map(|answer| read(&answer)).transpose()
    }

    async fn post<Body: Serialize + Sync, Answer: DeserializeOwned>(
        &self,
        route: Route,
        invitation: &str,
        body: &Body,
    ) -> Result<Answer, AwayError> {
        let target = Target::of_route(route, &[("invitation", invitation)], &[]);
        let request = CloudRequest::json(Method::Post, target.map_err(cannot_be_sent)?, body)
            .map_err(cannot_be_sent)?
            .answered_by_at_most(MOST_ANSWER_BYTES);
        read(&self.asks().await?.send(&request).await.map_err(problem)?)
    }

    async fn tells(&self, route: Route, invitation: &str) -> Result<Invitation, AwayError> {
        let target = Target::of_route(route, &[("invitation", invitation)], &[]);
        let request = CloudRequest::without_body(Method::Post, target.map_err(cannot_be_sent)?)
            .answered_by_at_most(MOST_ANSWER_BYTES);
        read(&self.asks().await?.send(&request).await.map_err(problem)?)
    }
}

#[async_trait]
impl InvitationDesk for CloudDesk {
    async fn signed_in(&self) -> Result<Option<SignedInAs>, AwayError> {
        Ok(self.now().await?.map(|(me, _)| me))
    }

    async fn person(&self, account: &str) -> Result<Option<InvitedPerson>, AwayError> {
        self.finds(READ_PERSON, ("account", account)).await
    }

    async fn named(&self, username: &str) -> Result<Option<InvitedPerson>, AwayError> {
        let value = [("username", username)];
        if Target::of_route(FIND_PERSON, &value, &[]).is_err() {
            return Ok(None);
        }
        match self.gets(FIND_PERSON, &value, &[]).await? {
            Err(error) if matches!(error.refusal(), Some(Refusal::InvalidRequest { .. })) => {
                Ok(None)
            }
            answer => found(answer)?.map(|answer| read(&answer)).transpose(),
        }
    }

    async fn read(&self, invitation: &str) -> Result<Option<Invitation>, AwayError> {
        self.finds(READ_INVITATION, ("invitation", invitation))
            .await
    }

    async fn received(&self) -> Result<Received<Invitation>, AwayError> {
        let me = self.signed_in().await?.map(|me| me.account);
        let mut items = Vec::new();
        let mut after: Option<String> = None;
        for _ in 0..MOST_PAGES {
            let query: Vec<_> = after
                .iter()
                .map(|after| ("after", after.as_str()))
                .collect();
            let page = self.gets(LIST_INVITATIONS, &[], &query).await?;
            let page: InvitationPage = read(&page.map_err(problem)?)?;
            for one in page.items {
                let is_mine = Some(&one.to) == me.as_ref();
                if is_mine && one.state == InvitationState::Waiting {
                    items.extend(self.read(&one.invitation).await?);
                }
            }
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        Ok(Received {
            items,
            is_whole: after.is_none(),
        })
    }

    async fn offer(
        &self,
        invitation: &str,
        to: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError> {
        let body = OfferInvitationRequest {
            kind: InvitationKind::Chat,
            to: to.to_owned(),
            parcel: parcel.clone(),
        };
        self.post(OFFER_INVITATION, invitation, &body).await
    }

    async fn cancel(&self, invitation: &str, to: &str) -> Result<(), AwayError> {
        let body = CancelInvitationRequest { to: to.to_owned() };
        let cancelled: Invitation = self.post(CANCEL_INVITATION, invitation, &body).await?;
        drop(cancelled);
        Ok(())
    }

    async fn accept(&self, invitation: &str) -> Result<(), AwayError> {
        self.tells(ACCEPT_INVITATION, invitation).await.map(drop)
    }

    async fn decline(&self, invitation: &str) -> Result<Invitation, AwayError> {
        self.tells(DECLINE_INVITATION, invitation).await
    }

    async fn take_back(&self, invitation: &str) -> Result<(), AwayError> {
        self.tells(TAKE_BACK_INVITATION, invitation).await.map(drop)
    }

    async fn give_back(
        &self,
        invitation: &str,
        parcel: &NewParcel,
    ) -> Result<InvitationWithMissing, AwayError> {
        let body = ReturnInvitationRequest {
            parcel: parcel.clone(),
        };
        self.post(RETURN_INVITATION, invitation, &body).await
    }

    async fn say_taken(&self, invitation: &str, parcel: &str) -> Result<(), AwayError> {
        let body = TakeReturnRequest {
            parcel: parcel.to_owned(),
        };
        let taken: Invitation = self.post(TAKE_RETURN, invitation, &body).await?;
        drop(taken);
        Ok(())
    }

    async fn put_part(
        &self,
        invitation: &str,
        way: ParcelWay,
        digest: &str,
        bytes: Vec<u8>,
    ) -> Result<(), AwayError> {
        let values = [
            ("invitation", invitation),
            ("way", way_word(way)),
            ("digest", digest),
        ];
        let target = Target::of_route(PUT_PARCEL_PART, &values, &[]).map_err(cannot_be_sent)?;
        let request = CloudRequest::put_bytes(target, bytes);
        let sent = self.asks().await?.send(&request).await;
        sent.map(drop).map_err(problem)
    }

    async fn part(
        &self,
        invitation: &str,
        way: ParcelWay,
        digest: &str,
    ) -> Result<Vec<u8>, AwayError> {
        let values = [
            ("invitation", invitation),
            ("way", way_word(way)),
            ("digest", digest),
        ];
        let target = Target::of_route(READ_PARCEL_PART, &values, &[]).map_err(cannot_be_sent)?;
        let request = CloudRequest::get(target).answered_by_at_most(MOST_PART_BYTES);
        let sent = self.asks().await?.send(&request).await;
        found(sent)?.ok_or_else(|| AwayError::Parcel("a part of it is gone".into()))
    }
}
