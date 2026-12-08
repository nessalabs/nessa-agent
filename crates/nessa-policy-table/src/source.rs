use std::ops::Range;

/// Whether a policy permits or forbids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    /// `permit`.
    Permit,
    /// `forbid`.
    Forbid,
}

impl Effect {
    /// The other effect.
    pub const fn flipped(self) -> Self {
        match self {
            Self::Permit => Self::Forbid,
            Self::Forbid => Self::Permit,
        }
    }

    /// The Cedar keyword.
    pub const fn keyword(self) -> &'static str {
        match self {
            Self::Permit => "permit",
            Self::Forbid => "forbid",
        }
    }
}

/// Whether a condition is a `when` or an `unless`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ConditionKind {
    /// `when { .. }`.
    When,
    /// `unless { .. }`.
    Unless,
}

/// One `when` or `unless` clause of a policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condition {
    /// `when` or `unless`.
    pub kind: ConditionKind,
    /// The clause in the file, keyword through closing brace.
    pub span: Range<usize>,
    /// The text between the braces.
    pub body: Range<usize>,
    /// Its top-level `||` operands, or its top-level `&&` operands when it
    /// has no top-level `||`; none when it is a single operand.
    pub operands: Vec<Part>,
    /// The string members of every set literal in it.
    pub members: Vec<Part>,
}

/// A piece of a condition that a mutant takes out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    /// The piece itself.
    pub text: Range<usize>,
    /// What is cut to take it out: the piece and one separator beside it.
    pub cut: Range<usize>,
}

/// One policy statement of a Cedar file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Policy {
    /// The value of its `@id` annotation.
    pub id: Option<String>,
    /// Its effect.
    pub effect: Effect,
    /// The statement in the file, first annotation through `;`.
    pub span: Range<usize>,
    /// The effect keyword in the file.
    pub effect_span: Range<usize>,
    /// Its conditions, in order.
    pub conditions: Vec<Condition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(Range<usize>),
    Text(Range<usize>, String),
    Mark(u8, usize),
}

impl Token {
    fn start(&self) -> usize {
        match self {
            Self::Word(range) | Self::Text(range, _) => range.start,
            Self::Mark(_, at) => *at,
        }
    }

    fn end(&self) -> usize {
        match self {
            Self::Word(range) | Self::Text(range, _) => range.end,
            Self::Mark(_, at) => at + 1,
        }
    }
}

fn tokens(src: &str) -> Vec<Token> {
    let bytes = src.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte.is_ascii_whitespace() {
            at += 1;
        } else if bytes[at..].starts_with(b"//") {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
        } else if byte == b'"' {
            let start = at;
            let mut value = String::new();
            at += 1;
            while at < bytes.len() && bytes[at] != b'"' {
                if bytes[at] == b'\\' && at + 1 < bytes.len() {
                    let (decoded, used) = escape(&src[at + 1..]);
                    value.push(decoded);
                    at += 1 + used;
                    continue;
                }
                let next = src[at..].chars().next().unwrap_or_default();
                value.push(next);
                at += next.len_utf8().max(1);
            }
            at = (at + 1).min(bytes.len());
            found.push(Token::Text(start..at, value));
        } else if byte.is_ascii_alphanumeric() || byte == b'_' || !byte.is_ascii() {
            let start = at;
            while at < bytes.len()
                && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_' || !bytes[at].is_ascii())
            {
                at += 1;
            }
            found.push(Token::Word(start..at));
        } else {
            found.push(Token::Mark(byte, at));
            at += 1;
        }
    }
    found
}

