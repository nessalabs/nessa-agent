pub fn open(path: &std::path::Path) {
    let _ = nessa_local_database::open(path, &schema());
}
