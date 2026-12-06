pub const ZONE_NAMES: usize = 8;
const ADDRESS_MAX_BYTES: usize = 253;
const LABEL_MAX_BYTES: usize = 63;
const ZONE_ID_MAX_BYTES: usize = 32;
const ZONE_ID_PREFIX: &str = "/hostedzone/";
pub const POINTING: [&str; 2] = ["A", "CNAME"];
pub const DELEGATING: &str = "NS";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Zone {
    pub id: String,
    pub name: String,
    pub private: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub name: String,
    pub kind: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Held {
    Nowhere,
    In(String),
    Unclear,
}

fn is_label(label: &str) -> bool {
    (1..=LABEL_MAX_BYTES).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

pub fn dns_name(text: &str) -> Option<String> {
    let name = text.strip_suffix('.').unwrap_or(text).to_ascii_lowercase();
    (name.len() <= ADDRESS_MAX_BYTES
        && name.split('.').count() >= 2
        && name.split('.').all(is_label))
    .then_some(name)
}

pub fn zone_id(text: &str) -> Option<String> {
    let id = text.strip_prefix(ZONE_ID_PREFIX).unwrap_or(text);
    ((1..=ZONE_ID_MAX_BYTES).contains(&id.len())
        && id.bytes().all(|byte| byte.is_ascii_alphanumeric()))
    .then(|| id.to_owned())
}

pub fn zone_names(address: &str) -> Vec<String> {
    let Some(name) = dns_name(address) else {
        return Vec::new();
    };
    let labels: Vec<&str> = name.split('.').collect();
    (0..labels.len() - 1)
        .take(ZONE_NAMES)
        .map(|from| labels[from..].join("."))
        .collect()
}

pub fn held_by(name: &str, listed: &[Zone], whole: bool) -> Held {
    let mut public = listed
        .iter()
        .filter(|zone| !zone.private && dns_name(&zone.name).as_deref() == Some(name));
    let every_listed_is_named = listed
        .iter()
        .all(|zone| dns_name(&zone.name).as_deref() == Some(name));
    let more_may_follow = !whole && every_listed_is_named;
    match (public.next(), public.next()) {
        (Some(_), Some(_)) => Held::Unclear,
        (_, _) if more_may_follow => Held::Unclear,
        (Some(zone), None) => zone_id(&zone.id).map_or(Held::Unclear, Held::In),
        (None, _) => Held::Nowhere,
    }
}

pub fn is_record(name: &str, kind: &str, first: Option<&Record>) -> bool {
    first.is_some_and(|record| {
        record.kind == kind && dns_name(&record.name).as_deref() == dns_name(name).as_deref()
    })
}

pub fn names_below(zone: &str, address: &str) -> Vec<String> {
    zone_names(address)
        .into_iter()
        .take_while(|name| dns_name(zone).as_deref() != Some(name.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(id: &str, name: &str, private: bool) -> Zone {
        Zone {
            id: id.to_owned(),
            name: name.to_owned(),
            private,
        }
    }

    #[test]
    fn spec_awsdep_019_zone_names_longest_first() {
        assert_eq!(
            zone_names("Nessa.Team.Example.com."),
            ["nessa.team.example.com", "team.example.com", "example.com"]
        );
        assert_eq!(zone_names("example.com"), ["example.com"]);
        assert!(zone_names("localhost").is_empty());
        assert!(zone_names("bad name.example.com").is_empty());
        assert!(zone_names("-a.example.com").is_empty());
        assert!(zone_names("a..example.com").is_empty());
        assert!(zone_names(&format!("{}.example.com", "a".repeat(64))).is_empty());
        let deep = (0..20)
            .map(|at| format!("l{at}"))
            .collect::<Vec<_>>()
            .join(".");
        let names = zone_names(&deep);
        assert_eq!(names.len(), ZONE_NAMES);
        assert_eq!(names[0], deep);
    }

    #[test]
    fn spec_awsdep_019_one_public_zone_holds() {
        let listed = [
            zone("/hostedzone/Z1PUBLIC", "example.com.", false),
            zone("/hostedzone/Z2PRIVATE", "example.com.", true),
            zone("/hostedzone/Z3OTHER", "example.net.", false),
        ];
        assert_eq!(
            held_by("example.com", &listed, true),
            Held::In("Z1PUBLIC".to_owned())
        );
        assert_eq!(
            held_by("example.com", &listed, false),
            Held::In("Z1PUBLIC".to_owned())
        );
    }

    #[test]
    fn spec_awsdep_019_no_zone_or_private_only() {
        assert_eq!(held_by("example.com", &[], true), Held::Nowhere);
        assert_eq!(
            held_by(
                "example.com",
                &[zone("/hostedzone/Z2", "example.com.", true)],
                true
            ),
            Held::Nowhere
        );
        assert_eq!(
            held_by(
                "example.com",
                &[zone("/hostedzone/Z3", "example.net.", false)],
                false
            ),
            Held::Nowhere
        );
    }

    #[test]
    fn spec_awsdep_019_two_public_zones_are_unclear() {
        let listed = [
            zone("/hostedzone/Z1", "example.com.", false),
            zone("/hostedzone/Z2", "EXAMPLE.com.", false),
        ];
        assert_eq!(held_by("example.com", &listed, true), Held::Unclear);
    }

    #[test]
    fn spec_awsdep_019_a_cut_list_of_the_name_is_unclear() {
        let one = [zone("/hostedzone/Z1", "example.com.", false)];
        assert_eq!(held_by("example.com", &one, false), Held::Unclear);
        let private = [zone("/hostedzone/Z1", "example.com.", true)];
        assert_eq!(held_by("example.com", &private, false), Held::Unclear);
        assert_eq!(held_by("example.com", &[], false), Held::Unclear);
    }

    #[test]
    fn spec_awsdep_019_an_unreadable_zone_id_is_unclear() {
        let listed = [zone("/hostedzone/Z1/../x", "example.com.", false)];
        assert_eq!(held_by("example.com", &listed, true), Held::Unclear);
    }

    #[test]
    fn spec_awsdep_019_a_record_is_read_by_its_name_and_type() {
        let record = |name: &str, kind: &str| Record {
            name: name.to_owned(),
            kind: kind.to_owned(),
        };
        let address = "nessa.example.com";
        assert!(is_record(
            address,
            "A",
            Some(&record("Nessa.example.com.", "A"))
        ));
        assert!(is_record(
            address,
            "NS",
            Some(&record("nessa.example.com.", "NS"))
        ));
        assert!(!is_record(
            address,
            "A",
            Some(&record("nessa.example.com.", "TXT"))
        ));
        assert!(!is_record(
            address,
            "A",
            Some(&record("other.example.com.", "A"))
        ));
        assert!(!is_record(
            address,
            "A",
            Some(&record("\\052.example.com.", "A"))
        ));
        assert!(!is_record(address, "A", None));
    }

    #[test]
    fn spec_awsdep_019_the_names_between_the_address_and_its_zone() {
        assert_eq!(
            names_below("example.com.", "gateway.team.example.com"),
            ["gateway.team.example.com", "team.example.com"]
        );
        assert!(names_below("team.example.com", "team.example.com").is_empty());
    }
}
