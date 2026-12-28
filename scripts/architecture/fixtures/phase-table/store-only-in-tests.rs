pub fn nothing() {}

#[cfg(test)]
mod tests {
    #[test]
    fn opens() {
        let _ = nessa_data::local::rusqlite::Connection::open_in_memory();
        let _ = rusqlite::Connection::open("x");
    }
}
