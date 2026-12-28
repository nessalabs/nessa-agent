use nessa_attachments::application::ArtifactReadError;
use nessa_auth::application::credential_admin::CredentialAdminError;
use nessa_auth_pairing::application::pairing::PairingWorkerFault;
use nessa_conversation::application::{
    CatalogueReadError, ConversationError, RecordReadError, ReviewNoticeAuditFailure,
};
use nessa_device_pairing::infrastructure::PairingRuntimeError;
use nessa_gateway::mcp_servers::application::Unfinished;
use std::error::Error;
use std::fmt::{Debug, Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Outcome<E> {
    #[default]
    Unknown,
    Ok,
    Failed(E),
}
impl<E> Outcome<E> {
    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown)
    }
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok)
    }
    pub fn failed(&self) -> Option<&E> {
        match self {
            Self::Failed(error) => Some(error),
            Self::Unknown | Self::Ok => None,
        }
    }
    fn observe(&mut self, result: Result<(), E>) {
        assert!(!self.is_known(), "a cleanup outcome is observed once");
        *self = match result {
            Ok(()) => Self::Ok,
            Err(error) => Self::Failed(error),
        };
    }
}

#[derive(Debug, Default)]
pub struct ReaderDrain {
    record: Outcome<RecordReadError>,
    catalogue: Outcome<CatalogueReadError>,
    deadline_exceeded: bool,
}
impl ReaderDrain {
    pub fn record(&self) -> &Outcome<RecordReadError> {
        &self.record
    }
    pub fn catalogue(&self) -> &Outcome<CatalogueReadError> {
        &self.catalogue
    }
    pub fn deadline_exceeded(&self) -> bool {
        self.deadline_exceeded
    }
    pub fn complete(&self) -> bool {
        self.record.is_known() && self.catalogue.is_known()
    }
    pub fn confirmed(&self) -> bool {
        self.record.is_ok() && self.catalogue.is_ok() && !self.deadline_exceeded
    }
}

pub type ServersOutcome = Outcome<Unfinished>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeShutdownFailure {
    ListenerFault(PairingWorkerFault),
    Cleanup(PairingRuntimeError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownStage {
    Drains,
    Conversations,
    Servers,
    Native,
    Complete,
}
impl Display for ShutdownStage {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        f.write_str(match self {
            Self::Drains => "drains",
            Self::Conversations => "conversations",
            Self::Servers => "MCP stop",
            Self::Native => "native drain",
            Self::Complete => "complete",
        })
    }
}

#[derive(Debug, Default)]
pub struct ShutdownReport {
    readers: ReaderDrain,
    webhooks: Outcome<CredentialAdminError>,
    webhook_deadline_exceeded: bool,
    review_audit: Outcome<ReviewNoticeAuditFailure>,
    conversations: Outcome<ConversationError>,
    held_reads: Option<ArtifactReadError>,
    servers: ServersOutcome,
    native: Outcome<NativeShutdownFailure>,
}
impl ShutdownReport {
    pub fn webhooks(&self) -> &Outcome<CredentialAdminError> {
        &self.webhooks
    }
    pub fn webhook_deadline_exceeded(&self) -> bool {
        self.webhook_deadline_exceeded
    }
    pub fn readers(&self) -> &ReaderDrain {
        &self.readers
    }
    pub fn review_audit(&self) -> &Outcome<ReviewNoticeAuditFailure> {
        &self.review_audit
    }
    pub fn conversations(&self) -> &Outcome<ConversationError> {
        &self.conversations
    }
    pub fn held_reads(&self) -> Option<&ArtifactReadError> {
        self.held_reads.as_ref()
    }
    pub fn servers(&self) -> ServersOutcome {
        self.servers
    }
    pub fn native(&self) -> &Outcome<NativeShutdownFailure> {
        &self.native
    }
    pub fn stage(&self) -> ShutdownStage {
        if !self.readers.complete() || !self.review_audit.is_known() || !self.webhooks.is_known() {
            ShutdownStage::Drains
        } else if !self.conversations.is_known() {
            ShutdownStage::Conversations
        } else if !self.servers.is_known() {
            ShutdownStage::Servers
        } else if !self.native.is_known() {
            ShutdownStage::Native
        } else {
            ShutdownStage::Complete
        }
    }
    pub fn confirmed(&self) -> bool {
        self.readers.confirmed()
            && self.webhooks.is_ok()
            && !self.webhook_deadline_exceeded
            && self.review_audit.is_ok()
            && self.conversations.is_ok()
            && self.held_reads.is_none()
            && self.servers.is_ok()
            && self.native.is_ok()
    }
    pub fn observe_webhooks(&mut self, result: Result<(), CredentialAdminError>) {
        self.webhooks.observe(result);
    }
    pub fn observe_record(&mut self, result: Result<(), RecordReadError>) {
        self.readers.record.observe(result);
    }
    pub fn observe_catalogue(&mut self, result: Result<(), CatalogueReadError>) {
        self.readers.catalogue.observe(result);
    }
    pub fn observe_review_audit(&mut self, result: Result<(), ReviewNoticeAuditFailure>) {
        self.review_audit.observe(result);
    }
    pub fn observe_conversations(&mut self, result: Result<(), ConversationError>) {
        self.conversations.observe(result);
    }
    pub fn observe_held_reads(&mut self, result: Result<(), ArtifactReadError>) {
        if let Err(error) = result {
            self.held_reads = Some(error);
        }
    }
    pub fn observe_servers(&mut self, result: Result<(), Unfinished>) {
        self.servers.observe(result);
    }
    pub fn observe_native(&mut self, result: Result<(), NativeShutdownFailure>) {
        self.native.observe(result);
    }
    pub fn observe_drain_deadline(&mut self) {
        if !self.webhooks.is_known() {
            self.webhook_deadline_exceeded = true;
        }
        if !self.readers.complete() {
            self.readers.deadline_exceeded = true;
            tracing::error!("passive reader shutdown exceeded deadline; retaining runtime until physical work ends");
        }
    }
    pub fn into_result(self) -> Result<(), ShutdownFailure> {
        if self.confirmed() {
            Ok(())
        } else {
            Err(ShutdownFailure(Box::new(self)))
        }
    }
}

impl Display for ShutdownReport {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        let stage = self.stage();
        let at = |owner: ShutdownStage| {
            if owner == stage {
                "pending"
            } else {
                "not started"
            }
        };
        write!(f, "stage reached: {stage}")?;
        write_outcome(f, "webhooks", &self.webhooks, "pending")?;
        if self.webhook_deadline_exceeded {
            f.write_str("; webhooks exceeded deadline")?;
        }
        write_outcome(f, "record reader", &self.readers.record, "pending")?;
        write_outcome(f, "catalogue reader", &self.readers.catalogue, "pending")?;
        if self.readers.deadline_exceeded {
            f.write_str("; readers exceeded deadline")?;
        }
        write_outcome(f, "review audit", &self.review_audit, "pending")?;
        write_outcome(
            f,
            "conversations",
            &self.conversations,
            at(ShutdownStage::Conversations),
        )?;
        if let Some(error) = &self.held_reads {
            write!(f, "; held reads failed {error:?}")?;
        }
        write_outcome(f, "MCP stop", &self.servers, at(ShutdownStage::Servers))?;
        write_outcome(f, "native drain", &self.native, at(ShutdownStage::Native))
    }
}

