const EXAMPLES: [&str; 4] = ["example", "sample", "template", "dist"];

pub fn is_env(name: &str) -> bool {
    name == ".env"
        || name
            .strip_prefix(".env.")
            .is_some_and(|rest| !rest.split('.').any(|part| EXAMPLES.contains(&part)))
}
