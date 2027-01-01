use super::*;

#[test]
fn spec_permgrant_013_accessibility_is_not_asked_for_where_no_entry_helps() {
    assert_eq!(accessibility(true, || false), GrantStatus::Granted);
    assert_eq!(accessibility(false, || true), GrantStatus::NotGranted);
    assert_eq!(accessibility(false, || false), GrantStatus::NotApplicable);
}

#[test]
fn spec_permgrant_013_only_the_panel_clears_the_entry_both_apps_share() {
    let clears = |role, is_bundled, identifier| {
        entries_it_clears(Probe::ScreenCapture, role, is_bundled, identifier)
    };
    assert_eq!(
        clears(Role::Panel, true, "so.nessa.app.panel"),
        ["so.nessa.app", "so.nessa.app.panel"]
    );
    assert!(clears(Role::Nessa, true, "so.nessa.app").is_empty());
    assert!(clears(Role::Panel, false, "so.nessa.app.panel").is_empty());
}

#[test]
fn spec_permgrant_014_either_app_clears_nessas_full_disk_access() {
    let clears = |role, is_bundled, identifier| {
        entries_it_clears(Probe::FullDiskAccess, role, is_bundled, identifier)
    };
    for (role, identifier) in [
        (Role::Panel, "so.nessa.app.panel"),
        (Role::Nessa, "so.nessa.app"),
    ] {
        assert_eq!(
            clears(role, true, identifier),
            ["so.nessa.app", "so.nessa.app.messages"]
        );
        assert!(clears(role, false, identifier).is_empty());
    }
}
