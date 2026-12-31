use nessa_cloud_client::{
    contract::{Device, DeviceKind, DeviceList},
    is_reach_of,
};
use nessa_cloud_sealing::from_text_32;
use nessa_protocol::relay::RelayAddress;

const MOST_SEEN: usize = 100;

/// One device the person is signed in on, as Nessa Cloud lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CloudDevice {
    /// The device's own id.
    pub device: String,
    /// Its sign-in, which removing it names.
    pub sign_in: String,
    /// A computer, a phone or a browser.
    pub kind: DeviceKind,
    /// The name it shows for itself.
    pub name: String,
    /// Whether it is this phone.
    pub is_this_phone: bool,
    /// When it signed in, in Unix milliseconds.
    pub signed_in_at_ms: u64,
    /// When it last asked Nessa Cloud for something, in Unix milliseconds.
    pub seen_at_ms: u64,
    /// Where it is reached, for a computer that said so itself.
    pub computer: Option<ReachableComputer>,
}

/// Where a computer is reached, checked with that computer's signature. It
/// grants nothing: the computer's owner still approves the phone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReachableComputer {
    /// The key its TLS is pinned to.
    pub native_key: [u8; 32],
    /// The relay it is reached through.
    pub relay: RelayAddress,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SeenComputer {
    pub(crate) account: String,
    pub(crate) device: String,
    pub(crate) signing: [u8; 32],
    pub(crate) sequence: u64,
}

pub(crate) fn listed(
    list: &DeviceList,
    own_sign_in: &str,
    seen: &[SeenComputer],
) -> (Vec<CloudDevice>, Vec<SeenComputer>) {
    let mut seen = seen.to_vec();
    let devices = list
        .devices
        .iter()
        .map(|row| CloudDevice {
            device: row.device.clone(),
            sign_in: row.sign_in.clone(),
            kind: row.kind,
            name: row.name.clone(),
            is_this_phone: row.sign_in == own_sign_in,
            signed_in_at_ms: row.signed_in_at_ms,
            seen_at_ms: row.seen_at_ms,
            computer: reached(&list.account, row, &mut seen),
        })
        .collect();
    (devices, seen)
}

fn reached(account: &str, row: &Device, seen: &mut Vec<SeenComputer>) -> Option<ReachableComputer> {
    if row.kind != DeviceKind::Computer {
        return None;
    }
    let signing = from_text_32(&row.signing).ok()?;
    let reach = row
        .reach
        .as_ref()
        .filter(|reach| is_reach_of(account, &row.device, &signing, reach))?;
    let has_room = seen.len() < MOST_SEEN;
    match seen
        .iter_mut()
        .find(|one| one.account == account && one.device == row.device)
    {
        Some(known) if known.signing == signing && reach.sequence >= known.sequence => {
            known.sequence = reach.sequence;
        }
        Some(_) => return None,
        None if has_room => seen.push(SeenComputer {
            account: account.to_owned(),
            device: row.device.clone(),
            signing,
            sequence: reach.sequence,
        }),
        None => return None,
    }
    Some(ReachableComputer {
        native_key: from_text_32(&reach.native_key).ok()?,
        relay: RelayAddress::from_url(&reach.relay).ok()?,
    })
}
