use super::*;

#[test]
fn a_handed_sign_in_is_read_and_never_written() {
    let handed = HandedSignIn::new("ghu_token".to_owned(), "42", "octo".to_owned()).unwrap();
    let state = handed.load().unwrap();
    let sign_in = state.sign_in.unwrap();
    assert_eq!(
        (sign_in.account.id, sign_in.account.login.as_str()),
        (42, "octo")
    );
    assert!(!handed.save(state.generation, &sign_in).unwrap());
    assert_eq!(
        handed.refresh(state.generation, &sign_in, &sign_in),
        Ok(None)
    );
    assert_eq!(handed.sign_out(), Err(StoreFailed));
    assert!(HandedSignIn::new(String::new(), "42", "octo".to_owned()).is_none());
    assert!(HandedSignIn::new("t".to_owned(), "0", "octo".to_owned()).is_none());
    assert!(HandedSignIn::new("t".to_owned(), "42", String::new()).is_none());
}
