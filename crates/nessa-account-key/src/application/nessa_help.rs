use std::collections::BTreeMap;

use nessa_cloud_contract::{AccountKey, OpenAccountKeyRequest};
use nessa_cloud_sealing::to_text;

use super::keys::{accepted, Sent, MOST_LOCKS, MOST_TRIES};
use super::line::Line;
use super::{AccountKeys, Action, Order};
use crate::domain::{
    devices_of, nessa_half, opened_by_nessa, with_device, with_nessa, AccountKeyProblem,
    KeyServiceProblem,
};

const ASKS_AGAIN_AFTER_MS: u64 = 60 * 60_000;

#[derive(Clone, Copy)]
pub(super) struct Offer {
    helps: bool,
    at_ms: u64,
}

impl AccountKeys {
    pub(super) async fn nessas_half(&self, line: &Line) -> Result<[u8; 32], AccountKeyProblem> {
        let half = self.nessa_offers_now(line).await?;
        half.ok_or(AccountKeyProblem::NessaCannotHelp)
    }

    pub(super) async fn nessas_half_if_chosen(
        &self,
        line: &Line,
        record: &AccountKey,
    ) -> Result<Option<[u8; 32]>, AccountKeyProblem> {
        if nessa_half(record)?.is_none() {
            return Ok(None);
        }
        self.nessa_offers_now(line).await
    }

    async fn nessa_offers_now(&self, line: &Line) -> Result<Option<[u8; 32]>, AccountKeyProblem> {
        let half = line.nessa_half().await?;
        line.still()?;
        *self.nessa_offers.lock().await = Some(Offer {
            helps: half.is_some(),
            at_ms: self.world.clock.now_ms(),
        });
        Ok(half)
    }

    pub(super) async fn nessa_helps(
        &self,
        line: &Line,
        record: Option<&AccountKey>,
    ) -> Result<Option<bool>, AccountKeyProblem> {
        if let Some(record) = record {
            if nessa_half(record)?.is_some() {
                return Ok(Some(true));
            }
        }
        let now_ms = self.world.clock.now_ms();
        let known = *self.nessa_offers.lock().await;
        let fresh = known.filter(|one| now_ms.saturating_sub(one.at_ms) < ASKS_AGAIN_AFTER_MS);
        if let Some(offer) = fresh {
            return Ok(offer.helps.then_some(false));
        }
        match self.nessa_offers_now(line).await {
            Ok(half) => Ok(half.map(|_| false)),
            Err(_) => {
                line.still()?;
                Ok(known.filter(|one| one.helps).map(|_| false))
            }
        }
    }

    pub async fn set_nessa_help(&self, order: Order, on: bool) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::SetNessaHelp { on };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |recorded| {
            let half = if on {
                Some(self.nessas_half(&line).await?)
            } else {
                None
            };
            self.change(&recorded, &mut open, |now| {
                let is_new = nessa_half(&now.record)?.is_none();
                if on && is_new && now.record.locks.len() >= MOST_LOCKS {
                    return Err(AccountKeyProblem::NessaCannotHelp);
                }
                let entropy = &*self.world.entropy;
                let draft = with_nessa(entropy, &now.record, &now.own.secret, half.as_ref())?;
                Ok(Some(draft))
            })
            .await
            .map(|_| ())
        })
        .await
    }

    pub async fn get_in_with_nessa(&self, order: Order) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::GetInWithNessa;
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            if self.refresh(&mut open).await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            let mine = line.card()?;
            for _ in 0..MOST_TRIES {
                let newest = line
                    .account_key()
                    .await?
                    .ok_or(AccountKeyProblem::Missing)?;
                if !open.kept.takes(&accepted(&newest)) {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                let is_named = devices_of(&newest).any(|one| one == mine.device);
                let is_full = !is_named && newest.locks.len() >= MOST_LOCKS;
                if nessa_half(&newest)?.is_none() || is_full {
                    return Err(AccountKeyProblem::NessaCannotHelp);
                }
                let request = OpenAccountKeyRequest {
                    revision: newest.revision,
                    sealing: to_text(&mine.sealing),
                };
                let opened = match line.open_account_key(&on, &request).await {
                    Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => continue,
                    Err(AccountKeyProblem::Service(KeyServiceProblem::Forbidden)) => {
                        return Err(AccountKeyProblem::NessaCannotHelp)
                    }
                    opened => opened?,
                };
                let secret = opened_by_nessa(&newest, &mine, &line.keys().sealing, &opened)?;
                let entropy = &*self.world.entropy;
                let draft = with_device(entropy, &newest, &secret, &mine, Vec::new())?;
                let own = self.opens(&open, &newest, secret, &[]).await?;
                if matches!(
                    self.send(&on, &mut open, draft, &own).await?,
                    Sent::Stored(_)
                ) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    pub(super) async fn let_in_by_nessa(
        &self,
        line: &Line,
        record: &AccountKey,
    ) -> Result<BTreeMap<String, u64>, AccountKeyProblem> {
        let openings = match line.account_key_openings().await {
            Err(AccountKeyProblem::Service(KeyServiceProblem::NotFound)) => {
                return Ok(BTreeMap::new())
            }
            found => found?.openings,
        };
        let version = record.public_key.version;
        let mut last = BTreeMap::new();
        for one in openings.into_iter().filter(|one| one.version == version) {
            let at_ms = last.entry(one.device).or_insert(one.at_ms);
            *at_ms = one.at_ms.max(*at_ms);
        }
        Ok(last)
    }
}
