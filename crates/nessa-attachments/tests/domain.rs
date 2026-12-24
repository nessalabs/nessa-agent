//! Attachment rules with no store, clock, socket, or runtime anywhere near them.
use super::*;
use nessa_agent_domain::{
    agent_execution::prompts::ImageReference,
    common::value_objects::{ImageMediaType, Sha256Digest},
};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;

const CONVERSATION: &str = "00000000-0000-4000-8000-0000000000a1";
const OTHER_CONVERSATION: &str = "00000000-0000-4000-8000-0000000000a2";

fn digest(byte: u8) -> Sha256Digest {
    Sha256Digest::from_bytes([byte; 32])
}
fn file(byte: u8, media_type: &str, size: u64) -> Attachment {
    Attachment::new(digest(byte), MediaType::parse(media_type).unwrap(), size).unwrap()
}
fn caller() -> Caller {
    Caller::new(PrincipalId::new("owner").unwrap(), "panel", "begin-1").unwrap()
}
fn ticket(conversation: &str, attachment: Attachment, issued_at_ms: u64) -> UploadTicket {
    UploadTicket::new(
        OrganizationId::new("org").unwrap(),
        ConversationId::new(conversation).unwrap(),
        attachment,
        caller(),
        TicketLifetime::starting(issued_at_ms).unwrap(),
    )
}
/// A book bounded only in total, for rules that are not about the narrower bounds.
fn book_of(total: usize) -> TicketBook {
    TicketBook::new(TicketLimits {
        total,
        per_organization: total,
        per_conversation: total,
    })
}
/// Issue a ticket that is not a repeat of one already outstanding.
fn issue(book: &mut TicketBook, byte: u8, ticket: UploadTicket) {
    assert_eq!(
        book.issue(fingerprint(byte), ticket),
        Ok(Issued { replaced: None })
    );
}
fn fingerprint(byte: u8) -> TicketFingerprint {
    TicketFingerprint::from_bytes([byte; 32])
}

#[test]
fn a_media_type_is_exactly_what_the_wire_pattern_accepts() {
    for accepted in [
        "image/png",
        "application/vnd.api+json",
        "text/x-c++",
        "a/b",
        "1a/2b",
    ] {
        assert_eq!(MediaType::parse(accepted).unwrap().as_str(), accepted);
    }
    let too_long = format!("image/{}", "a".repeat(122));
    assert_eq!(too_long.len(), 128);
    for refused in [
        "",
        "image",
        "image/",
        "/png",
        "Image/png",
        "image/PNG",
        "image/png; charset=utf-8",
        " image/png",
        "image/png ",
        "image/p ng",
        "image//png",
        "image/png/extra",
        ".image/png",
        "image/+png",
        "imagé/png",
        too_long.as_str(),
    ] {
        assert_eq!(
            MediaType::parse(refused),
            Err(AttachmentError::MediaType),
            "accepted {refused:?}"
        );
    }
    assert!(MediaType::parse(&too_long[..127]).is_ok());
    assert!(MediaType::parse("image/svg+xml").unwrap().is_image());
    // What a camera's raw file is declared as. Each is an image, so each is
    // normalized rather than kept as sent.
    for raw in [
        "image/x-adobe-dng",
        "image/x-canon-cr3",
        "image/x-nikon-nef",
        "image/x-sony-arw",
        "image/heic",
        "image/avif",
    ] {
        assert!(MediaType::parse(raw).unwrap().is_image(), "{raw}");
    }
    assert!(!MediaType::parse("application/image").unwrap().is_image());
}

#[test]
fn an_attachment_is_one_byte_to_twenty_mebibytes() {
    let png = || MediaType::parse("image/png").unwrap();
    for refused in [0, Attachment::MAX_BYTES + 1, u64::MAX] {
        assert_eq!(
            Attachment::new(digest(1), png(), refused),
            Err(AttachmentError::Size)
        );
    }
    for accepted in [1, Attachment::MAX_BYTES] {
        assert_eq!(
            Attachment::new(digest(1), png(), accepted).unwrap().size(),
            accepted
        );
    }
    // What the image library reads, and what the wire contract allows.
    assert_eq!(Attachment::MAX_BYTES, 64 * 1024 * 1024);
}

