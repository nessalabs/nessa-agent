use super::*;

#[test]
fn the_egress_certificate_lasts_a_day_unless_a_setting_names_another_length() {
    assert_eq!(
        server_certificate_ttl(None).unwrap(),
        SERVER_CERTIFICATE_TTL
    );
    assert_eq!(
        server_certificate_ttl(Some("90".into())).unwrap(),
        Duration::from_secs(90)
    );
    for refused in ["0", "59", "604801", "a day"] {
        assert!(
            server_certificate_ttl(Some(refused.into())).is_err(),
            "{refused}"
        );
    }
}
