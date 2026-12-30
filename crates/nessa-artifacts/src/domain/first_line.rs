use super::{FoldedName, ANCHORABLE_MEDIA_TYPE};
use nessa_artifacts_core::{decide_title, TitleFacts, TitleFrom};
use nessa_types::hidden_text::hidden_character;
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

const READ_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FirstLine(String);

impl FirstLine {
    pub const MAX_BYTES: usize = 255;

    pub fn new(text: &str) -> Option<Self> {
        let words = seen_words(text);
        let words = seen_words(start_within(&words, Self::MAX_BYTES));
        (!words.is_empty()).then_some(Self(words))
    }

    pub fn of(media_type: &str, opening: &Opening) -> Option<Self> {
        let essence = media_type.split(';').next().unwrap_or_default().trim();
        if !essence.eq_ignore_ascii_case(ANCHORABLE_MEDIA_TYPE) {
            return None;
        }
        let mut line = String::new();
        let mut unseen = 0_usize;
        let mut in_code = false;
        for event in Parser::new_ext(opening.0.as_deref()?, grammar()) {
            match &event {
                Event::Start(Tag::CodeBlock(_)) => in_code = true,
                Event::End(TagEnd::CodeBlock) => in_code = false,
                _ => {}
            }
            let ends = match &event {
                Event::Start(tag) if draws_no_words(&tag.to_end()) => {
                    unseen += 1;
                    false
                }
                Event::End(tag) if draws_no_words(tag) => {
                    unseen -= 1;
                    false
                }
                _ if unseen > 0 => false,
                Event::Text(text) if in_code => {
                    let mut lines = text.split(['\n', '\r']);
                    line.push_str(lines.next().unwrap_or_default());
                    for next in lines {
                        if let Some(found) = Self::new(&line) {
                            return Some(found);
                        }
                        line.clear();
                        line.push_str(next);
                    }
                    false
                }
                Event::Text(text) | Event::Code(text) => {
                    line.push_str(text);
                    false
                }
                Event::SoftBreak | Event::End(TagEnd::TableCell) => {
                    line.push(' ');
                    false
                }
                Event::HardBreak => true,
                Event::InlineHtml(tag) => is_break(tag),
                Event::Start(tag) => ends_a_line(&tag.to_end()),
                Event::End(tag) => ends_a_line(tag),
                _ => false,
            };
            if ends {
                if let Some(found) = Self::new(&line) {
                    return Some(found);
                }
                line.clear();
            }
        }
        None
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

pub fn shown_title(renamed: bool, first_line: Option<&FirstLine>) -> Option<&FirstLine> {
    first_line.filter(|_| first_line_shows(renamed))
}

pub fn first_line_shows(renamed: bool) -> bool {
    let facts = TitleFacts {
        renamed,
        first_line: true,
    };
    decide_title(facts) == TitleFrom::FirstLine
}

fn is_dropped(character: char) -> bool {
    let joins = matches!(character, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}');
    hidden_character(character) && !joins
}

fn grammar() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_TASKLISTS
}

fn draws_no_words(tag: &TagEnd) -> bool {
    matches!(tag, TagEnd::Image | TagEnd::FootnoteDefinition)
}

fn ends_a_line(tag: &TagEnd) -> bool {
    !matches!(
        tag,
        TagEnd::Emphasis
            | TagEnd::Strong
            | TagEnd::Strikethrough
            | TagEnd::Link
            | TagEnd::TableCell
    )
}

fn is_break(tag: &str) -> bool {
    let Some((start, rest)) = tag.split_at_checked(3) else {
        return false;
    };
    start.eq_ignore_ascii_case("<br")
        && rest.starts_with(|next: char| next == '/' || next == '>' || next.is_ascii_whitespace())
}

fn start_within(text: &str, bytes: usize) -> &str {
    let mut end = text.len().min(bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn seen_words(text: &str) -> String {
    text.split(|character: char| character.is_whitespace() || character.is_control())
        .map(|word| word.replace(is_dropped, ""))
        .filter(|word| word.contains(|character| !hidden_character(character)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn start_of(content: &[u8]) -> Option<&str> {
    let cut = content.len() > READ_BYTES;
    let read = if cut {
        &content[..memchr::memrchr(b'\n', &content[..READ_BYTES])?]
    } else {
        content
    };
    let text = std::str::from_utf8(read).ok()?;
    after_front_matter(text.strip_prefix('\u{feff}').unwrap_or(text), cut)
}

fn after_front_matter(text: &str, cut: bool) -> Option<&str> {
    let mut lines = text.split_inclusive('\n');
    let opened = lines.next().unwrap_or_default();
    let ends: &[&str] = match opened.trim_end() {
        "---" => &["---", "..."],
        "+++" => &["+++"],
        _ => return Some(text),
    };
    let mut read = opened.len();
    for line in lines {
        if read == opened.len() && line.trim().is_empty() {
            return Some(text);
        }
        read += line.len();
        if ends.contains(&line.trim_end()) {
            return Some(&text[read..]);
        }
    }
    (!cut).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::{FirstLine, Opening, READ_BYTES};

    fn title(markdown: &str) -> Option<String> {
        FirstLine::of("text/markdown", &Opening::of(markdown.as_bytes())).map(|found| found.0)
    }

    #[test]
    fn spec_artstore_031_only_a_document_has_a_first_line() {
        for (media_type, found) in [
            ("text/markdown", true),
            ("text/markdown; charset=utf-8", true),
            ("TEXT/MARKDOWN", true),
            ("text/plain", false),
            ("text/html", false),
            ("application/octet-stream", false),
        ] {
            assert_eq!(
                FirstLine::of(media_type, &Opening::of(b"# Words")).is_some(),
                found,
                "{media_type}"
            );
        }
        assert_eq!(
            FirstLine::of("text/markdown", &Opening::of(b"# \xff")),
            None
        );
    }

    #[test]
    fn spec_artstore_031_a_long_first_line_is_cut_at_a_whole_character() {
        let found = title(&format!("# {}", "é".repeat(300))).unwrap();
        assert_eq!(found, "é".repeat(FirstLine::MAX_BYTES / 2));
    }

    #[test]
    fn a_kept_first_line_reads_back_as_itself() {
        for joiner in ["\u{200c}", "\u{200d}", "\u{fe0f}"] {
            for joiners in [1, 84, 85, 86, 300] {
                let run = joiner.repeat(joiners);
                for text in [
                    format!("{run}a"),
                    format!("a {run}b"),
                    format!("a{run}b {run}"),
                    format!("{} {run}c", "é".repeat(100)),
                ] {
                    let found = title(&format!("# {text}"));
                    let kept = found
                        .as_deref()
                        .and_then(FirstLine::new)
                        .map(|again| again.0);
                    assert_eq!(kept, found, "{joiners} {text:?}");
                }
            }
            assert_eq!(title(&format!("# {}a", joiner.repeat(86))), None);
        }
    }

    #[test]
    fn spec_artstore_031_a_first_line_is_read_only_near_the_start_and_only_whole() {
        let filler = "\n".repeat(READ_BYTES - 10);
        let near = format!("{filler}\n# Cut {}\n", "x".repeat(100));
        assert_eq!(title(&near), None);
        assert_eq!(title(&format!("# First\n{near}")).as_deref(), Some("First"));
        assert_eq!(title(&"x".repeat(READ_BYTES + 1)), None);
        let long = "key: value\n".repeat(READ_BYTES / 10);
        for fence in ["---", "+++"] {
            let closed = format!("{fence}\n# comment\n{fence}\n# First\n{long}");
            assert_eq!(title(&closed).as_deref(), Some("First"));
            let cut = format!("{fence}\n# comment\n{long}{fence}\n# First\n");
            assert_eq!(title(&cut), None);
        }
        let ruled = format!("---\n\n# First\n{long}");
        assert_eq!(title(&ruled).as_deref(), Some("First"));
        let wide = format!("# First\n\n{}", "é\n".repeat(READ_BYTES));
        assert_eq!(title(&wide).as_deref(), Some("First"));
    }

    #[test]
    fn a_document_made_to_be_hard_to_read_is_read() {
        for part in [
            ">", "> ", "- ", "1. ", "[", "![", "](", "*a ", "**a", "_a_", "`", "~~", "<", "<a ",
            "&", "\\", "|", "[^a]: ", "<!--", "\t", "=\n", "- a\n  ", "[a]: b\n",
        ] {
            let filler = part.repeat(READ_BYTES / part.len() - 8);
            assert_eq!(
                title(&format!("# First\n\n{filler}")).as_deref(),
                Some("First"),
                "{part:?}"
            );
            title(&format!("{filler}\n\n# Last"));
            title(&format!("# {filler}"));
        }
    }
}
