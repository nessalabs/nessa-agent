use super::support::*;
use crate::vendors::{AcpProgram, BindingRequest};
use nessa_agent_engine::agent_execution::providers::{
    AgentProgram, CredentialEnvironment, NativeHooksSwitch, ProcessAdmission, ProviderOpenRequest,
};
use nessa_types::agents::{
    launch::{OpeningLease, OpeningPurpose, OpeningRefusal, Unrecorded},
    AgentId,
};
use std::sync::Mutex;

struct Asked {
    purposes: Mutex<Vec<OpeningPurpose>>,
    refuses: bool,
}

impl Asked {
    fn new(refuses: bool) -> Arc<Self> {
        Arc::new(Self {
            purposes: Mutex::default(),
            refuses,
        })
    }
}

impl ProcessAdmission for Asked {
    fn admit(&self, purpose: OpeningPurpose) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        self.purposes.lock().unwrap().push(purpose);
        if self.refuses {
            Err(OpeningRefusal { code: "refused" })
        } else {
            Ok(Box::new(Unrecorded))
        }
    }
}

fn credential(value: &str) -> CredentialEnvironment {
    CredentialEnvironment::from([("NESSA_FIXTURE_CREDENTIAL".into(), value.into())])
}

#[tokio::test]
async fn spec_program_001_bound_with_this_start() {
    let (root, mut config, model) = test_acp_configuration("identity-credentials", 16);
    config
        .environment
        .insert("CLAUDE_CONFIG_DIR".into(), "/fixture/config-a".into());
    config.credential_environment = credential("composed-long-ago");
    let program = AcpProgram::new(
        AgentId::CLAUDE,
        BindingRequest {
            config,
            model,
            limits: TokenLimits::new(900, 100).unwrap(),
            audit: Arc::new(RecordingAudit::default()),
            prompt: None,
            approval_mode: ApprovalMode::Ask,
            native_hooks: NativeHooksSwitch::off(),
            state_directory: root.path().join("claude"),
            sign_in_folder: None,
            admission: None,
            standard: None,
        },
    );
    assert_eq!(program.credentials(), &credential("composed-long-ago"));
    let started = || {
        std::fs::read_to_string(root.path().join("launches")).map_or(0, |launches| {
            serde_json::from_str::<Vec<u32>>(&launches).unwrap().len()
        })
    };

    let mut identities = Vec::new();
    for (count, secret) in ["synthetic-secret-one", "synthetic-secret-two"]
        .into_iter()
        .enumerate()
    {
        let asked = Asked::new(false);
        let bound = program.bind(credential(secret), asked.clone()).unwrap();
        assert!(asked.purposes.lock().unwrap().is_empty());
        let opened = bound
            .provider
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .expect("the program gets this start's credential");
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        assert_eq!(*asked.purposes.lock().unwrap(), [OpeningPurpose::Turn]);
        assert_eq!(started(), count + 1);
        identities.push(bound.provider.identity());
    }
    assert_eq!(identities[0], identities[1]);

    let refusing = Asked::new(true);
    let refused = program
        .bind(credential("synthetic-secret-one"), refusing.clone())
        .unwrap()
        .provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await;
    assert!(refused.is_err());
    assert_eq!(*refusing.purposes.lock().unwrap(), [OpeningPurpose::Turn]);
    assert_eq!(started(), 2);
}
