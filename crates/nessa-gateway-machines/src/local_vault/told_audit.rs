use nessa_telemetry::{Fact, Run};
use nessa_vault::{
    application::{Audit, AuditRecord},
    domain::Failure,
};

pub struct ToldAudit<Kept>(pub Kept);

impl<Kept: Audit> Audit for ToldAudit<Kept> {
    fn record(&self, record: &AuditRecord) -> Result<(), Failure> {
        self.0.record(record).inspect_err(|_| {
            tracing::error!("a record of the vault could not be written");
        })?;
        if let Some(fact) = fact(record) {
            Run::here().raise(fact);
        }
        Ok(())
    }
}

fn fact(record: &AuditRecord) -> Option<Fact> {
    let fact = Fact::new(record.event()?)
        .word("cause", record.cause)
        .word("result", record.result)
        .word("after", record.after.name());
    Some(fact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_telemetry::testing::told_in;
    use nessa_vault::{application::Caller, domain::Status};

    struct Answers(Result<(), Failure>);
    impl Audit for Answers {
        fn record(&self, _: &AuditRecord) -> Result<(), Failure> {
            self.0
        }
    }

    fn unlocked() -> AuditRecord {
        AuditRecord {
            target: None,
            operation: 1,
            lease: "the lease".into(),
            caller: Caller {
                principal: "sam".into(),
                credential: "a credential".into(),
            },
            action: "unlock",
            before: Status::Locked,
            after: Status::Unlocked,
            cause: "verified_receipt",
            result: "published",
        }
    }

    #[tokio::test]
    async fn spec_devrun_010_the_vault_tells_only_what_it_recorded() {
        let told = told_in(async {
            let blocked = nessa_telemetry::blocking(|| {
                let refused = ToldAudit(Answers(Err(Failure::AuditUnavailable)));
                assert!(refused.record(&unlocked()).is_err());
                assert!(ToldAudit(Answers(Ok(()))).record(&unlocked()).is_ok());
            });
            blocked.await.unwrap();
        });
        assert_eq!(told.await, ["vault.unlocked"]);
    }

    #[test]
    fn spec_devrun_010_the_vault_tells_its_own_words_and_nobody() {
        assert_eq!(
            fact(&unlocked()),
            Some(
                Fact::new("vault.unlocked")
                    .word("cause", "verified_receipt")
                    .word("result", "published")
                    .word("after", "unlocked")
            )
        );
    }
}
