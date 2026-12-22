/// Whether `character` draws nothing or changes how its neighbours are drawn:
/// a control, a bidirectional mark, a joiner, a filler or a tag. A name shown
/// to a person refuses these, so it can neither look blank nor read as
/// another name.
pub fn hidden_character(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{00ad}'
                | '\u{034f}'
                | '\u{061c}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{2800}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{e0000}'..='\u{e0fff}'
        )
}

#[cfg(test)]
mod tests {
    use super::hidden_character;

    #[test]
    fn spec_apppane_001_each_kind_of_hidden_character_is_named() {
        for hidden in [
            '\n',
            '\u{ad}',
            '\u{61c}',
            '\u{180e}',
            '\u{200b}',
            '\u{202e}',
            '\u{2066}',
            '\u{206a}',
            '\u{2800}',
            '\u{3164}',
            '\u{fe0f}',
            '\u{feff}',
            '\u{e0041}',
        ] {
            assert!(hidden_character(hidden), "{hidden:?}");
        }
        for shown in ['a', ' ', '\u{e9}', '\u{5b57}', '\u{1f600}'] {
            assert!(!hidden_character(shown), "{shown:?}");
        }
    }
}
