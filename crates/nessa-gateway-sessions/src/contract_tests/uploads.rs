use nessa_agent_domain::common::value_objects::Sha256Digest;
use nessa_attachments::application::{
    AttachmentCaller, BeginError, BeginOutcome, BeginUpload, UploadError, UploadRejection,
};
use nessa_attachments::entrypoint::socket::{PieceError, PieceOutcome};

use crate::attachments::{Piece, Uploads};

pub trait UploadsHarness: Sync {
    fn uploads(&self) -> &dyn Uploads;

    fn owner(&self) -> AttachmentCaller;

    fn chat(&self) -> String;

    fn digest(&self, bytes: &[u8]) -> Sha256Digest;
}

struct Sending<'a> {
    harness: &'a dyn UploadsHarness,
    bytes: &'a [u8],
}

impl Sending<'_> {
    async fn begin(&self, request_id: &str) -> Result<BeginOutcome, BeginError> {
        let asked = BeginUpload {
            conversation_id: self.harness.chat(),
            request_id: request_id.to_owned(),
            digest: self.harness.digest(self.bytes).to_string(),
            media_type: "text/plain".to_owned(),
            size: self.bytes.len() as u64,
        };
        let uploads = self.harness.uploads();
        uploads.begin(self.harness.owner(), asked).await
    }

    async fn ticket(&self, request_id: &str) -> String {
        match self.begin(request_id).await {
            Ok(BeginOutcome::UploadRequired { ticket, .. }) => ticket.expose(),
            other => panic!("a ticket was expected: {other:?}"),
        }
    }

    async fn write(
        &self,
        ticket: &str,
        offset: usize,
        bytes: &[u8],
        last: bool,
    ) -> Result<PieceOutcome, PieceError> {
        let piece = Piece {
            ticket: ticket.to_owned(),
            offset: offset as u64,
            bytes: bytes.to_vec(),
            last,
        };
        self.harness.uploads().write(piece).await
    }
}

pub async fn uploads_contract(harness: &dyn UploadsHarness) {
    a_file_arrives_in_pieces(harness).await;
    a_whole_file_sent_again_has_no_ticket(harness).await;
    a_piece_out_of_order_ends_it(harness).await;
    too_few_bytes_are_refused(harness).await;
    a_ticket_nobody_gave_is_refused(harness).await;
}

async fn a_file_arrives_in_pieces(harness: &dyn UploadsHarness) {
    let bytes = b"arrives in pieces".as_slice();
    let sending = Sending { harness, bytes };
    let ticket = sending.ticket("pieces").await;
    let first = sending.write(&ticket, 0, &bytes[..7], false).await;
    assert!(matches!(first, Ok(PieceOutcome::Taken { received: 7 })));
    let last = sending.write(&ticket, 7, &bytes[7..], true).await;
    let Ok(PieceOutcome::Stored(stored)) = last else {
        panic!("a stored file was expected: {last:?}");
    };
    assert_eq!(stored.size(), bytes.len() as u64);
    assert_eq!(stored.digest(), harness.digest(bytes));
    let again = sending.begin("again").await;
    let Ok(BeginOutcome::Stored(held)) = again else {
        panic!("the kept file was expected: {again:?}");
    };
    assert_eq!(held, stored);
}

async fn a_whole_file_sent_again_has_no_ticket(harness: &dyn UploadsHarness) {
    let bytes = b"in one piece".as_slice();
    let sending = Sending { harness, bytes };
    let ticket = sending.ticket("whole").await;
    let sent = sending.write(&ticket, 0, bytes, true).await;
    assert!(matches!(sent, Ok(PieceOutcome::Stored(_))), "{sent:?}");
    let again = sending.write(&ticket, 0, bytes, true).await;
    let spent = matches!(again, Err(PieceError::Upload(UploadError::TicketInvalid)));
    assert!(spent, "{again:?}");
    let held = sending.begin("whole-again").await;
    assert!(matches!(held, Ok(BeginOutcome::Stored(_))), "{held:?}");
}

async fn a_piece_out_of_order_ends_it(harness: &dyn UploadsHarness) {
    let bytes = b"out of order".as_slice();
    let sending = Sending { harness, bytes };
    let ticket = sending.ticket("order").await;
    let first = sending.write(&ticket, 0, &bytes[..3], false).await;
    assert!(matches!(first, Ok(PieceOutcome::Taken { received: 3 })));
    let gap = sending.write(&ticket, 5, &bytes[5..], true).await;
    assert!(matches!(gap, Err(PieceError::OutOfOrder)), "{gap:?}");
    let ended = sending.write(&ticket, 3, &bytes[3..], true).await;
    assert!(matches!(ended, Err(PieceError::OutOfOrder)), "{ended:?}");
}

async fn too_few_bytes_are_refused(harness: &dyn UploadsHarness) {
    let bytes = b"too few bytes".as_slice();
    let sending = Sending { harness, bytes };
    let ticket = sending.ticket("few").await;
    let short = sending.write(&ticket, 0, &bytes[..3], true).await;
    let Err(PieceError::Upload(UploadError::Rejected { reason, .. })) = short else {
        panic!("a refusal was expected: {short:?}");
    };
    assert_eq!(reason, UploadRejection::SizeMismatch);
}

async fn a_ticket_nobody_gave_is_refused(harness: &dyn UploadsHarness) {
    let bytes = b"nobody gave it".as_slice();
    let sending = Sending { harness, bytes };
    let none = sending.write("not a ticket", 0, bytes, true).await;
    assert!(matches!(none, Err(PieceError::TicketInvalid)), "{none:?}");
    let other = "f0".repeat(32);
    let none = sending.write(&other, 0, bytes, true).await;
    let invalid = matches!(none, Err(PieceError::Upload(UploadError::TicketInvalid)));
    assert!(invalid, "{none:?}");
}
