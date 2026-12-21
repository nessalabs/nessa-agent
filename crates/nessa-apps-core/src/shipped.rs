#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShippedVersion<Id> {
    pub app: Id,
    pub digest: Id,
    pub name: &'static str,
    pub description: &'static str,
}

pub const SHIPPED: &[ShippedVersion<&str>] = &[ShippedVersion {
    app: "student-workspace",
    digest: "a65e7ce281728b2da4d31e09996c3f63371c9b981aa957191c9d73672d7e3ed5",
    name: "Student workspace",
    description:
        "Courses, deadlines and study cards in one place, with an agent to help on any course.",
}];

pub fn is_shipped<Id: PartialEq>(shipped: &[ShippedVersion<Id>], app: &Id, digest: &Id) -> bool {
    shipped
        .iter()
        .any(|version| version.app == *app && version.digest == *digest)
}

#[cfg(test)]
mod tests {
    use super::{is_shipped, ShippedVersion, SHIPPED};

    fn version(app: &'static str, digest: &'static str) -> ShippedVersion<&'static str> {
        ShippedVersion {
            app,
            digest,
            name: app,
            description: "",
        }
    }

    #[test]
    fn spec_plugin_018_shipped_is_made_by_nessa_only_for_its_listed_pair() {
        let list = [version("notes", "aa"), version("calendar", "bb")];
        assert!(is_shipped(&list, &"notes", &"aa"));
        assert!(is_shipped(&list, &"calendar", &"bb"));
        assert!(!is_shipped(&list, &"notes", &"bb"));
        assert!(!is_shipped(&list, &"calendar", &"aa"));
        assert!(!is_shipped(&list, &"other", &"aa"));
        assert!(!is_shipped::<&str>(&[], &"notes", &"aa"));
    }

    #[test]
    fn spec_plugin_018_each_shipped_version_is_listed_once() {
        for (index, version) in SHIPPED.iter().enumerate() {
            assert!(SHIPPED[index + 1..]
                .iter()
                .all(|later| (later.app, later.digest) != (version.app, version.digest)));
            assert_eq!(version.digest.len(), 64);
            assert!(!version.name.is_empty());
        }
    }
}
