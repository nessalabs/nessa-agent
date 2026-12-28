use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_contract_desk::limits::{
    MAX_BROWSER_PAGES, MAX_BROWSER_PAGE_ADDRESS_CHARACTERS, MAX_BROWSER_PAGE_ID_CHARACTERS,
    MAX_BROWSER_PAGE_TITLE_CHARACTERS,
};
use nessa_contract_desk::shapes::WindowPublishBrowserPagesParams;
use nessa_conversation_core::channel_id::is_valid_channel_id;
use nessa_gateway_frame::{ConnectionId, Opened, UntilItEnds};

use crate::window_methods::{names_a_window, LARGEST_WHOLE_NUMBER};

type Told = Arc<WindowPublishBrowserPagesParams>;

struct OfConnection {
    organization: OrganizationId,
    person: PrincipalId,
    told: Option<Told>,
}

type Kept = Mutex<HashMap<ConnectionId, OfConnection>>;

#[derive(Default)]
pub(super) struct Shown(Arc<Kept>);

impl Shown {
    pub(super) fn keep(&self, connection: Opened) -> UntilItEnds {
        let of = OfConnection {
            organization: connection.organization,
            person: connection.principal,
            told: None,
        };
        held(&self.0).insert(connection.id, of);
        Box::new(Forgets(self.0.clone(), connection.id))
    }

    pub(super) fn replace(&self, id: ConnectionId, told: WindowPublishBrowserPagesParams) -> bool {
        let mut kept = held(&self.0);
        let Some((organization, person)) = kept
            .get(&id)
            .map(|of| (of.organization.clone(), of.person.clone()))
        else {
            return false;
        };
        let mut is_newest = true;
        for (connection, of) in kept.iter_mut() {
            if of.organization != organization || of.person != person {
                continue;
            }
            let same = of.told.as_ref();
            let Some(earlier) = same.filter(|earlier| earlier.window_id == told.window_id) else {
                continue;
            };
            if earlier.revision > told.revision {
                is_newest = false;
            } else if *connection != id {
                of.told = None;
            }
        }
        if let Some(of) = kept.get_mut(&id).filter(|_| is_newest) {
            of.told = Some(Arc::new(told));
        }
        true
    }

    pub(super) fn of(&self, (organization, person): (&OrganizationId, &PrincipalId)) -> Vec<Told> {
        held(&self.0)
            .values()
            .filter(|of| of.organization == *organization && of.person == *person)
            .filter_map(|of| of.told.clone())
            .collect()
    }
}

struct Forgets(Arc<Kept>, ConnectionId);

impl Drop for Forgets {
    fn drop(&mut self) {
        held(&self.0).remove(&self.1);
    }
}

fn held(kept: &Kept) -> MutexGuard<'_, HashMap<ConnectionId, OfConnection>> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn is_shown(told: &WindowPublishBrowserPagesParams) -> bool {
    let page = |id: &str, title: &str, address: &str, visited_at_ms: u64| {
        let length = |text: &str| text.chars().count();
        (1..=MAX_BROWSER_PAGE_ID_CHARACTERS).contains(&length(id))
            && length(title) <= MAX_BROWSER_PAGE_TITLE_CHARACTERS
            && (1..=MAX_BROWSER_PAGE_ADDRESS_CHARACTERS).contains(&length(address))
            && visited_at_ms <= LARGEST_WHOLE_NUMBER
    };
    names_a_window(&told.window_id)
        && told.revision <= LARGEST_WHOLE_NUMBER
        && told.tabs.len() <= MAX_BROWSER_PAGES
        && told.visits.len() <= MAX_BROWSER_PAGES
        && told.tabs.iter().all(|tab| {
            is_valid_channel_id(&tab.project_id)
                && page(&tab.page_id, &tab.title, &tab.address, tab.visited_at_ms)
        })
        && told.visits.iter().all(|visit| {
            page(
                &visit.page_id,
                &visit.title,
                &visit.address,
                visit.visited_at_ms,
            )
        })
}
