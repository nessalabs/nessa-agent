use std::sync::Arc;

use async_trait::async_trait;
use nessa_app_package::{AppRecord, RecordPage, RecordPrefix};
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_contract_work::shapes::PluginRecord;
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Row, Then, Woken};
use nessa_installed_apps::{
    application::{AppsError, InstalledApps},
    record::Cursor,
    records::RecordsError,
};
use nessa_product_codecs::plugin_records::shown;
use nessa_product_values::SharedRefusal;
use nessa_types::app_identity::ExtensionAppId;
use tokio::sync::watch;

#[async_trait]
pub trait RecordsFollowDoor: Send + Sync {
    fn record_changes(&self, app: &ExtensionAppId) -> watch::Receiver<u64>;

    async fn records(
        &self,
        app: ExtensionAppId,
        prefix: RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsError>;
}

#[async_trait]
impl RecordsFollowDoor for InstalledApps {
    fn record_changes(&self, app: &ExtensionAppId) -> watch::Receiver<u64> {
        InstalledApps::record_changes(self, app)
    }

    async fn records(
        &self,
        app: ExtensionAppId,
        prefix: RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsError> {
        InstalledApps::records(self, app, prefix, after).await
    }
}

pub struct Records {
    apps: Option<Arc<dyn RecordsFollowDoor>>,
    app: ExtensionAppId,
    prefix: RecordPrefix,
    changes: Option<watch::Receiver<u64>>,
}

impl Records {
    pub fn new(
        apps: Option<Arc<dyn RecordsFollowDoor>>,
        app: ExtensionAppId,
        prefix: RecordPrefix,
    ) -> Self {
        let changes = apps.as_ref().map(|apps| apps.record_changes(&app));
        Self {
            apps,
            app,
            prefix,
            changes,
        }
    }

    fn place(&self, at: Cursor) -> Place {
        let prefix = self.prefix.as_str();
        Place::new(format!("{}/{}/{prefix}", at.revision, at.deletions))
    }

    fn cursor(&self, place: &Place) -> Option<Cursor> {
        let mut parts = place.as_str().splitn(3, '/');
        let revision = parts.next()?.parse().ok()?;
        let deletions = parts.next()?.parse().ok()?;
        (parts.next()? == self.prefix.as_str()).then_some(Cursor {
            revision,
            deletions,
        })
    }
}

#[async_trait]
impl Followed for Records {
    type Caller = AuthenticatedSession;
    type Change = PluginRecord;

    async fn changed(&mut self) -> Woken {
        let Some(changes) = &mut self.changes else {
            return Woken::Closed;
        };
        match changes.changed().await {
            Ok(()) => Woken::Changed,
            Err(_) => Woken::Closed,
        }
    }

    async fn read(
        &mut self,
        _: &AuthenticatedSession,
        after: Option<&Place>,
    ) -> Result<Read<PluginRecord>, NotRead> {
        let never = || NotRead::Refused(SharedRefusal::NotSupported.into());
        let apps = self.apps.as_ref().ok_or_else(never)?;
        let after = after.and_then(|place| self.cursor(place));
        let page = apps
            .records(self.app.clone(), self.prefix.clone(), after)
            .await
            .map_err(|error| not_read(&error))?;
        let written = |record: &AppRecord| {
            self.place(Cursor {
                revision: record.revision,
                ..page.cursor
            })
        };
        let place = Some(self.place(page.cursor));
        Ok(Read {
            start: after.is_none() || page.restarted,
            then: if page.more {
                Then::ReadOn(place)
            } else {
                Then::Rest {
                    place,
                    facts: Vec::new(),
                    look_again: None,
                }
            },
            changes: page
                .records
                .into_iter()
                .map(|record| Row {
                    place: Some(written(&record)),
                    change: shown(record),
                })
                .collect(),
        })
    }
}

fn not_read(error: &RecordsError) -> NotRead {
    match error {
        RecordsError::Apps(AppsError::NotInstalled) => {
            NotRead::Refused(SharedRefusal::NotAllowed.into())
        }
        _ => NotRead::Again(Some(SharedRefusal::Unavailable.into())),
    }
}
