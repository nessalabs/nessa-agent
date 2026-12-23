use super::{FoldedName, ANCHORABLE_MEDIA_TYPE};
use markdown::{mdast::Node, Constructs, ParseOptions};
use nessa_artifacts_core::{decide_title, TitleFacts, TitleFrom};

const READ_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading(String);

impl Heading {
    pub const MAX_BYTES: usize = 255;

    pub fn new(text: &str) -> Option<Self> {
        let words = text
            .split(|character: char| character.is_whitespace() || character.is_control())
            .map(|word| word.replace(is_unseen, ""))
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let clipped = words[..words.floor_char_boundary(Self::MAX_BYTES)].trim_end();
        (!clipped.is_empty()).then(|| Self(clipped.to_owned()))
    }

    pub fn of(media_type: &str, opening: &Opening) -> Option<Self> {
        let essence = media_type.split(';').next().unwrap_or_default().trim();
        if !essence.eq_ignore_ascii_case(ANCHORABLE_MEDIA_TYPE) {
            return None;
        }
        let options = ParseOptions {
            constructs: Constructs {
                frontmatter: true,
                ..Constructs::gfm()
            },
            ..ParseOptions::gfm()
        };
        let tree = markdown::to_mdast(opening.0.as_deref()?, &options).ok()?;
        tree.children()?.iter().find_map(|node| match node {
            Node::Heading(_) => {
                let mut text = String::new();
                write_words(node, &mut text);
                Self::new(&text)
            }
            _ => None,
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn folded(&self) -> FoldedName {
        FoldedName::of(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening(Option<String>);

impl Opening {
    pub fn of(content: &[u8]) -> Self {
        Self(start_of(content).map(str::to_owned))
    }
}

pub fn shown_title(renamed: bool, heading: Option<&Heading>) -> Option<&Heading> {
    match decide_title(TitleFacts {
        renamed,
        heading: heading.is_some(),
    }) {
        TitleFrom::Heading => heading,
        TitleFrom::Name => None,
    }
}

fn is_unseen(character: char) -> bool {
    matches!(
        character,
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}

fn start_of(content: &[u8]) -> Option<&str> {
    if content.len() <= READ_BYTES {
        return std::str::from_utf8(content).ok();
    }
    let whole_lines = memchr::memrchr(b'\n', &content[..READ_BYTES])?;
    std::str::from_utf8(&content[..whole_lines]).ok()
}

fn write_words(node: &Node, into: &mut String) {
    match node {
        Node::Text(text) => into.push_str(&text.value),
        Node::InlineCode(code) => into.push_str(&code.value),
        Node::InlineMath(math) => into.push_str(&math.value),
        Node::Image(image) => into.push_str(&image.alt),
        Node::ImageReference(image) => into.push_str(&image.alt),
        Node::Break(_) => into.push(' '),
        _ => {
            for child in node.children().into_iter().flatten() {
                write_words(child, into);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Heading, Opening, READ_BYTES};

    fn title(markdown: &str) -> Option<String> {
        Heading::of("text/markdown", &Opening::of(markdown.as_bytes())).map(|found| found.0)
    }

    #[test]
    fn a_document_is_named_by_its_first_heading_with_words() {
        for (markdown, wanted) in [
            ("# Release notes 0.9\n\ntext", Some("Release notes 0.9")),
            (
                "Some text first.\n\n## Second level\n# Later",
                Some("Second level"),
            ),
            ("Underlined\n===\n", Some("Underlined")),
            ("#\n\n# Words", Some("Words")),
            (
                "# The `plan` for **big** [links](https://a.example) ##",
                Some("The plan for big links"),
            ),
            ("# ![Nessa](logo.png) guide", Some("Nessa guide")),
            ("# <b>Bold</b>\ttab", Some("Bold tab")),
            ("# a\u{202e}b", Some("ab")),
            ("---\ntitle: hidden\n---\n\n# Shown", Some("Shown")),
            ("```sh\n# a comment\n```\n\n# Real", Some("Real")),
            ("<!--\n# hidden\n-->\n\n# Shown", Some("Shown")),
            ("> # quoted\n\n- # listed\n", None),
            ("#no-space\n", None),
            ("Only text.", None),
            ("", None),
        ] {
            assert_eq!(title(markdown).as_deref(), wanted, "{markdown:?}");
        }
    }

    #[test]
    fn only_a_document_has_a_heading() {
        for (media_type, found) in [
            ("text/markdown", true),
            ("text/markdown; charset=utf-8", true),
            ("TEXT/MARKDOWN", true),
            ("text/plain", false),
            ("text/html", false),
            ("application/octet-stream", false),
        ] {
            assert_eq!(
                Heading::of(media_type, &Opening::of(b"# Words")).is_some(),
                found,
                "{media_type}"
            );
        }
        assert_eq!(Heading::of("text/markdown", &Opening::of(b"# \xff")), None);
    }

    #[test]
    fn a_long_heading_is_cut_at_a_whole_character() {
        let found = title(&format!("# {}", "é".repeat(300))).unwrap();
        assert_eq!(found, "é".repeat(Heading::MAX_BYTES / 2));
    }

    #[test]
    fn a_heading_is_read_only_near_the_start_and_only_whole() {
        let filler = "word\n".repeat(READ_BYTES / 5 - 2);
        let near = format!("{filler}\n# Cut {}\n", "x".repeat(100));
        assert_eq!(title(&near), None);
        assert_eq!(title(&format!("# First\n{near}")).as_deref(), Some("First"));
        assert_eq!(title(&"x".repeat(READ_BYTES + 1)), None);
        let wide = format!("# First\n\n{}", "é\n".repeat(READ_BYTES));
        assert_eq!(title(&wide).as_deref(), Some("First"));
    }
}
