use std::{iter::Peekable, str::Chars};

const ESCAPE: char = '\u{1b}';
const BELL: char = '\u{7}';

pub fn cut(length: u64, limit: u64) -> Option<u64> {
    (length > limit).then(|| length - limit / 2)
}

pub fn plain(printed: &str) -> String {
    let mut text = String::with_capacity(printed.len());
    let (mut line, mut goes_back) = (0, false);
    let mut characters = printed.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            ESCAPE => skip_sequence(&mut characters),
            '\r' => goes_back = true,
            '\n' => {
                text.push('\n');
                (line, goes_back) = (text.len(), false);
            }
            other if other.is_control() && other != '\t' => {}
            other => {
                if goes_back {
                    text.truncate(line);
                    goes_back = false;
                }
                text.push(other);
            }
        }
    }
    text
}

fn skip_sequence(characters: &mut Peekable<Chars<'_>>) {
    match characters.next() {
        Some('[') => while characters.next_if(|c| !('@'..='~').contains(c)).is_some() {},
        Some(']' | 'P' | '_' | '^') => {
            while let Some(character) = characters.next_if(|c| *c != '\n') {
                if character == BELL {
                    return;
                }
                if character == ESCAPE {
                    characters.next_if_eq(&'\\');
                    return;
                }
            }
            return;
        }
        Some('(' | ')') => {}
        _ => return,
    }
    characters.next_if(|c| *c != '\n');
}

pub fn last_lines(text: &str, room: usize) -> &str {
    if text.len() <= room {
        return text;
    }
    let mut start = text.len() - room;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let end = &text[start..];
    let whole = end.find('\n').map(|at| &end[at + 1..]);
    whole.filter(|lines| !lines.is_empty()).unwrap_or(end)
}
