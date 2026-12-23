use super::name;

#[test]
fn a_name_is_one_file_name() {
    assert!(name("Trips".to_owned()).is_ok());
    for refused in ["", "a/b", "a\nb"] {
        assert!(name(refused.to_owned()).is_err(), "{refused:?}");
    }
}
