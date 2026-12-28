use nessa_data::local::rusqlite::Connection;

const SCHEMA: &str = include_str!("schema.sql");

pub fn open(path: &str) -> Connection {
    Connection::open(path).unwrap()
}
