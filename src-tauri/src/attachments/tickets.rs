use std::collections::VecDeque;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

pub const MOST_TICKETS: usize = 1024;

pub const TICKET_LIFETIME: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, PartialEq, Eq)]
pub struct TicketSecret([u8; 32]);

impl TicketSecret {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn parse(value: &str) -> Option<Self> {
        if value.len() != 64 {
            return None;
        }
        let mut bytes = [0_u8; 32];
        let (pairs, _) = value.as_bytes().as_chunks::<2>();
        for (byte, [high, low]) in bytes.iter_mut().zip(pairs) {
            *byte = (nibble(*high)? << 4) | nibble(*low)?;
        }
        Some(Self(bytes))
    }

    pub fn expose(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn fingerprint(&self) -> [u8; 32] {
        Sha256::digest(self.0).into()
    }
}

impl fmt::Debug for TicketSecret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TicketSecret(..)")
    }
}

fn nibble(digit: u8) -> Option<u8> {
    match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Redeemed {
    Path(PathBuf),
    AlreadyUsed,
    Expired,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoTicket {
    pub detail: String,
}

pub trait AttachmentTickets: Send + Sync {
    fn mint(&self, path: &Path) -> Result<String, NoTicket>;

    fn redeem(&self, ticket: &str) -> Redeemed;
}

#[derive(Debug)]
struct Stub {
    fingerprint: [u8; 32],
    path: Option<PathBuf>,
    minted: Instant,
    spent: bool,
}

#[derive(Debug)]
pub struct TicketBook {
    most: usize,
    lifetime: Duration,
    minted: VecDeque<Stub>,
}

impl TicketBook {
    pub fn new(most: usize, lifetime: Duration) -> Self {
        Self {
            most,
            lifetime,
            minted: VecDeque::new(),
        }
    }

    #[cfg(test)]
    pub fn held(&self) -> usize {
        self.minted.len()
    }

    pub fn mint(&mut self, secret: &TicketSecret, path: PathBuf, now: Instant) {
        self.minted.push_back(Stub {
            fingerprint: secret.fingerprint(),
            path: Some(path),
            minted: now,
            spent: false,
        });
        while self.minted.len() > self.most {
            self.minted.pop_front();
        }
    }

    pub fn redeem(&mut self, secret: &TicketSecret, now: Instant) -> Redeemed {
        let fingerprint = secret.fingerprint();
        let lifetime = self.lifetime;
        let Some(stub) = self
            .minted
            .iter_mut()
            .find(|stub| stub.fingerprint == fingerprint)
        else {
            return Redeemed::Unknown;
        };

        if stub.spent {
            return Redeemed::AlreadyUsed;
        }
        if now.duration_since(stub.minted) >= lifetime {
            stub.path = None;
            return Redeemed::Expired;
        }
        stub.spent = true;
        match stub.path.take() {
            Some(path) => Redeemed::Path(path),
            None => Redeemed::Unknown,
        }
    }
}

struct MintedTickets(Mutex<TicketBook>);

impl MintedTickets {
    fn book(&self) -> MutexGuard<'_, TicketBook> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl AttachmentTickets for MintedTickets {
    fn mint(&self, path: &Path) -> Result<String, NoTicket> {
        let mut bytes = [0_u8; 32];
        getrandom::fill(&mut bytes).map_err(|error| NoTicket {
            detail: format!("the operating system's random source did not answer: {error}"),
        })?;
        let secret = TicketSecret::from_bytes(bytes);
        self.book()
            .mint(&secret, path.to_path_buf(), nessa_timer::clock::os::now());
        Ok(secret.expose())
    }

    fn redeem(&self, ticket: &str) -> Redeemed {
        let Some(secret) = TicketSecret::parse(ticket) else {
            return Redeemed::Unknown;
        };
        self.book().redeem(&secret, nessa_timer::clock::os::now())
    }
}

pub fn attachment_tickets() -> Arc<dyn AttachmentTickets> {
    Arc::new(MintedTickets(Mutex::new(TicketBook::new(
        MOST_TICKETS,
        TICKET_LIFETIME,
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(nth: u8) -> TicketSecret {
        let mut bytes = [0_u8; 32];
        bytes[0] = nth;
        TicketSecret::from_bytes(bytes)
    }

    fn path(name: &str) -> PathBuf {
        ["/Users/dev/Pictures", name].iter().collect()
    }

    fn book() -> TicketBook {
        TicketBook::new(8, Duration::from_secs(600))
    }

    #[test]
    fn a_minted_ticket_answers_with_the_path_it_was_minted_for() {
        let mut book = book();
        let now = Instant::now();

        book.mint(&secret(1), path("holiday.heic"), now);

        assert_eq!(
            book.redeem(&secret(1), now),
            Redeemed::Path(path("holiday.heic"))
        );
    }

    #[test]
    fn a_ticket_is_redeemable_once_and_says_so_afterwards() {
        let mut book = book();
        let now = Instant::now();
        book.mint(&secret(1), path("holiday.heic"), now);

        assert!(matches!(book.redeem(&secret(1), now), Redeemed::Path(_)));

        assert_eq!(book.redeem(&secret(1), now), Redeemed::AlreadyUsed);
        assert_eq!(book.redeem(&secret(1), now), Redeemed::AlreadyUsed);
    }

    #[test]
    fn one_tickets_use_does_not_spend_another() {
        let mut book = book();
        let now = Instant::now();
        book.mint(&secret(1), path("first.png"), now);
        book.mint(&secret(2), path("second.png"), now);

        assert_eq!(
            book.redeem(&secret(1), now),
            Redeemed::Path(path("first.png"))
        );

        assert_eq!(
            book.redeem(&secret(2), now),
            Redeemed::Path(path("second.png"))
        );
    }

    #[test]
    fn a_secret_that_was_never_minted_is_unknown() {
        let mut book = book();
        let now = Instant::now();
        book.mint(&secret(1), path("holiday.heic"), now);

        assert_eq!(book.redeem(&secret(9), now), Redeemed::Unknown);
    }

    #[test]
    fn a_ticket_stops_working_once_its_lifetime_has_passed() {
        let lifetime = Duration::from_secs(600);
        let minted = Instant::now();

        let mut in_time = TicketBook::new(8, lifetime);
        in_time.mint(&secret(1), path("holiday.heic"), minted);
        assert!(matches!(
            in_time.redeem(&secret(1), minted + lifetime - Duration::from_millis(1)),
            Redeemed::Path(_)
        ));

        let mut too_late = TicketBook::new(8, lifetime);
        too_late.mint(&secret(1), path("holiday.heic"), minted);
        assert_eq!(
            too_late.redeem(&secret(1), minted + lifetime),
            Redeemed::Expired
        );
    }

    #[test]
    fn an_expired_ticket_stays_expired_and_never_finds_its_path_again() {
        let lifetime = Duration::from_secs(600);
        let minted = Instant::now();
        let mut book = TicketBook::new(8, lifetime);
        book.mint(&secret(1), path("holiday.heic"), minted);

        assert_eq!(
            book.redeem(&secret(1), minted + lifetime),
            Redeemed::Expired
        );

        assert_eq!(
            book.redeem(&secret(1), minted + lifetime),
            Redeemed::Expired
        );
        assert_eq!(book.redeem(&secret(1), minted), Redeemed::Unknown);
    }

    #[test]
    fn a_spent_ticket_reports_its_use_rather_than_its_expiry() {
        let lifetime = Duration::from_secs(600);
        let minted = Instant::now();
        let mut book = TicketBook::new(8, lifetime);
        book.mint(&secret(1), path("holiday.heic"), minted);
        assert!(matches!(book.redeem(&secret(1), minted), Redeemed::Path(_)));

        assert_eq!(
            book.redeem(&secret(1), minted + lifetime * 2),
            Redeemed::AlreadyUsed
        );
    }

    #[test]
    fn the_book_never_holds_more_than_its_bound() {
        let mut book = TicketBook::new(4, Duration::from_secs(600));
        let now = Instant::now();

        for nth in 0..64 {
            book.mint(&secret(nth), path("unread.bin"), now);
        }

        assert_eq!(book.held(), 4);
    }

    #[test]
    fn a_full_book_gives_up_its_oldest_ticket_not_its_newest() {
        let mut book = TicketBook::new(2, Duration::from_secs(600));
        let now = Instant::now();
        book.mint(&secret(1), path("oldest.png"), now);
        book.mint(&secret(2), path("middle.png"), now);
        book.mint(&secret(3), path("newest.png"), now);

        assert_eq!(book.redeem(&secret(1), now), Redeemed::Unknown);
        assert_eq!(
            book.redeem(&secret(3), now),
            Redeemed::Path(path("newest.png"))
        );
    }

    #[test]
    fn a_secret_is_sixty_four_lowercase_hexadecimal_digits_and_survives_the_round_trip() {
        let secret = TicketSecret::from_bytes([0xab; 32]);

        let exposed = secret.expose();

        assert_eq!(exposed.len(), 64);
        assert!(
            exposed
                .chars()
                .all(|digit| digit.is_ascii_hexdigit() && !digit.is_ascii_uppercase()),
            "{exposed}"
        );
        assert_eq!(TicketSecret::parse(&exposed), Some(secret));
    }

    #[test]
    fn nothing_but_sixty_four_hexadecimal_digits_parses_as_a_ticket() {
        for offered in [
            "",
            "abc",
            &"a".repeat(63),
            &"a".repeat(65),
            &"A".repeat(64),
            &"g".repeat(64),
            "/Users/dev/.ssh/id_ed25519",
        ] {
            assert_eq!(TicketSecret::parse(offered), None, "{offered:?}");
        }
    }

    #[test]
    fn a_secret_prints_nothing_about_itself() {
        let printed = format!("{:?}", TicketSecret::from_bytes([0xab; 32]));

        assert_eq!(printed, "TicketSecret(..)");
        assert!(!printed.contains("ab"), "{printed}");
    }
}