fn write_outcome<E: Debug>(
    f: &mut Formatter<'_>,
    owner: &str,
    outcome: &Outcome<E>,
    unknown: &str,
) -> FmtResult {
    match outcome {
        Outcome::Unknown => write!(f, "; {owner} {unknown}"),
        Outcome::Ok => write!(f, "; {owner} ok"),
        Outcome::Failed(error) => write!(f, "; {owner} failed {error:?}"),
    }
}

#[derive(Debug)]
pub struct ShutdownFailure(Box<ShutdownReport>);
impl ShutdownFailure {
    pub fn report(&self) -> &ShutdownReport {
        &self.0
    }
}
impl Display for ShutdownFailure {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        Display::fmt(&self.0, f)
    }
}
impl Error for ShutdownFailure {}

#[cfg(test)]
mod tests {
    use super::*;

    fn report_at(stage: ShutdownStage) -> ShutdownReport {
        let mut report = ShutdownReport::default();
        if stage == ShutdownStage::Drains {
            report.observe_catalogue(Err(CatalogueReadError::WorkerPanicked));
            report.observe_drain_deadline();
            return report;
        }
        report.observe_webhooks(Ok(()));
        report.observe_record(Ok(()));
        report.observe_catalogue(Err(CatalogueReadError::WorkerPanicked));
        report.observe_review_audit(Ok(()));
        if stage == ShutdownStage::Conversations {
            return report;
        }
        report.observe_conversations(Err(ConversationError::Audit));
        if stage == ShutdownStage::Servers {
            return report;
        }
        report.observe_servers(Ok(()));
        if stage == ShutdownStage::Native {
            return report;
        }
        report.observe_native(Err(NativeShutdownFailure::ListenerFault(
            PairingWorkerFault::Panic,
        )));
        report
    }

