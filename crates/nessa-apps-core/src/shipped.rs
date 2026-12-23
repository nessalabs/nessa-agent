#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ShippedVersion<Id> {
    pub app: Id,
    pub digest: Id,
    pub name: &'static str,
    pub description: &'static str,
}

pub const SHIPPED: &[ShippedVersion<&str>] = &[
    ShippedVersion {
    app: "student-workspace",
    digest: "94cde1b06a1fe4afa63645f485e7075eed0b11b76975337183576c2125430a7b",
    name: "Student workspace",
    description:
        "Courses, deadlines and study cards in one place, with an agent to help on any course.",
},
    ShippedVersion {
        app: "experiments",
        digest: "d16d43e3732b6ed4fe9316feee0a43bd97a9ab6faa8451bf9b3fabe09a70c1d8",
        name: "Experiments",
        description:
            "Say what to improve and how to measure it. An agent tries changes and keeps what helps.",
    },
    ShippedVersion {
        app: "side-chat",
        digest: "edc75a27e4c791fcdb0c31bf92b8415b02cc658634c3b089fbb7c848db0f1355",
        name: "Side chat",
        description: "Ask on the side. Opens a chat beside yours that knows what was said, and leaves yours as it was.",
    },
];

pub const MAX_SHIPPED_VERSIONS: usize = 8;
pub const MAX_SHIPPED_NAME_BYTES: usize = 64;
pub const MAX_SHIPPED_DESCRIPTION_BYTES: usize = 256;

const _: () = assert!(SHIPPED.len() <= MAX_SHIPPED_VERSIONS);

pub fn is_shipped<Id: PartialEq>(shipped: &[ShippedVersion<Id>], app: &Id, digest: &Id) -> bool {
    shipped
        .iter()
        .any(|version| version.app == *app && version.digest == *digest)
}

#[cfg(test)]
mod tests {
    use super::{
        is_shipped, ShippedVersion, MAX_SHIPPED_DESCRIPTION_BYTES, MAX_SHIPPED_NAME_BYTES, SHIPPED,
    };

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
        }
    }

    #[test]
    fn spec_plugin_018_shipped_words_fit_the_catalogue_entry() {
        for version in SHIPPED {
            assert!((1..=MAX_SHIPPED_NAME_BYTES).contains(&version.name.len()));
            assert!((1..=MAX_SHIPPED_DESCRIPTION_BYTES).contains(&version.description.len()));
            for words in [version.name, version.description] {
                assert!(!words.contains(|letter: char| {
                    letter.is_control() || letter == '"' || letter == '\\'
                }));
            }
        }
    }
}
