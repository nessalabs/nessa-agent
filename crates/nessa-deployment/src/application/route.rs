use super::{LeaseError, LeaseGrant};
use crate::{Epoch, RelayAddress, SlotId};
use async_trait::async_trait;

#[async_trait]
pub trait LeaderRoute: Send + Sync + 'static {
    async fn publish(
        &self,
        grant: &LeaseGrant,
        address: &RelayAddress,
    ) -> Result<Published, LeaseError>;

    async fn route(&self) -> Result<Option<Route>, LeaseError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Published {
    Landed,
    Refused,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Route {
    pub slot: SlotId,
    pub address: RelayAddress,
    pub epoch: Epoch,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RelayTarget {
    Leader(Route),
    NoLeader,
}

pub fn relay_target(route: Option<Route>, me: &SlotId) -> RelayTarget {
    match route {
        Some(route) if &route.slot != me => RelayTarget::Leader(route),
        _ => RelayTarget::NoLeader,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Admission {
    Serve,
    Refuse,
}

pub fn admit(leading_at: Option<Epoch>, expected: Epoch) -> Admission {
    if leading_at == Some(expected) {
        Admission::Serve
    } else {
        Admission::Refuse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn epoch(value: u64) -> Epoch {
        Epoch::new(value).unwrap()
    }

    fn route(slot: &str, at: u64) -> Route {
        Route {
            slot: SlotId::new(slot).unwrap(),
            address: RelayAddress::new("127.0.0.1:7443").unwrap(),
            epoch: epoch(at),
        }
    }

    #[test]
    fn a_target_serves_only_while_it_leads_at_the_expected_epoch() {
        assert_eq!(admit(Some(epoch(2)), epoch(2)), Admission::Serve);
        assert_eq!(admit(Some(epoch(3)), epoch(2)), Admission::Refuse);
        assert_eq!(admit(Some(epoch(1)), epoch(2)), Admission::Refuse);
        assert_eq!(admit(None, epoch(2)), Admission::Refuse);
    }

    #[test]
    fn a_replica_never_relays_to_itself_or_to_no_one() {
        let me = SlotId::new("a").unwrap();
        assert_eq!(relay_target(None, &me), RelayTarget::NoLeader);
        assert_eq!(
            relay_target(Some(route("a", 1)), &me),
            RelayTarget::NoLeader
        );
        assert_eq!(
            relay_target(Some(route("b", 1)), &me),
            RelayTarget::Leader(route("b", 1))
        );
    }
}
