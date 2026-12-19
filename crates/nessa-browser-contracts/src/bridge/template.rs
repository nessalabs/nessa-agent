//! Filling a world script's placeholders in one pass.
//!
//! Values are placed once and never searched again, so a typed value or a page
//! path that spells a placeholder stays as it was.

/// `template` with each `(placeholder, value)` placed where the placeholder
/// stands. The earliest placeholder in the text wins at each point.
pub(crate) fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    loop {
        let next = values
            .iter()
            .filter_map(|(name, value)| rest.find(name).map(|at| (at, *name, *value)))
            .min_by_key(|(at, name, _)| (*at, std::cmp::Reverse(name.len())));
        match next {
            Some((at, name, value)) => {
                filled.push_str(&rest[..at]);
                filled.push_str(value);
                rest = &rest[at + name.len()..];
            }
            None => {
                filled.push_str(rest);
                return filled;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn a_value_that_spells_a_placeholder_is_kept() {
        let filled = fill(
            "var a=__A__;var b=__B__;",
            &[("__A__", "\"__B__\""), ("__B__", "\"__A__\"")],
        );
        assert_eq!(filled, "var a=\"__B__\";var b=\"__A__\";");
    }

    #[test]
    fn every_place_a_placeholder_stands_is_filled() {
        assert_eq!(fill("__A__+__A__", &[("__A__", "1")]), "1+1");
    }
}
