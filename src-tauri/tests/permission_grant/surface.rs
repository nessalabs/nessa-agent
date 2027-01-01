use super::Surface;

#[test]
fn spec_permgrant_013_the_card_gets_the_name_of_the_app_as_it_is() {
    let page = Surface::Guide.page("Nessa+Work & #2");
    let url = url::Url::parse("app://nessa/")
        .unwrap()
        .join(&page)
        .unwrap();
    let app = url.query_pairs().find(|(key, _)| key == "app").unwrap().1;
    assert_eq!(app, "Nessa+Work & #2");
}
