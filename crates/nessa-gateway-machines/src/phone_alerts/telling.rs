use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_auth_ports::{application::ports::Clock, domain::CredentialId};
use nessa_device_pairing::alerts::application::{
    AlertChange, AlertKind, DeviceToken, PhoneAlerts, PushService, WantedAlerts,
};
use nessa_timer::clock;
use sha2::{Digest, Sha256};

use super::{
    news::{Moment, News, Watched},
    presence::Connected,
};

const GATHERS: Duration = Duration::from_secs(1);
const LOOKS_AGAIN: Duration = Duration::from_secs(60);
const READS_AGAIN: Duration = Duration::from_secs(10);
const LONGEST_ID: usize = 256;
const MOST_DOUBLINGS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

#[async_trait]
pub trait PhoneSees: Send + Sync {
    async fn moment(&self, phone: &CredentialId) -> Result<Option<Moment>, Unreadable>;

    async fn ended(
        &self,
        phone: &CredentialId,
        chat: &str,
    ) -> Result<Option<AlertKind>, Unreadable>;
}

#[async_trait]
pub trait SomethingChanged: Send {
    async fn next(&mut self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhoneAlert {
    pub token: DeviceToken,
    pub service: PushService,
    pub kind: AlertKind,
    pub chat: Option<String>,
    pub thing: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Done,
    PhoneGone,
    Later(Duration),
}

#[async_trait]
pub trait SendsAlerts: Send + Sync {
    async fn send(&self, alert: PhoneAlert) -> Sent;
}

pub struct TellsPhones {
    pub phones: Arc<dyn PhoneAlerts>,
    pub connected: Arc<Connected>,
    pub sees: Arc<dyn PhoneSees>,
    pub sends: Arc<dyn SendsAlerts>,
    pub clock: Arc<dyn Clock>,
    told: BTreeMap<String, Told>,
}

struct Told {
    watched: Watched,
    quiet_until_ms: u64,
    failed: u32,
}

impl Told {
    fn quiet_for(&mut self, wait: Duration, now_ms: u64) {
        let wait = wait.saturating_mul(1 << self.failed.min(MOST_DOUBLINGS));
        let wait_ms = u64::try_from(wait.as_millis()).unwrap_or(u64::MAX);
        self.quiet_until_ms = now_ms.saturating_add(wait_ms);
        self.failed += 1;
    }

    fn next_look_ms(&self, now_ms: u64) -> Option<u64> {
        let to_come = |at: &u64| *at > now_ms;
        let quiet_ends = Some(self.quiet_until_ms).filter(to_come);
        quiet_ends.or_else(|| self.watched.next_rest_ms().filter(to_come))
    }
}

fn named(id: String) -> String {
    let is_plain = id.bytes().all(|byte| byte.is_ascii_graphic());
    if is_plain && (1..=LONGEST_ID).contains(&id.len()) {
        return id;
    }
    hex::encode(Sha256::digest(id.as_bytes()))
}

impl TellsPhones {
    pub fn new(
        phones: Arc<dyn PhoneAlerts>,
        connected: Arc<Connected>,
        sees: Arc<dyn PhoneSees>,
        sends: Arc<dyn SendsAlerts>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            phones,
            connected,
            sees,
            sends,
            clock,
            told: BTreeMap::new(),
        }
    }

    pub async fn run(mut self, mut changes: Box<dyn SomethingChanged>) {
        loop {
            let gathered = clock::now() + GATHERS;
            let wait = self.look().await;
            tokio::select! {
                () = changes.next() => clock::sleep_until(gathered).await,
                () = clock::sleep(wait) => {}
            }
        }
    }

    pub async fn look(&mut self) -> Duration {
        let now_ms = self.clock.unix_milliseconds();
        let phones = self.phones.clone();
        let Ok(Ok(kept)) = nessa_telemetry::blocking(move || phones.kept()).await else {
            return LOOKS_AGAIN;
        };
        self.told
            .retain(|phone, _| kept.iter().any(|(kept, _)| kept == phone));
        for (phone, wanted) in kept {
            self.look_for(&phone, &wanted, now_ms).await;
        }
        let next = self
            .told
            .values()
            .filter_map(|told| told.next_look_ms(now_ms));
        let next_ms = next.min();
        next_ms.map_or(LOOKS_AGAIN, |at| {
            Duration::from_millis(at.saturating_sub(now_ms)).min(LOOKS_AGAIN)
        })
    }

    async fn look_for(&mut self, phone: &str, wanted: &WantedAlerts, now_ms: u64) {
        let Ok(credential) = CredentialId::new(phone) else {
            return;
        };
        let moment = match self.sees.moment(&credential).await {
            Ok(Some(moment)) => moment,
            Ok(None) => {
                self.told.remove(phone);
                return;
            }
            Err(Unreadable) => return,
        };
        let Some(told) = self.told.get_mut(phone) else {
            let told = Told {
                watched: Watched::starting_with(moment),
                quiet_until_ms: 0,
                failed: 0,
            };
            self.told.insert(phone.to_owned(), told);
            return;
        };
        let is_here = || self.connected.is_here(&credential);
        let news = told.watched.take(moment, now_ms);
        let mut seen = is_here();
        for news in news {
            seen = seen || is_here();
            if seen {
                break;
            }
            if now_ms < told.quiet_until_ms {
                told.watched.not_told(news, now_ms);
                continue;
            }
            let alert = about(self.sees.as_ref(), &credential, wanted, news.clone()).await;
            seen = is_here();
            if seen {
                break;
            }
            let sent = match alert {
                Ok(Some(alert)) => self.sends.send(alert).await,
                Ok(None) => continue,
                Err(Unreadable) => Sent::Later(READS_AGAIN),
            };
            match sent {
                Sent::Done => told.failed = 0,
                Sent::PhoneGone => {
                    forget(self.phones.clone(), phone, &wanted.token).await;
                    self.told.remove(phone);
                    return;
                }
                Sent::Later(wait) => {
                    seen = is_here();
                    if seen {
                        break;
                    }
                    told.watched.not_told(news, now_ms);
                    told.quiet_for(wait, now_ms);
                }
            }
        }
        if seen {
            told.watched.rests_are_known();
        }
    }
}

async fn about(
    sees: &dyn PhoneSees,
    phone: &CredentialId,
    wanted: &WantedAlerts,
    news: News,
) -> Result<Option<PhoneAlert>, Unreadable> {
    let ends = BTreeSet::from([AlertKind::Finished, AlertKind::Failed]);
    let (kind, chat, thing) = match news {
        News::Waits(waiting) => {
            let thing = format!("{}/{}", waiting.chat, waiting.asked);
            (AlertKind::NeedsYou, Some(waiting.chat), thing)
        }
        News::Rests(_) if wanted.kinds.is_disjoint(&ends) => return Ok(None),
        News::Rests(chat) => match sees.ended(phone, &chat).await? {
            Some(kind) => (kind, Some(chat.clone()), chat),
            None => return Ok(None),
        },
        News::Offered(invitation) => (AlertKind::Handoff, None, invitation),
    };
    Ok(wanted.kinds.contains(&kind).then(|| PhoneAlert {
        token: wanted.token.clone(),
        service: wanted.service,
        kind,
        chat,
        thing: named(thing),
    }))
}

async fn forget(phones: Arc<dyn PhoneAlerts>, phone: &str, token: &DeviceToken) {
    let (phone, token) = (phone.to_owned(), token.clone());
    let forgotten = nessa_telemetry::blocking(move || {
        let change = AlertChange {
            credential: &phone,
            request: "phone_gone",
            by: "apple",
        };
        phones.forget_gone(change, &token)
    });
    if !matches!(forgotten.await, Ok(Ok(()))) {
        tracing::warn!("a phone Apple no longer reaches is still kept");
    }
}
