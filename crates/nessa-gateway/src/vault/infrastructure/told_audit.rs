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
        Run::here().raise(fact(record));
        Ok(())
    }
}

fn fact(record: &AuditRecord) -> Fact {
    Fact::new("vault.event")
        .word("act", record.action)
        .word("cause", record.cause)
        .word("result", record.result)
        .word("after", record.after.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::told_facts::told_in;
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
        assert_eq!(told.await, ["vault.event"]);
    }

    #[test]
    fn spec_devrun_010_the_vault_tells_its_own_words_and_nobody() {
        assert_eq!(
            fact(&unlocked()),
            Fact::new("vault.event")
                .word("act", "unlock")
                .word("cause", "verified_receipt")
                .word("result", "published")
                .word("after", "unlocked")
        );
    }
}
