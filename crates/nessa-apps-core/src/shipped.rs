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
    digest: "2483027517306f859571a761053d719ea3d243922a727478d3bf80f3b116a982",
    name: "Student workspace",
    description:
        "Courses, deadlines and study cards in one place, with an agent to help on any course.",
},
    ShippedVersion {
        app: "experiments",
        digest: "3b9def6a0bad3b719efc676adb2fb9813a428e7886bbc0d5d0f9dee1a99872de",
        name: "Experiments",
        description:
            "Say what to improve and how to measure it. An agent tries changes and keeps what helps.",
    },
    ShippedVersion {
        app: "workflows",
        digest: "b151780990f5c4a7126a7b7420aba80fd7f4450c0d57703396b246ba9f0dc185",
        name: "Workflows",
        description:
            "Put steps in order and watch them run: agents, scripts, checks, and questions for you.",
    },
    ShippedVersion {
        app: "imessage",
        digest: "3e7bea8f857e32cee1175a96151c7704744cdf46a766c528a37cf798aee9459f",
        name: "iMessage",
        description:
            "Ask any agent who wrote, what they said, or what you agreed. It reads the messages on your Mac.",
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
