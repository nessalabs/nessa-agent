use super::*;
use crate::domain::PrincipalId;

fn admits(caller: &str, linked_by: &str) -> bool {
    CedarLinkUsePolicy::new()
        .unwrap()
        .admits(&LinkUseFacts {
            caller: &PrincipalId::new(caller).unwrap(),
            linked_by: &PrincipalId::new(linked_by).unwrap(),
        })
        .unwrap()
}

#[test]
fn only_the_principal_that_made_the_link_uses_it() {
    assert!(admits("owner", "owner"));
    assert!(!admits("admin", "owner"));
    assert!(!admits("owner", "admin"));
}
