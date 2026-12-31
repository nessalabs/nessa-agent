use std::collections::HashMap;

const MOST_STEPS: usize = 64 * 1024;
const DEEPEST: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLarge;

#[derive(Debug, Default)]
pub(crate) struct Values<'a>(HashMap<&'a str, String>);

impl<'a> Values<'a> {
    pub fn learn(&mut self, line: &'a str) -> bool {
        let Some((name, value)) = line
            .strip_prefix('@')
            .and_then(|definition| definition.split_once('='))
        else {
            return false;
        };
        let name = name.trim_end();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return false;
        }
        self.0.insert(name, unescaped(value.trim()));
        true
    }

    pub fn filling(&self) -> Filling<'_, 'a> {
        Filling {
            values: self,
            left: MOST_STEPS,
        }
    }
}

pub(crate) struct Filling<'v, 'a> {
    values: &'v Values<'a>,
    left: usize,
}

impl<'v> Filling<'v, '_> {
    pub fn fill(&mut self, text: &str) -> Result<String, TooLarge> {
        let mut out = String::new();
        let mut inside = Vec::new();
        self.add(text, &mut inside, &mut out)?;
        Ok(out)
    }

    fn put(&mut self, text: &str, out: &mut String) -> Result<(), TooLarge> {
        self.left = self.left.checked_sub(text.len()).ok_or(TooLarge)?;
        out.push_str(text);
        Ok(())
    }

    fn add(
        &mut self,
        text: &str,
        inside: &mut Vec<&'v str>,
        out: &mut String,
    ) -> Result<(), TooLarge> {
        if text.len() > self.left {
            return Err(TooLarge);
        }
        let mut rest = text;
        while let Some((before, opened)) = rest.split_once("{{") {
            self.put(before, out)?;
            let Some((name, after)) = opened.split_once("}}") else {
                return self.put(&rest[before.len()..], out);
            };
            let written = name.len() + 4;
            let known = self.values.0.get_key_value(name.trim());
            match known {
                Some((name, value)) if !inside.contains(name) && inside.len() < DEEPEST => {
                    self.left = self.left.checked_sub(written).ok_or(TooLarge)?;
                    inside.push(name);
                    self.add(value, inside, out)?;
                    inside.pop();
                }
                _ => {
                    let end = before.len() + written;
                    self.put(&rest[before.len()..end], out)?;
                }
            }
            rest = after;
        }
        self.put(rest, out)
    }
}

fn unescaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut letters = value.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            out.push(letter);
            continue;
        }
        match letters.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}
