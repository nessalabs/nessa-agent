use super::error::DocumentError;

/// Largest policy document, in bytes.
pub const MAX_DOCUMENT_BYTES: usize = 3 * 1024 * 1024;

const MAX_DEPTH: usize = 32;
const MAX_JSON_STRING_BYTES: usize = 256 * 1024;

pub(crate) fn scan(text: &str) -> Result<(), DocumentError> {
    if text.len() > MAX_DOCUMENT_BYTES {
        return Err(DocumentError::TooLarge);
    }
    let mut scanner = Scanner { text, index: 0 };
    scanner.value(0)?;
    scanner.skip_ws();
    if scanner.peek().is_some() {
        return Err(DocumentError::TrailingInput);
    }
    Ok(())
}

struct Scanner<'a> {
    text: &'a str,
    index: usize,
}

impl<'a> Scanner<'a> {
    fn peek(&self) -> Option<char> {
        self.text[self.index..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let character = self.peek()?;
        self.index += character.len_utf8();
        Some(character)
    }

    fn expect(&mut self, want: char) -> Result<(), DocumentError> {
        if self.bump() == Some(want) {
            Ok(())
        } else {
            Err(DocumentError::NotJson)
        }
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.bump();
        }
    }

    fn literal(&mut self, text: &str) -> Result<(), DocumentError> {
        if self.text[self.index..].starts_with(text) {
            self.index += text.len();
            Ok(())
        } else {
            Err(DocumentError::NotJson)
        }
    }

    fn value(&mut self, depth: usize) -> Result<(), DocumentError> {
        if depth > MAX_DEPTH {
            return Err(DocumentError::NotJson);
        }
        self.skip_ws();
        match self.peek() {
            Some('{') => self.object(depth),
            Some('[') => self.array(depth),
            Some('"') => self.string().map(|_| ()),
            Some('t') => self.literal("true"),
            Some('f') => self.literal("false"),
            Some('n') => self.literal("null"),
            Some('-' | '0'..='9') => self.number(),
            _ => Err(DocumentError::NotJson),
        }
    }

    fn object(&mut self, depth: usize) -> Result<(), DocumentError> {
        self.expect('{')?;
        self.skip_ws();
        if self.peek() == Some('}') {
            self.bump();
            return Ok(());
        }
        let mut keys = Vec::new();
        loop {
            self.skip_ws();
            let key = self.string()?;
            if keys.iter().any(|seen: &String| seen == &key) {
                return Err(DocumentError::DuplicateKey);
            }
            keys.push(key);
            self.skip_ws();
            self.expect(':')?;
            self.value(depth + 1)?;
            self.skip_ws();
            match self.bump() {
                Some(',') => continue,
                Some('}') => return Ok(()),
                _ => return Err(DocumentError::NotJson),
            }
        }
    }

    fn array(&mut self, depth: usize) -> Result<(), DocumentError> {
        self.expect('[')?;
        self.skip_ws();
        if self.peek() == Some(']') {
            self.bump();
            return Ok(());
        }
        loop {
            self.value(depth + 1)?;
            self.skip_ws();
            match self.bump() {
                Some(',') => continue,
                Some(']') => return Ok(()),
                _ => return Err(DocumentError::NotJson),
            }
        }
    }

    fn string(&mut self) -> Result<String, DocumentError> {
        self.expect('"')?;
        let mut out = String::new();
        loop {
            let character = self.bump().ok_or(DocumentError::NotJson)?;
            let decoded = match character {
                '"' => return Ok(out),
                '\\' => self.escape()?,
                control if control.is_control() => return Err(DocumentError::NotJson),
                other => other,
            };
            if out.len() + decoded.len_utf8() > MAX_JSON_STRING_BYTES {
                return Err(DocumentError::NotJson);
            }
            out.push(decoded);
        }
    }

    fn escape(&mut self) -> Result<char, DocumentError> {
        match self.bump() {
            Some(character @ ('"' | '\\' | '/')) => Ok(character),
            Some('b') => Ok('\u{0008}'),
            Some('f') => Ok('\u{000c}'),
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('u') => self.unicode_escape(),
            _ => Err(DocumentError::NotJson),
        }
    }

    fn unicode_escape(&mut self) -> Result<char, DocumentError> {
        let unit = self.hex4()?;
        if (0xD800..=0xDBFF).contains(&unit) {
            if self.bump() != Some('\\') || self.bump() != Some('u') {
                return Err(DocumentError::NotJson);
            }
            let low = self.hex4()?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(DocumentError::NotJson);
            }
            let point = 0x10000 + (((unit - 0xD800) as u32) << 10) + (low as u32 - 0xDC00);
            return char::from_u32(point).ok_or(DocumentError::NotJson);
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            return Err(DocumentError::NotJson);
        }
        char::from_u32(unit as u32).ok_or(DocumentError::NotJson)
    }

    fn hex4(&mut self) -> Result<u16, DocumentError> {
        let mut value = 0u16;
        for _ in 0..4 {
            let character = self.bump().ok_or(DocumentError::NotJson)?;
            let digit = match character {
                '0'..='9' => character as u16 - '0' as u16,
                'a'..='f' => character as u16 - 'a' as u16 + 10,
                'A'..='F' => character as u16 - 'A' as u16 + 10,
                _ => return Err(DocumentError::NotJson),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn number(&mut self) -> Result<(), DocumentError> {
        if self.peek() == Some('-') {
            self.bump();
        }
        match self.bump() {
            Some('0') => {}
            Some('1'..='9') => self.digits(false)?,
            _ => return Err(DocumentError::NotJson),
        }
        if self.peek() == Some('.') {
            self.bump();
            self.digits(true)?;
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.bump();
            if matches!(self.peek(), Some('+' | '-')) {
                self.bump();
            }
            self.digits(true)?;
        }
        Ok(())
    }

    fn digits(&mut self, required: bool) -> Result<(), DocumentError> {
        let mut count = 0usize;
        while matches!(self.peek(), Some('0'..='9')) {
            count += 1;
            if count > 40 {
                return Err(DocumentError::NotJson);
            }
            self.bump();
        }
        if required && count == 0 {
            return Err(DocumentError::NotJson);
        }
        Ok(())
    }
}
