#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Region {
    pub id: &'static str,
    pub name: &'static str,
}

const fn region(id: &'static str, name: &'static str) -> Region {
    Region { id, name }
}

pub const FIRST_REGION: &str = "us-east-1";

pub const MAX_REGIONS: usize = 34;

pub const REGIONS: [Region; MAX_REGIONS] = [
    region("us-east-1", "N. Virginia"),
    region("us-east-2", "Ohio"),
    region("us-west-1", "N. California"),
    region("us-west-2", "Oregon"),
    region("ca-central-1", "Montreal"),
    region("ca-west-1", "Calgary"),
    region("mx-central-1", "Mexico"),
    region("sa-east-1", "São Paulo"),
    region("eu-west-1", "Ireland"),
    region("eu-west-2", "London"),
    region("eu-west-3", "Paris"),
    region("eu-central-1", "Frankfurt"),
    region("eu-central-2", "Zurich"),
    region("eu-north-1", "Stockholm"),
    region("eu-south-1", "Milan"),
    region("eu-south-2", "Spain"),
    region("il-central-1", "Tel Aviv"),
    region("me-central-1", "UAE"),
    region("me-south-1", "Bahrain"),
    region("af-south-1", "Cape Town"),
    region("ap-south-1", "Mumbai"),
    region("ap-south-2", "Hyderabad"),
    region("ap-southeast-1", "Singapore"),
    region("ap-southeast-2", "Sydney"),
    region("ap-southeast-3", "Jakarta"),
    region("ap-southeast-4", "Melbourne"),
    region("ap-southeast-5", "Malaysia"),
    region("ap-southeast-6", "Auckland"),
    region("ap-southeast-7", "Thailand"),
    region("ap-east-1", "Hong Kong"),
    region("ap-east-2", "Taipei"),
    region("ap-northeast-1", "Tokyo"),
    region("ap-northeast-2", "Seoul"),
    region("ap-northeast-3", "Osaka"),
];

pub fn known_region(id: &str) -> Option<&'static str> {
    REGIONS
        .iter()
        .map(|region| region.id)
        .find(|known| *known == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::is_region;
    use std::collections::BTreeSet;

    #[test]
    fn every_region_is_one_a_profile_can_name_and_is_listed_once() {
        let ids: BTreeSet<&str> = REGIONS.iter().map(|region| region.id).collect();
        let names: BTreeSet<&str> = REGIONS.iter().map(|region| region.name).collect();
        assert_eq!((ids.len(), names.len()), (REGIONS.len(), REGIONS.len()));
        assert!(ids.iter().all(|id| is_region(id)));
        assert_eq!(known_region(FIRST_REGION), Some(FIRST_REGION));
        assert_eq!(known_region("us-gov-west-1"), None);
    }
}
