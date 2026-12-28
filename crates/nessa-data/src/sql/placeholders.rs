pub(crate) fn numbered(sql: &str) -> String {
    let mut output = String::with_capacity(sql.len() + 8);
    let mut next = 0_u32;
    let mut quote: Option<char> = None;
    let mut characters = sql.chars().peekable();
    while let Some(character) = characters.next() {
        if let Some(open) = quote {
            output.push(character);
            if character == open {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => {
                quote = Some(character);
                output.push(character);
            }
            '?' => {
                let mut digits = String::new();
                while let Some(digit) = characters.peek().copied().filter(char::is_ascii_digit) {
                    digits.push(digit);
                    characters.next();
                }
                output.push('$');
                if digits.is_empty() {
                    next += 1;
                    output.push_str(&next.to_string());
                } else {
                    next = next.max(digits.parse().unwrap_or(0));
                    output.push_str(&digits);
                }
            }
            other => output.push(other),
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::numbered;

    #[test]
    fn question_marks_become_dollar_numbers_outside_quotes() {
        assert_eq!(
            numbered("SELECT ?1, ?2 WHERE a=?1"),
            "SELECT $1, $2 WHERE a=$1"
        );
        assert_eq!(numbered("VALUES(?, ?)"), "VALUES($1, $2)");
        assert_eq!(
            numbered("SELECT '?1', \"q?\" , ?3"),
            "SELECT '?1', \"q?\" , $3"
        );
        assert_eq!(numbered("x = 'it''s' AND y=?1"), "x = 'it''s' AND y=$1");
    }
}
