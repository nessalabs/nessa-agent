use std::borrow::Cow;

use super::event::{Attributes, Value};

/// The longest id a [`Fact`] holds, shorter than a key or a private link.
pub const MOST_ID: usize = 40;

/// Something that happened in the product, in the product's own words.
///
/// It has no way to hold free text: a word is written in the program, and an
/// id is refused unless it looks like one and is shorter than a key.
#[derive(Clone, Debug, PartialEq)]
pub struct Fact {
    pub(crate) name: &'static str,
    pub(crate) details: Attributes,
}

impl Fact {
    /// The fact called `name`, such as `page.published`.
    pub fn new(name: &'static str) -> Self {
        Self {
            name,
            details: Attributes::new(),
        }
    }

    /// Which one it happened to. An id that is no id is told as `unreadable`.
    pub fn id(mut self, key: &'static str, id: &str) -> Self {
        let whole = !id.is_empty()
            && id.len() <= MOST_ID
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b':'));
        let id = if whole {
            Cow::Owned(id.to_owned())
        } else {
            Cow::Borrowed("unreadable")
        };
        self.details.push(key, Value::Text(id));
        self
    }

    /// [`Self::id`], when there is one.
    pub fn id_some(self, key: &'static str, id: Option<&str>) -> Self {
        match id {
            Some(id) => self.id(key, id),
            None => self,
        }
    }

    /// One of the program's own words about it.
    pub fn word(mut self, key: &'static str, word: &'static str) -> Self {
        self.details.push(key, word);
        self
    }

    /// A number about it.
    pub fn number(mut self, key: &'static str, number: u64) -> Self {
        self.details.push(key, number);
        self
    }

    /// Its name.
    pub fn name(&self) -> &'static str {
        self.name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_devrun_004_a_fact_holds_no_key_no_link_and_no_sentence() {
        for private in [
            "",
            "https://nessa.page/p/abc#key",
            "two words",
            "naïve",
            "n5bQ3u0m6yq0c7dVQ0Yk0cM3h1mJ5o8m7S1y3vXl2sE",
        ] {
            let fact = Fact::new("page.published").id("page", private);
            let told: Vec<_> = fact.details.iter().collect();
            assert_eq!(told, [("page", &Value::from("unreadable"))], "{private}");
        }
        let fact = Fact::new("page.published").id("page", "3f2a_9:B-1");
        let told: Vec<_> = fact.details.iter().collect();
        assert_eq!(told, [("page", &Value::from("3f2a_9:B-1"))]);
    }
}
