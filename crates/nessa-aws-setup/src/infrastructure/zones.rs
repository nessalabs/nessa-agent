use super::cloudformation::refused;
use crate::application::{StackError, Zones};
use crate::domain::{held_by, points_somewhere, zone_names, Held, Record, Zone, POINTING};
use async_trait::async_trait;
use nessa_aws::rest::RestXmlApi;
use nessa_aws::xml::Element;
use nessa_aws::AwsCredentials;
use std::sync::Arc;
use std::time::Duration;

pub const ROUTE53_ENDPOINT: &str = "https://route53.amazonaws.com";
pub const ROUTE53_REGION: &str = "us-east-1";
const SERVICE: &str = "route53";
const API: &str = "/2013-04-01";
const ZONES_PER_NAME: &str = "10";

const OTHER_PARTITIONS: [&str; 3] = ["us-gov-", "us-iso", "cn-"];

pub fn reaches_route53(region: &str) -> bool {
    !OTHER_PARTITIONS
        .iter()
        .any(|prefix| region.starts_with(prefix))
}

pub struct NoZones;

#[async_trait]
impl Zones for NoZones {
    async fn holding(&self, _address: &str) -> Result<Option<String>, StackError> {
        Ok(None)
    }
}

pub struct Route53Zones {
    api: RestXmlApi,
}

fn unreadable(call: &str) -> StackError {
    StackError::Unavailable(format!("the {call} answer is unreadable"))
}

fn pair(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

fn zones(answer: &Element) -> Option<(Vec<Zone>, bool)> {
    let listed = answer
        .child("HostedZones")?
        .children
        .iter()
        .filter(|entry| entry.name == "HostedZone")
        .map(|zone| Zone {
            id: zone.text_of("Id").to_owned(),
            name: zone.text_of("Name").to_owned(),
            private: zone
                .child("Config")
                .is_some_and(|config| config.text_of("PrivateZone") == "true"),
        })
        .collect();
    let whole = match answer.text_of("IsTruncated") {
        "false" => true,
        "true" => false,
        _ => return None,
    };
    Some((listed, whole))
}

fn first_record(answer: &Element) -> Option<Option<Record>> {
    Some(
        answer
            .child("ResourceRecordSets")?
            .children
            .iter()
            .find(|entry| entry.name == "ResourceRecordSet")
            .map(|record| Record {
                name: record.text_of("Name").to_owned(),
                kind: record.text_of("Type").to_owned(),
            }),
    )
}

impl Route53Zones {
    pub fn new(
        endpoint: &str,
        region: &str,
        credentials: Arc<dyn AwsCredentials>,
        call_timeout: Duration,
    ) -> Result<Self, StackError> {
        RestXmlApi::new(SERVICE, endpoint, region, credentials, call_timeout)
            .map(|api| Self { api })
            .map_err(refused)
    }

    async fn held(&self, name: &str) -> Result<Held, StackError> {
        const CALL: &str = "ListHostedZonesByName";
        let answer = self
            .api
            .get(
                CALL,
                &format!("{API}/hostedzonesbyname"),
                &[pair("dnsname", name), pair("maxitems", ZONES_PER_NAME)],
            )
            .await
            .map_err(refused)?;
        let (listed, whole) = zones(&answer).ok_or_else(|| unreadable(CALL))?;
        Ok(held_by(name, &listed, whole))
    }

    async fn points(&self, zone: &str, address: &str) -> Result<bool, StackError> {
        const CALL: &str = "ListResourceRecordSets";
        for kind in POINTING {
            let answer = self
                .api
                .get(
                    CALL,
                    &format!("{API}/hostedzone/{zone}/rrset"),
                    &[
                        pair("name", address),
                        pair("type", kind),
                        pair("maxitems", "1"),
                    ],
                )
                .await
                .map_err(refused)?;
            let first = first_record(&answer).ok_or_else(|| unreadable(CALL))?;
            if points_somewhere(address, first.as_ref(), kind) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[async_trait]
impl Zones for Route53Zones {
    async fn holding(&self, address: &str) -> Result<Option<String>, StackError> {
        for name in zone_names(address) {
            match self.held(&name).await? {
                Held::Nowhere => continue,
                Held::Unclear => return Ok(None),
                Held::In(zone) => {
                    return Ok((!self.points(&zone, address).await?).then_some(zone));
                }
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_awsdep_019_another_partition_is_asked_for_no_zone() {
        for region in ["us-east-1", "eu-west-1", "ap-southeast-2", "us-west-2"] {
            assert!(reaches_route53(region), "{region}");
        }
        for region in [
            "us-gov-west-1",
            "cn-north-1",
            "us-iso-east-1",
            "us-isob-east-1",
        ] {
            assert!(!reaches_route53(region), "{region}");
        }
    }
}