#[test]
fn an_image_reference_names_the_same_file_the_store_describes() {
    let image = ImageReference::new(digest(7), ImageMediaType::Webp, 9).unwrap();
    assert_eq!(Attachment::of_image(&image), file(7, "image/webp", 9));
    assert_eq!(file(7, "image/webp", 9).as_image(), Some(image));
    // Stored, but nothing a message can name: another encoding, or too large.
    assert_eq!(file(7, "image/bmp", 9).as_image(), None);
    assert_eq!(file(7, "application/pdf", 9).as_image(), None);
    assert_eq!(
        file(7, "image/png", ImageReference::MAX_BYTES + 1).as_image(),
        None
    );
    assert!(file(7, "image/png", ImageReference::MAX_BYTES)
        .as_image()
        .is_some());
}

#[test]
fn a_caller_is_nonblank_and_bounded_and_nothing_else() {
    let owner = || PrincipalId::new("owner").unwrap();
    for (surface, action) in [("", "a"), (" ", "a"), ("panel", ""), ("panel", " \n")] {
        assert_eq!(
            Caller::new(owner(), surface, action),
            Err(AttachmentError::Caller)
        );
    }
    // Whatever the conversation context accepts as a caller can be written
    // down here too, control characters included: evidence must never be
    // dropped because of how an identifier is spelled.
    for action in ["close\u{7}1", "line\nbreak", " padded ", "\u{0}"] {
        assert_eq!(
            Caller::new(owner(), "panel", action).unwrap().action_id(),
            action
        );
    }
    let longest = "a".repeat(256);
    assert!(Caller::new(owner(), &longest, &longest).is_ok());
    assert!(Caller::new(owner(), "panel", &"a".repeat(257)).is_err());
    // 256 bytes, not 256 characters.
    assert!(Caller::new(owner(), "panel", &"é".repeat(129)).is_err());
}

#[test]
fn a_ticket_lives_five_minutes_and_is_refused_only_after_its_last_millisecond() {
    let lifetime = TicketLifetime::starting(1_000).unwrap();
    assert_eq!(lifetime.issued_at_ms(), 1_000);
    assert_eq!(lifetime.expires_at_ms(), 1_000 + TICKET_LIFETIME_MS);
    assert_eq!(TICKET_LIFETIME_MS, 300_000);
    assert!(lifetime.is_usable_at(1_000));
    assert!(lifetime.is_usable_at(1_000 + TICKET_LIFETIME_MS - 1));
    assert!(lifetime.is_usable_at(1_000 + TICKET_LIFETIME_MS));
    assert!(!lifetime.is_usable_at(1_000 + TICKET_LIFETIME_MS + 1));
    assert!(!lifetime.is_usable_at(u64::MAX));
    // A clock that went backwards proves nothing about expiry.
    assert!(lifetime.is_usable_at(0));
    assert_eq!(
        TicketLifetime::starting(u64::MAX - TICKET_LIFETIME_MS + 1),
        Err(AttachmentError::Lifetime)
    );
    assert!(TicketLifetime::starting(u64::MAX - TICKET_LIFETIME_MS).is_ok());
}

#[test]
fn received_bytes_must_be_exactly_the_described_file() {
    let ticket = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    assert_eq!(ticket.check_received(10, digest(1)), Ok(()));
    assert_eq!(
        ticket.check_received(9, digest(1)),
        Err(UploadMismatch::Size)
    );
    assert_eq!(
        ticket.check_received(11, digest(1)),
        Err(UploadMismatch::Size)
    );
    assert_eq!(
        ticket.check_received(10, digest(2)),
        Err(UploadMismatch::Digest)
    );
    // Both wrong is a size mismatch: a digest of the wrong bytes says nothing.
    assert_eq!(
        ticket.check_received(11, digest(2)),
        Err(UploadMismatch::Size)
    );
    assert!(!ticket.is_exceeded_by(10));
    assert!(ticket.is_exceeded_by(11));
}

