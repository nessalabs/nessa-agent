use std::sync::Arc;

use ring::rand::{SecureRandom, SystemRandom};

use super::{
    Action, AuditRecord, BuildersAudit, Caller, KeptRequests, Outcome, PageKeys, Pages,
    ReleaseMaker, ReleaseRecords, Shelf, TakenHow,
};
use crate::domain::{BuildersProblem, PageHosts};

pub(super) const MOST_PAGES: usize = 200;

#[derive(Clone)]
pub struct BuildersParts {
    pub pages: Arc<dyn Pages>,
    pub shelf: Arc<dyn Shelf>,
    pub records: Arc<dyn ReleaseRecords>,
    pub keys: Arc<dyn PageKeys>,
    pub maker: Arc<dyn ReleaseMaker>,
    pub requests: Arc<dyn KeptRequests>,
    pub audit: Arc<dyn BuildersAudit>,
    pub hosts: PageHosts,
    pub most_file_bytes: u64,
}

pub struct SignedInParts {
    pub pages: Arc<dyn Pages>,
    pub shelf: Arc<dyn Shelf>,
    pub maker: Arc<dyn ReleaseMaker>,
    pub keys: Arc<dyn PageKeys>,
}

pub struct PageBuilders {
    pub(super) parts: BuildersParts,
}

pub(super) struct Done<Answer> {
    pub answer: Answer,
    pub result: Option<String>,
    pub taken: Option<TakenHow>,
    pub left: Option<&'static str>,
}

impl<Answer> Done<Answer> {
    pub fn with(answer: Answer, result: impl Into<String>) -> Self {
        Self {
            answer,
            result: Some(result.into()),
            taken: None,
            left: None,
        }
    }
}

fn operation_id() -> Result<String, BuildersProblem> {
    let mut bytes = [0u8; 16];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| BuildersProblem::AuditUnavailable)?;
    Ok(bytes.iter().fold(String::new(), |mut text, byte| {
        use std::fmt::Write as _;
        let _ = write!(text, "{byte:02x}");
        text
    }))
}

impl PageBuilders {
    #[must_use]
    pub fn new(parts: BuildersParts) -> Self {
        Self { parts }
    }

    #[must_use]
    pub fn signed_in_as(&self, signed_in: SignedInParts) -> Self {
        let SignedInParts {
            pages,
            shelf,
            maker,
            keys,
        } = signed_in;
        let parts = BuildersParts {
            pages,
            shelf,
            maker,
            keys,
            ..self.parts.clone()
        };
        Self { parts }
    }

    #[must_use]
    pub fn asking(&self, pages: Arc<dyn Pages>) -> Self {
        let parts = BuildersParts {
            pages,
            ..self.parts.clone()
        };
        Self { parts }
    }

    pub(super) async fn audited<Answer>(
        &self,
        caller: &Caller,
        request: &str,
        action: Action,
        work: impl std::future::Future<Output = Result<Done<Answer>, BuildersProblem>> + Send,
    ) -> Result<Answer, BuildersProblem> {
        let mut record = AuditRecord {
            operation_id: operation_id()?,
            request: request.to_owned(),
            caller: caller.clone(),
            action,
            outcome: Outcome::Requested,
        };
        self.parts.audit.record(&record).await?;
        let ended = work.await;
        record.outcome = match &ended {
            Ok(done) => Outcome::Done {
                result: done.result.clone(),
                taken: done.taken.clone(),
                left: done.left,
            },
            Err(problem) => Outcome::Failed {
                cause: problem.cause(),
            },
        };
        let kept = self.parts.audit.record(&record).await;
        kept.map_err(|_| BuildersProblem::AuditUnfinished)?;
        Ok(ended?.answer)
    }
}