    #[test]
    fn display_names_every_subsystem_and_the_stage_reached() {
        let cases = [
            (
                ShutdownStage::Drains,
                "stage reached: drains; webhooks pending; webhooks exceeded deadline; record reader pending; catalogue reader failed WorkerPanicked; readers exceeded deadline; review audit pending; conversations not started; MCP stop not started; native drain not started",
            ),
            (
                ShutdownStage::Conversations,
                "stage reached: conversations; webhooks ok; record reader ok; catalogue reader failed WorkerPanicked; review audit ok; conversations pending; MCP stop not started; native drain not started",
            ),
            (
                ShutdownStage::Servers,
                "stage reached: MCP stop; webhooks ok; record reader ok; catalogue reader failed WorkerPanicked; review audit ok; conversations failed Audit; MCP stop pending; native drain not started",
            ),
            (
                ShutdownStage::Native,
                "stage reached: native drain; webhooks ok; record reader ok; catalogue reader failed WorkerPanicked; review audit ok; conversations failed Audit; MCP stop ok; native drain pending",
            ),
            (
                ShutdownStage::Complete,
                "stage reached: complete; webhooks ok; record reader ok; catalogue reader failed WorkerPanicked; review audit ok; conversations failed Audit; MCP stop ok; native drain failed ListenerFault(Panic)",
            ),
        ];
        for (stage, line) in cases {
            let report = report_at(stage);
            assert_eq!(report.stage(), stage);
            let failure = report.into_result().unwrap_err();
            assert_eq!(failure.to_string(), line);
        }
    }

    #[test]
    fn only_a_complete_report_with_every_outcome_ok_confirms() {
        let mut report = ShutdownReport::default();
        assert_eq!(report.stage(), ShutdownStage::Drains);
        assert!(!report.confirmed());
        report.observe_webhooks(Ok(()));
        report.observe_record(Ok(()));
        report.observe_catalogue(Ok(()));
        report.observe_review_audit(Ok(()));
        report.observe_conversations(Ok(()));
        report.observe_servers(Ok(()));
        assert_eq!(report.stage(), ShutdownStage::Native);
        assert!(
            !report.confirmed(),
            "an unknown native drain is not success"
        );
        report.observe_native(Ok(()));
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert!(report.confirmed());
        assert!(report.into_result().is_ok());
    }

    #[test]
    fn a_failed_held_read_drain_is_not_a_confirmed_shutdown() {
        let mut report = ShutdownReport::default();
        report.observe_webhooks(Ok(()));
        report.observe_record(Ok(()));
        report.observe_catalogue(Ok(()));
        report.observe_review_audit(Ok(()));
        report.observe_held_reads(Ok(()));
        report.observe_conversations(Ok(()));
        report.observe_servers(Ok(()));
        report.observe_native(Ok(()));
        assert!(report.confirmed(), "a drained one is success");
        let mut report = ShutdownReport::default();
        report.observe_webhooks(Ok(()));
        report.observe_record(Ok(()));
        report.observe_catalogue(Ok(()));
        report.observe_review_audit(Ok(()));
        report.observe_held_reads(Err(ArtifactReadError::WorkerPanicked));
        report.observe_conversations(Ok(()));
        report.observe_servers(Ok(()));
        report.observe_native(Ok(()));
        assert_eq!(report.stage(), ShutdownStage::Complete);
        assert_eq!(
            report.held_reads(),
            Some(&ArtifactReadError::WorkerPanicked)
        );
        assert_eq!(
            report.into_result().unwrap_err().to_string(),
            "stage reached: complete; webhooks ok; record reader ok; catalogue reader ok; review audit ok; conversations ok; held reads failed WorkerPanicked; MCP stop ok; native drain ok"
        );
    }

    #[test]
    #[should_panic(expected = "observed once")]
    fn an_outcome_is_observed_once() {
        let mut report = ShutdownReport::default();
        report.observe_review_audit(Ok(()));
        report.observe_review_audit(Err(ReviewNoticeAuditFailure::TimedOut));
    }

    #[test]
    fn webhook_failure_unknown_and_late_success_each_prevent_false_confirmation() {
        for outcome in [
            None,
            Some(Err(CredentialAdminError::Unavailable)),
            Some(Ok(())),
        ] {
            let mut report = ShutdownReport::default();
            report.observe_record(Ok(()));
            report.observe_catalogue(Ok(()));
            report.observe_review_audit(Ok(()));
            report.observe_conversations(Ok(()));
            report.observe_servers(Ok(()));
            report.observe_native(Ok(()));
            assert_eq!(report.stage(), ShutdownStage::Drains);
            assert!(
                !report.confirmed(),
                "unobserved webhook cleanup is not success"
            );
            report.observe_drain_deadline();
            if let Some(outcome) = outcome {
                report.observe_webhooks(outcome);
            }
            assert!(report.webhook_deadline_exceeded());
            assert!(
                !report.confirmed(),
                "failure, unknown or late completion cannot confirm"
            );
            assert!(report.to_string().contains("webhooks exceeded deadline"));
        }
    }
}
