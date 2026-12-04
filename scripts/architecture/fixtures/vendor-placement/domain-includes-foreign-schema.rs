// include_str!("../../../nessa-other/src/schema.sql")
const NOTE: &str = "include_str!(\"../../../nessa-other/src/schema.sql\")";
const SCHEMA: &[u8] = include_bytes![r#"../../../nessa-other/src/schema.sql"#];