#[test]
fn a_hold_answers_only_for_the_owner_conversation_and_file_it_names() {
    let ticket = ticket(CONVERSATION, file(1, "image/heic", 10), 50);
    let hold = Hold::from_upload(&ticket, file(2, "image/jpeg", 8), 60).unwrap();
    let organization = OrganizationId::new("org").unwrap();
    let conversation = ConversationId::new(CONVERSATION).unwrap();
    assert!(hold.keeps(&organization, &conversation, &file(2, "image/jpeg", 8)));
    assert!(hold.came_from(&organization, &conversation, &file(1, "image/heic", 10)));
    assert_eq!(hold.uploaded_by(), &caller());
    assert_eq!(hold.ticket_issued_at_ms(), 50);
    assert_eq!(hold.uploaded_at_ms(), 60);

    // Each of these is valid on its own and wrong in one fact only.
    for stored in [
        file(3, "image/jpeg", 8),
        file(2, "image/png", 8),
        file(2, "image/jpeg", 9),
        // The uploaded file is not what is kept, and must not pass for it.
        file(1, "image/heic", 10),
    ] {
        assert!(
            !hold.keeps(&organization, &conversation, &stored),
            "{stored:?}"
        );
    }
    for uploaded in [
        file(9, "image/heic", 10),
        file(1, "image/png", 10),
        file(1, "image/heic", 11),
        file(2, "image/jpeg", 8),
    ] {
        assert!(
            !hold.came_from(&organization, &conversation, &uploaded),
            "{uploaded:?}"
        );
    }
    let other_organization = OrganizationId::new("Org").unwrap();
    let other_conversation = ConversationId::new(OTHER_CONVERSATION).unwrap();
    let stored = file(2, "image/jpeg", 8);
    assert!(!hold.keeps(&other_organization, &conversation, &stored));
    assert!(!hold.keeps(&organization, &other_conversation, &stored));
    assert!(!hold.came_from(&other_organization, &conversation, hold.uploaded()));
    assert!(!hold.came_from(&organization, &other_conversation, hold.uploaded()));
}

#[test]
fn only_an_image_may_be_stored_as_something_else_and_it_stays_an_image() {
    let text = ticket(CONVERSATION, file(1, "text/plain", 10), 0);
    assert!(Hold::from_upload(&text, file(1, "text/plain", 10), 1).is_some());
    for changed in [
        file(2, "text/plain", 10),
        file(1, "text/markdown", 10),
        file(1, "text/plain", 9),
        file(2, "image/png", 5),
    ] {
        assert!(Hold::from_upload(&text, changed, 1).is_none());
    }
    let image = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    assert!(Hold::from_upload(&image, file(1, "image/png", 10), 1).is_some());
    assert!(Hold::from_upload(&image, file(2, "image/jpeg", 4), 1).is_some());
    assert!(Hold::from_upload(&image, file(2, "application/pdf", 4), 1).is_none());
    // Still an image, but not one a message could ever name.
    assert!(Hold::from_upload(&image, file(2, "image/bmp", 4), 1).is_none());
    assert!(Hold::from_upload(&image, file(2, "image/heic", 4), 1).is_none());
    let oversized = file(2, "image/png", ImageReference::MAX_BYTES + 1);
    assert!(Hold::from_upload(&image, oversized, 1).is_none());
}

#[test]
fn a_ticket_leaves_the_book_once_and_only_by_its_own_fingerprint() {
    let mut book = book_of(4);
    let first = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    let second = ticket(OTHER_CONVERSATION, file(2, "image/png", 10), 0);
    issue(&mut book, 1, first.clone());
    issue(&mut book, 2, second.clone());

    assert_eq!(book.redeem(&fingerprint(3), 1), Redemption::Unknown);
    assert_eq!(book.outstanding(), 2);
    assert_eq!(book.redeem(&fingerprint(2), 1), Redemption::Usable(second));
    assert_eq!(book.redeem(&fingerprint(2), 1), Redemption::Unknown);
    assert_eq!(book.outstanding(), 1);
    assert_eq!(book.redeem(&fingerprint(1), 1), Redemption::Usable(first));
    assert_eq!(book.outstanding(), 0);
}

#[test]
fn an_expired_ticket_is_returned_as_expired_whether_presented_or_swept() {
    let mut book = book_of(4);
    let early = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    let late = ticket(CONVERSATION, file(2, "image/png", 10), 1_000);
    issue(&mut book, 1, early.clone());
    issue(&mut book, 2, late.clone());

    assert!(book.expire(TICKET_LIFETIME_MS).is_empty());
    // Presented one millisecond late: it leaves the book, as expired, once.
    assert_eq!(
        book.redeem(&fingerprint(1), TICKET_LIFETIME_MS + 1),
        Redemption::Expired(early)
    );
    assert_eq!(
        book.redeem(&fingerprint(1), TICKET_LIFETIME_MS + 1),
        Redemption::Unknown
    );
    assert!(book.expire(TICKET_LIFETIME_MS + 1_000).is_empty());
    assert_eq!(book.expire(TICKET_LIFETIME_MS + 1_001), vec![late]);
    assert!(book.expire(u64::MAX).is_empty());
    assert_eq!(book.outstanding(), 0);
}