/// The policies of a Cedar file, in order.
pub fn policies(src: &str) -> Vec<Policy> {
    let all = tokens(src);
    let mut found = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (index, token) in all.iter().enumerate() {
        match token {
            Token::Mark(b'(' | b'{' | b'[', _) => depth += 1,
            Token::Mark(b')' | b'}' | b']', _) => depth = depth.saturating_sub(1),
            Token::Mark(b';', at) if depth == 0 => {
                if let Some(policy) = statement(src, &all[start..index], at + 1) {
                    found.push(policy);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    found
}

fn statement(src: &str, body: &[Token], end: usize) -> Option<Policy> {
    let first = body.first()?;
    let mut id = None;
    let mut effect = None;
    let mut conditions = Vec::new();
    let mut depth = 0usize;
    let mut index = 0;
    while index < body.len() {
        match &body[index] {
            Token::Mark(b'@', _) if depth == 0 => {
                if let [Token::Word(name), Token::Mark(b'(', _), Token::Text(_, value), Token::Mark(b')', _), ..] =
                    &body[index + 1..]
                {
                    if &src[name.clone()] == "id" {
                        id = Some(value.clone());
                    }
                    index += 5;
                    continue;
                }
            }
            Token::Mark(b'(' | b'{' | b'[', _) => depth += 1,
            Token::Mark(b')' | b'}' | b']', _) => depth = depth.saturating_sub(1),
            Token::Word(range) if depth == 0 => match (&src[range.clone()], effect.is_some()) {
                ("permit", false) => effect = Some((Effect::Permit, range.clone())),
                ("forbid", false) => effect = Some((Effect::Forbid, range.clone())),
                ("when" | "unless", true) => {
                    let kind = if &src[range.clone()] == "when" {
                        ConditionKind::When
                    } else {
                        ConditionKind::Unless
                    };
                    if let Some((close, body_range)) = braces(&body[index + 1..]) {
                        let inside: Vec<Token> = body[index + 1..]
                            .iter()
                            .filter(|token| token.start() >= body_range.start)
                            .take_while(|token| token.start() < close)
                            .cloned()
                            .collect();
                        conditions.push(Condition {
                            kind,
                            span: range.start..close + 1,
                            body: body_range,
                            operands: operands(&inside),
                            members: members(&inside),
                        });
                        index += 1 + body[index + 1..]
                            .iter()
                            .position(|token| token == &Token::Mark(b'}', close))
                            .unwrap_or(0);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        index += 1;
    }
    let (effect, effect_span) = effect?;
    Some(Policy {
        id,
        effect,
        span: first.start()..end,
        effect_span,
        conditions,
    })
}

fn operands(inside: &[Token]) -> Vec<Part> {
    for operator in [b'|', b'&'] {
        let mut depth = 0usize;
        let mut pieces: Vec<Range<usize>> = Vec::new();
        let mut from: Option<usize> = None;
        let mut to = 0;
        let mut index = 0;
        while index < inside.len() {
            let token = &inside[index];
            match token {
                Token::Mark(b'(' | b'{' | b'[', _) => depth += 1,
                Token::Mark(b')' | b'}' | b']', _) => depth = depth.saturating_sub(1),
                Token::Mark(mark, at) if depth == 0 && *mark == operator => {
                    if let Some(Token::Mark(next, next_at)) = inside.get(index + 1) {
                        if *next == operator && *next_at == at + 1 {
                            if let Some(start) = from.take() {
                                pieces.push(start..to);
                            }
                            index += 2;
                            continue;
                        }
                    }
                }
                _ => {}
            }
            from.get_or_insert(token.start());
            to = token.end();
            index += 1;
        }
        if let Some(start) = from {
            pieces.push(start..to);
        }
        if pieces.len() > 1 {
            return cuts(&pieces);
        }
    }
    Vec::new()
}

fn members(inside: &[Token]) -> Vec<Part> {
    let mut found = Vec::new();
    for (open, token) in inside.iter().enumerate() {
        if !matches!(token, Token::Mark(b'[', _)) {
            continue;
        }
        let mut depth = 0usize;
        let mut elements: Vec<(Range<usize>, bool)> = Vec::new();
        let mut current: Vec<&Token> = Vec::new();
        for token in &inside[open + 1..] {
            match token {
                Token::Mark(b'(' | b'{' | b'[', _) => depth += 1,
                Token::Mark(b')' | b'}' | b']', _) if depth > 0 => depth -= 1,
                Token::Mark(b']' | b',', _) => {
                    if let (Some(first), Some(last)) = (current.first(), current.last()) {
                        let text = matches!(current[..], [Token::Text(..)]);
                        elements.push((first.start()..last.end(), text));
                    }
                    current.clear();
                    if matches!(token, Token::Mark(b']', _)) {
                        break;
                    }
                    continue;
                }
                _ => {}
            }
            current.push(token);
        }
        let ranges: Vec<Range<usize>> = elements.iter().map(|(range, _)| range.clone()).collect();
        found.extend(
            cuts(&ranges)
                .into_iter()
                .zip(&elements)
                .filter(|(_, (_, text))| *text)
                .map(|(part, _)| part),
        );
    }
    found
}

fn cuts(pieces: &[Range<usize>]) -> Vec<Part> {
    pieces
        .iter()
        .enumerate()
        .map(|(at, piece)| {
            let cut = match (
                pieces.get(at + 1),
                at.checked_sub(1).map(|before| &pieces[before]),
            ) {
                (Some(next), _) => piece.start..next.start,
                (None, Some(before)) => before.end..piece.end,
                (None, None) => piece.clone(),
            };
            Part {
                text: piece.clone(),
                cut,
            }
        })
        .collect()
}

fn braces(after: &[Token]) -> Option<(usize, Range<usize>)> {
    let Some(Token::Mark(b'{', open)) = after.first() else {
        return None;
    };
    let mut depth = 0usize;
    for token in after {
        match token {
            Token::Mark(b'(' | b'{' | b'[', _) => depth += 1,
            Token::Mark(b')' | b'}' | b']', at) => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((*at, open + 1..*at));
                }
            }
            _ => {}
        }
    }
    None
}

pub(crate) fn unquote(text: &str) -> String {
    match tokens(text).first() {
        Some(Token::Text(_, value)) => value.clone(),
        _ => text.to_owned(),
    }
}

fn escape(rest: &str) -> (char, usize) {
    let Some(first) = rest.chars().next() else {
        return ('\\', 0);
    };
    let simple = match first {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        '0' => Some('\0'),
        '\\' | '"' | '\'' => Some(first),
        _ => None,
    };
    if let Some(decoded) = simple {
        return (decoded, 1);
    }
    if first == 'u' && rest[1..].starts_with('{') {
        if let Some(close) = rest.find('}') {
            if let Some(decoded) = rest
                .get(2..close)
                .and_then(|digits| u32::from_str_radix(digits, 16).ok())
                .and_then(char::from_u32)
            {
                return (decoded, close + 1);
            }
        }
    }
    (first, first.len_utf8())
}
