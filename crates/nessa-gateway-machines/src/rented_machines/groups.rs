use std::time::Duration;

use async_trait::async_trait;
use nessa_compute::domain::{GroupName, GroupRequest};
use nessa_contract_machines::methods::{
    ComputeAddresses, ComputeGroup, ComputeGroups, ComputeOffers, ComputePrices, ComputeStart,
    ComputeStop,
};
use nessa_contract_machines::methods::{
    ComputeAddressesError, ComputeGroupError, ComputeGroupsError, ComputeOffersError,
    ComputePricesError, ComputeStartError, ComputeStopError,
};
use nessa_contract_machines::shapes::{
    ComputeAddress, ComputeAddresses as Addresses, ComputeCloudParams, ComputeGroup as Group,
    ComputeGroupParams, ComputeGroups as Groups, ComputeOffers as Offers, ComputePrices as Prices,
    ComputeStartParams, ComputeStopResult,
};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::NoParams;

use super::params::{
    cloud_of, group_of, named, small, within, LONGEST_IMAGE, LONGEST_REGION, LONGEST_SHAPE,
};
use super::told::{fitting, wire_group, wire_offer, wire_price, wire_summary};
use super::{person, RentedMachinesArea};

#[async_trait]
impl Handle<ComputeOffers> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: ComputeCloudParams,
    ) -> Result<Offers, Refused<ComputeOffersError>> {
        let offers = self.desk.offers(cloud_of(params.cloud)).await?;
        let (offers, complete) = fitting(offers.into_iter().map(wire_offer));
        Ok(Offers { offers, complete })
    }
}

#[async_trait]
impl Handle<ComputePrices> for RentedMachinesArea {
    async fn handle(&self, _: &Caller, _: NoParams) -> Result<Prices, Refused<ComputePricesError>> {
        let list = self.desk.prices().await;
        let checked_on = list.as_ref().map(|list| list.checked_on().to_owned());
        let prices = list.as_ref().map(|list| list.prices()).unwrap_or_default();
        let (prices, complete) = fitting(prices.iter().cloned().map(wire_price));
        Ok(Prices {
            checked_on,
            prices,
            complete,
        })
    }
}

#[async_trait]
impl Handle<ComputeGroups> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: ComputeCloudParams,
    ) -> Result<Groups, Refused<ComputeGroupsError>> {
        let groups = self.desk.groups(cloud_of(params.cloud)).await?;
        let (groups, complete) = fitting(groups.iter().map(wire_summary));
        Ok(Groups { groups, complete })
    }
}

#[async_trait]
impl Handle<ComputeGroup> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: ComputeGroupParams,
    ) -> Result<Group, Refused<ComputeGroupError>> {
        let (cloud, group) = group_of(params)?;
        Ok(wire_group(self.desk.group(cloud, &group).await?))
    }
}

#[async_trait]
impl Handle<ComputeStart> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeStartParams,
    ) -> Result<Group, Refused<ComputeStartError>> {
        let request = GroupRequest {
            name: named(GroupName::parse(&params.group))?,
            size: small(params.size)?,
            shape: within(params.shape, LONGEST_SHAPE)?,
            region: params
                .region
                .map(|region| within(region, LONGEST_REGION))
                .transpose()?,
            image: params
                .image
                .map(|image| within(image, LONGEST_IMAGE))
                .transpose()?,
            time: Duration::from_secs(params.seconds),
        };
        let cloud = cloud_of(params.cloud);
        let group = self.desk.start(cloud, &request, &person(caller)).await?;
        Ok(wire_group(group))
    }
}

#[async_trait]
impl Handle<ComputeStop> for RentedMachinesArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ComputeGroupParams,
    ) -> Result<ComputeStopResult, Refused<ComputeStopError>> {
        let (cloud, group) = group_of(params)?;
        let stopped = self.desk.stop(cloud, &group, &person(caller)).await?;
        Ok(ComputeStopResult {
            stopped: stopped as u64,
        })
    }
}

#[async_trait]
impl Handle<ComputeAddresses> for RentedMachinesArea {
    async fn handle(
        &self,
        _: &Caller,
        params: ComputeGroupParams,
    ) -> Result<Addresses, Refused<ComputeAddressesError>> {
        let (cloud, group) = group_of(params)?;
        let found = self.desk.addresses(cloud, &group).await?;
        let addresses = found.into_iter().map(|(machine, address)| ComputeAddress {
            machine: machine.into(),
            address: address.map(|address| address.to_string()),
        });
        let (addresses, complete) = fitting(addresses);
        Ok(Addresses {
            addresses,
            complete,
        })
    }
}
