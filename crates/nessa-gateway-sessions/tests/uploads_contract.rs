use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_attachments::application::{AttachmentCaller, AttachmentLimits};
use nessa_attachments::entrypoint::socket::SocketUploads;
use nessa_attachments::test_support::{caller, digest_of, Fixture, CONVERSATION};
use nessa_gateway_sessions::contract_tests::{uploads_contract, UploadsHarness};
use nessa_gateway_sessions::stand_ins::StandInUploads;
use nessa_gateway_sessions::{ServiceUploads, Uploads};

struct Harness<U>(U);

impl<U: Uploads> UploadsHarness for Harness<U> {
    fn uploads(&self) -> &dyn Uploads {
        &self.0
    }

    fn owner(&self) -> AttachmentCaller {
        caller("org", "owner")
    }

    fn chat(&self) -> String {
        CONVERSATION.to_owned()
    }

    fn digest(&self, bytes: &[u8]) -> Sha256Digest {
        digest_of(bytes)
    }
}

#[tokio::test]
async fn spec_sessarea_069_pieces_arrive_the_same_at_the_real_service() {
    let kept = Fixture::new(AttachmentLimits::default());
    let in_pieces = SocketUploads::default();
    let uploads = ServiceUploads {
        service: kept.service.clone(),
        in_pieces: in_pieces.clone(),
    };
    uploads_contract(&Harness(uploads)).await;
    assert_eq!(in_pieces.in_progress(), 0);
}

#[tokio::test]
async fn spec_sessarea_069_pieces_arrive_the_same_at_the_stand_in() {
    uploads_contract(&Harness(StandInUploads::default())).await;
}
