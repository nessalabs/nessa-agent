pub fn open(path: &std::path::Path) {
    let _ = nessa_data::local::open(path, &schema());
}
