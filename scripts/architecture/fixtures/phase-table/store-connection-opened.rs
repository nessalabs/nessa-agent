use nessa_local_database::rusqlite::{Connection, OpenFlags};

pub fn read(path: &std::path::Path) {
    let _ = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY);
}