#[test]
fn a_full_book_refuses_new_tickets_until_old_ones_are_accounted_for() {
    let mut book = book_of(2);
    for byte in [1, 2] {
        let outstanding = ticket(CONVERSATION, file(byte, "image/png", 10), 0);
        issue(&mut book, byte, outstanding);
    }
    let third = || ticket(CONVERSATION, file(3, "image/png", 10), u64::MAX / 2);
    assert_eq!(book.issue(fingerprint(3), third()), Err(BookFull::Total));
    // Expired tickets still count until their expiry has been handed over.
    assert_eq!(book.issue(fingerprint(3), third()), Err(BookFull::Total));
    assert_eq!(book.expire(u64::MAX / 2).len(), 2);
    issue(&mut book, 3, third());
    assert_eq!(book.outstanding(), 1);
    assert_eq!(
        book_of(0).issue(fingerprint(1), third()),
        Err(BookFull::Total)
    );
}

#[test]
fn a_conversation_that_lets_go_takes_its_own_tickets_with_it_and_nobody_elses() {
    let mut book = book_of(8);
    let mine = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    let mine_too = ticket(CONVERSATION, file(2, "image/png", 10), 5);
    let theirs = ticket(OTHER_CONVERSATION, file(1, "image/png", 10), 0);
    let foreign = UploadTicket::new(
        OrganizationId::new("other-org").unwrap(),
        ConversationId::new(CONVERSATION).unwrap(),
        file(1, "image/png", 10),
        caller(),
        TicketLifetime::starting(0).unwrap(),
    );
    for (byte, issued) in [(1, &mine), (2, &theirs), (3, &mine_too), (4, &foreign)] {
        issue(&mut book, byte, issued.clone());
    }
    let organization = OrganizationId::new("org").unwrap();
    let conversation = ConversationId::new(CONVERSATION).unwrap();
    assert_eq!(
        book.withdraw(&organization, &conversation),
        [mine, mine_too]
    );
    assert!(book.withdraw(&organization, &conversation).is_empty());
    // Gone for good, and the others untouched.
    assert_eq!(book.redeem(&fingerprint(1), 1), Redemption::Unknown);
    assert_eq!(book.redeem(&fingerprint(2), 1), Redemption::Usable(theirs));
    assert_eq!(book.redeem(&fingerprint(4), 1), Redemption::Usable(foreign));
}

#[test]
fn the_same_request_made_again_replaces_its_ticket_instead_of_adding_one() {
    let mut book = book_of(2);
    let first = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    let again = ticket(CONVERSATION, file(1, "image/png", 10), 9);
    assert_eq!(
        book.issue(fingerprint(1), first.clone()),
        Ok(Issued { replaced: None })
    );
    // Same caller, action, conversation and file; only the time differs.
    assert_eq!(
        book.issue(fingerprint(2), again.clone()),
        Ok(Issued {
            replaced: Some(first)
        })
    );
    assert_eq!(book.outstanding(), 1);
    assert_eq!(book.redeem(&fingerprint(1), 10), Redemption::Unknown);
    // A full book still takes the repeat: the ticket it replaces makes room.
    let elsewhere = ticket(OTHER_CONVERSATION, file(1, "image/png", 10), 0);
    issue(&mut book, 3, elsewhere);
    assert_eq!(
        book.issue(fingerprint(4), again.clone()),
        Ok(Issued {
            replaced: Some(again.clone())
        })
    );
    assert_eq!(book.outstanding(), 2);

    // Anything else about the request differing makes it another request.
    let other_action = UploadTicket::new(
        OrganizationId::new("org").unwrap(),
        ConversationId::new(CONVERSATION).unwrap(),
        file(1, "image/png", 10),
        Caller::new(PrincipalId::new("owner").unwrap(), "panel", "begin-2").unwrap(),
        TicketLifetime::starting(9).unwrap(),
    );
    for different in [
        other_action,
        ticket(CONVERSATION, file(1, "image/jpeg", 10), 9),
        ticket(CONVERSATION, file(2, "image/png", 10), 9),
    ] {
        assert!(!again.repeats(&different));
        assert_eq!(book.issue(fingerprint(5), different), Err(BookFull::Total));
    }
    assert_eq!(book.redeem(&fingerprint(4), 10), Redemption::Usable(again));
}

