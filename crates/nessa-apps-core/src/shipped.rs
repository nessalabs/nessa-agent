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
    digest: "e143577979b4108c6e0f32b14ba806445194679f72b9f156031ac7af0a87f1e9",
    name: "Student workspace",
    description:
        "Courses, deadlines and study cards in one place, with an agent to help on any course.",
},
    ShippedVersion {
        app: "experiments",
        digest: "5dc72c162a7f593f4206db9c9586e4bf462baee919ac6918d83cb67dbf5b8ce0",
        name: "Experiments",
        description:
            "Say what to improve and how to measure it. An agent tries changes and keeps what helps.",
    },
    ShippedVersion {
        app: "side-chat",
        digest: "3263959f1b6581130496a6ffd53e85398c75a5cfddd9c7d5b7a72f8670af100e",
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
