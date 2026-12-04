pub fn nothing() {}

#[cfg(test)]
mod tests {
    #[test]
    fn opens() {
        let _ = nessa_local_database::rusqlite::Connection::open_in_memory();
        let _ = rusqlite::Connection::open("x");
    }
}