#[test]
fn one_conversation_cannot_take_its_organizations_tickets_nor_one_organization_everyones() {
    let mut book = TicketBook::new(TicketLimits {
        total: 5,
        per_organization: 3,
        per_conversation: 2,
    });
    let issued_to = |organization: &str, conversation: &str, byte: u8| {
        UploadTicket::new(
            OrganizationId::new(organization).unwrap(),
            ConversationId::new(conversation).unwrap(),
            file(byte, "image/png", 10),
            caller(),
            TicketLifetime::starting(0).unwrap(),
        )
    };
    for byte in [1, 2] {
        issue(&mut book, byte, issued_to("org", CONVERSATION, byte));
    }
    assert_eq!(
        book.issue(fingerprint(3), issued_to("org", CONVERSATION, 3)),
        Err(BookFull::Conversation)
    );
    issue(&mut book, 3, issued_to("org", OTHER_CONVERSATION, 3));
    assert_eq!(
        book.issue(fingerprint(4), issued_to("org", OTHER_CONVERSATION, 4)),
        Err(BookFull::Organization)
    );
    // Another organization is not affected by either, until the total.
    for byte in [4, 5] {
        issue(&mut book, byte, issued_to("other", CONVERSATION, byte));
    }
    assert_eq!(
        book.issue(fingerprint(6), issued_to("third", CONVERSATION, 6)),
        Err(BookFull::Total)
    );
    // A refusal changed nothing.
    assert_eq!(book.outstanding(), 5);
}

#[test]
fn a_ticket_nobody_was_given_can_be_taken_back_by_its_own_fingerprint_only() {
    let mut book = book_of(4);
    let kept = ticket(CONVERSATION, file(1, "image/png", 10), 0);
    issue(&mut book, 1, kept.clone());
    let unrecorded = ticket(CONVERSATION, file(2, "image/png", 10), 0);
    issue(&mut book, 2, unrecorded);
    book.withdraw_unissued(&fingerprint(2));
    book.withdraw_unissued(&fingerprint(9));
    assert_eq!(book.outstanding(), 1);
    assert_eq!(book.redeem(&fingerprint(1), 1), Redemption::Usable(kept));
}

#[test]
fn a_fingerprint_matches_only_itself_and_never_prints_itself() {
    assert!(fingerprint(1).matches(&fingerprint(1)));
    assert!(!fingerprint(1).matches(&fingerprint(2)));
    let mut nearly = [1_u8; 32];
    nearly[31] = 0;
    assert!(!fingerprint(1).matches(&TicketFingerprint::from_bytes(nearly)));
    assert_eq!(format!("{:?}", fingerprint(0xab)), "TicketFingerprint(..)");
}

#[test]
fn artifact_ids_preserve_one_minted_lifetime_without_name_or_content_attributes() {
    let first = ArtifactId::from_generation("minted-first");
    let second = ArtifactId::from_generation("minted-second");
    assert_ne!(first, second);
    assert_eq!(ArtifactId::from_generation("minted-first"), first);
    assert_eq!(ArtifactId::parse(first.as_str()), Ok(first.clone()));
    assert_eq!(
        ArtifactId::parse(&first.as_str().to_uppercase()),
        Err(InvalidArtifactId)
    );
    assert_eq!(ArtifactId::parse("../path"), Err(InvalidArtifactId));
    assert_eq!(ArtifactId::parse(&"a".repeat(65)), Err(InvalidArtifactId));
    assert_eq!(ArtifactId::parse(&"g".repeat(64)), Err(InvalidArtifactId));
}

#[test]
fn a_ticket_secret_never_formats_itself() {
    use crate::application::TicketSecret;
    let secret = TicketSecret::from_bytes([0xab; 32]);
    assert_eq!(format!("{secret:?}"), "TicketSecret(..)");
    assert_eq!(TicketSecret::parse(&secret.expose()), Some(secret));
}
