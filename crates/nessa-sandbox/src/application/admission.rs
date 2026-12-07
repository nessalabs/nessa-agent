use std::sync::Arc;

use nessa_protocol::sandbox_runner::{
    self, Adopt, EgressHost, EgressPolicy, Hello, RefusedReason, Secret, WorkloadCertificatePem,
};

use crate::domain::lifecycle::HelloRefusal;

use super::{
    metering::hello_measures, Admitted, AllowSet, ControllerError, ProviderKind, SandboxController,
    SandboxMeasure, SandboxMeter, WakePhase, WorkloadIssuer, SESSION_TTL, WORKLOAD_TTL,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdoptionConfig {
    pub proxy: String,
    pub idle_report_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Adoption {
    pub admitted: Admitted,
    pub allow: AllowSet,
    pub adopt: Adopt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Refused(pub RefusedReason);

pub struct RunnerAdmission {
    controller: Arc<SandboxController>,
    issuer: Arc<dyn WorkloadIssuer>,
    config: AdoptionConfig,
    meter: Option<(Arc<dyn SandboxMeter>, ProviderKind)>,
}

fn retry_later(error: &ControllerError) -> Refused {
    tracing::info!(%error, "a runner hello was not decided; it redials");
    Refused(RefusedReason::NotLeading)
}

impl RunnerAdmission {
    pub fn new(
        controller: Arc<SandboxController>,
        issuer: Arc<dyn WorkloadIssuer>,
        config: AdoptionConfig,
    ) -> Self {
        Self {
            controller,
            issuer,
            config,
            meter: None,
        }
    }

    pub fn metered(mut self, meter: Arc<dyn SandboxMeter>, provider: ProviderKind) -> Self {
        self.meter = Some((meter, provider));
        self
    }

    fn measure(&self, measures: impl FnOnce(ProviderKind) -> Vec<SandboxMeasure>) {
        if let Some((meter, provider)) = &self.meter {
            for measure in measures(*provider) {
                meter.measure(measure);
            }
        }
    }

    pub fn adopted_after(&self, millis: u64) {
        self.measure(|provider| {
            vec![SandboxMeasure::WakePhase {
                provider,
                phase: WakePhase::Adopt,
                millis,
            }]
        });
    }

    pub async fn admit(&self, hello: &Hello) -> Result<Adoption, Refused> {
        let decided = self.decide(hello).await;
        match &decided {
            Ok(_) => self.measure(|provider| hello_measures(provider, hello)),
            Err(Refused(reason)) => self.measure(|provider| {
                vec![SandboxMeasure::HelloRefused {
                    provider,
                    reason: *reason,
                }]
            }),
        }
        decided
    }

    pub fn controller(&self) -> &Arc<SandboxController> {
        &self.controller
    }

    async fn decide(&self, hello: &Hello) -> Result<Adoption, Refused> {
        if hello.protocol != sandbox_runner::fingerprint() {
            return Err(Refused(RefusedReason::ProtocolMismatch));
        }
        let presented = self
            .controller
            .tokens()
            .verify(hello, self.controller.now_ms())
            .map_err(|refusal| {
                tracing::info!(?refusal, sandbox = %hello.sandbox, "runner credential refused");
                Refused(RefusedReason::BadCredential)
            })?;
        let admitted = match self
            .controller
            .admit(&presented.key, presented.instance)
            .map_err(|error| retry_later(&error))?
        {
            Ok(admitted) => admitted,
            Err(refusal) => {
                return Err(Refused(match refusal {
                    HelloRefusal::ForeignIncarnation => RefusedReason::ForeignIncarnation,
                    HelloRefusal::ForeignGeneration => RefusedReason::ForeignGeneration,
                    HelloRefusal::Superseded => RefusedReason::Superseded,
                    HelloRefusal::Destroyed => RefusedReason::Destroyed,
                }))
            }
        };
        self.adoption(admitted, 0).await
    }

    pub async fn renew(&self, admitted: &Admitted, revision: u64) -> Result<Adoption, Refused> {
        if !self
            .controller
            .serving(&admitted.key, admitted.instance)
            .map_err(|error| retry_later(&error))?
        {
            return Err(Refused(RefusedReason::Superseded));
        }
        self.adoption(admitted.clone(), revision).await
    }

    pub async fn allow_set(&self, admitted: &Admitted) -> Result<AllowSet, Refused> {
        self.controller
            .egress()
            .derive(&admitted.conversation)
            .await
            .map_err(|error| retry_later(&ControllerError::Egress(error)))
    }

    pub async fn reading(
        &self,
        admitted: &Admitted,
    ) -> Result<crate::application::EgressReading, Refused> {
        self.controller
            .egress()
            .reading(&admitted.conversation)
            .await
            .map_err(|error| retry_later(&ControllerError::Egress(error)))
    }

    async fn adoption(&self, admitted: Admitted, revision: u64) -> Result<Adoption, Refused> {
        let term = self.controller.term().clone();
        let now_ms = self.controller.now_ms();
        let session = self
            .controller
            .tokens()
            .session(
                &admitted.key,
                admitted.instance,
                now_ms.saturating_add(millis(SESSION_TTL)),
            )
            .map_err(|error| retry_later(&ControllerError::Sign(error)))?;
        let certificate = self
            .issuer
            .issue(&admitted.key, &term.deployment, WORKLOAD_TTL)
            .await
            .map_err(|error| retry_later(&ControllerError::Runner(error.to_string())))?;
        let allow = self.allow_set(&admitted).await?;
        let cert_pem = first_pem(&certificate.chain_pem);
        let adopt = Adopt {
            epoch: term.epoch.get(),
            store_incarnation: term.store.to_string(),
            session: Secret(session),
            proxy: self.config.proxy.clone(),
            workload_certificate: WorkloadCertificatePem {
                cert_pem,
                key_pem: Secret(certificate.key_pem.to_string()),
                chain_pem: certificate.chain_pem.clone(),
                subject: admitted.key.workload_name(&term.deployment),
                expires_at_ms: certificate.not_after_ms,
            },
            egress_policy: egress_policy(&allow, revision),
            idle_report_ms: self.config.idle_report_ms,
        };
        Ok(Adoption {
            admitted,
            allow,
            adopt,
        })
    }
}

pub fn egress_policy(allow: &AllowSet, revision: u64) -> EgressPolicy {
    EgressPolicy {
        revision,
        hosts: allow
            .hosts
            .iter()
            .map(|candidate| EgressHost {
                host: candidate.host.as_str().to_owned(),
                port: candidate.port,
            })
            .collect(),
        git_hosts: allow
            .git_hosts
            .iter()
            .map(|host| host.as_str().to_owned())
            .collect(),
    }
}

fn first_pem(chain: &str) -> String {
    const END: &str = "-----END CERTIFICATE-----";
    match chain.find(END) {
        Some(at) => format!("{}\n", &chain[..at + END.len()]),
        None => chain.to_owned(),
    }
}

fn millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
