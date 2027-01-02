use super::*;

fn build(length: u64) -> Build {
    Build {
        length,
        modified_seconds: 1,
        modified_nanos: 2,
    }
}

#[test]
fn every_message_reads_back_as_itself() {
    let to_panel = [
        ToPanel::State {
            state: NessaState::unconnected(),
        },
        ToPanel::State {
            state: NessaState {
                above_setup: true,
                update: Some(Release {
                    from: "0.2.2".into(),
                    version: "0.2.3".into(),
                    notes: Some("notes".into()),
                }),
                gateway: GatewayStartup::Starting {
                    revision: 4,
                    step: crate::host::StartupStep::Launching,
                },
                setups_recorded: 2,
                installing: true,
            },
        },
        ToPanel::Ask {
            id: 7,
            ask: PanelAsk::Show,
        },
        ToPanel::Ask {
            id: 8,
            ask: PanelAsk::TrayRect,
        },
        ToPanel::UpdateProgress {
            progress: Downloaded {
                downloaded: 3,
                total: Some(9),
            },
        },
        ToPanel::UpdateFailed {
            reason: "offline".into(),
        },
        ToPanel::Leave {
            why: RelaunchWhy::PersonAsked,
        },
    ];
    for message in to_panel {
        let line = serde_json::to_string(&message).unwrap();
        assert_eq!(serde_json::from_str::<ToPanel>(&line).unwrap(), message);
    }
    let to_nessa = [
        ToNessa::OpenWindow,
        ToNessa::RestartSetup,
        ToNessa::Summoned { showing: true },
        ToNessa::Summoned { showing: false },
        ToNessa::InstallUpdate {
            version: "1.2.0".into(),
        },
        ToNessa::RetryGateway,
        ToNessa::Stays,
        ToNessa::Relaunch {
            why: RelaunchWhy::NessaDidNotStartIt,
            showing: true,
        },
        ToNessa::Answer {
            id: 7,
            answer: PanelAnswer::Shown { error: None },
        },
        ToNessa::Answer {
            id: 8,
            answer: PanelAnswer::Shown {
                error: Some("no window".to_owned()),
            },
        },
        ToNessa::Answer {
            id: 9,
            answer: PanelAnswer::TrayRect {
                rect: Some(TrayRect {
                    x: 1200.0,
                    y: 0.0,
                    width: 24.0,
                    height: 24.0,
                }),
            },
        },
        ToNessa::Answer {
            id: 10,
            answer: PanelAnswer::TrayRect { rect: None },
        },
    ];
    for message in to_nessa {
        let line = serde_json::to_string(&message).unwrap();
        assert_eq!(serde_json::from_str::<ToNessa>(&line).unwrap(), message);
    }
}

#[test]
fn a_message_for_one_app_is_not_read_as_the_other_s() {
    let open = serde_json::to_string(&ToNessa::OpenWindow).unwrap();
    assert!(serde_json::from_str::<ToPanel>(&open).is_err());
    let show = serde_json::to_string(&ToPanel::Ask {
        id: 1,
        ask: PanelAsk::Show,
    })
    .unwrap();
    assert!(serde_json::from_str::<ToNessa>(&show).is_err());
}

#[test]
fn the_panel_links_the_nessa_it_came_with_and_leaves_for_another_build_on_disk() {
    let hello = |on_disk, came_with: Option<u64>| Hello {
        nonce: "n".into(),
        panel: build(on_disk),
        came_with: came_with.map(build),
        nessa: Peer {
            version: "1.0".into(),
            gateway_home: None,
            session: 1,
            process: 5,
        },
    };
    assert_eq!(greet(build(7), None, &hello(7, Some(7))), Greeting::Accept);
    assert_eq!(
        greet(build(7), None, &hello(8, Some(7))),
        Greeting::Accept,
        "an old Nessa keeps its old panel after the app is replaced"
    );
    assert_eq!(
        greet(build(7), None, &hello(8, Some(8))),
        Greeting::Leave(LeaveWhy::ReplacedOnDisk),
        "a new build with the same version number is another build"
    );
    assert_eq!(
        greet(build(8), None, &hello(8, Some(7))),
        Greeting::OtherVersion
    );
    assert_eq!(
        greet(build(7), None, &hello(7, None)),
        Greeting::OtherVersion
    );
}

#[test]
fn spec_panelapp_013_nessa_opens_again_once_when_macos_does_not_count_its_panel_as_nessa() {
    assert!(opens_again(false, true, false));
    assert!(!opens_again(true, true, false));
    assert!(!opens_again(false, false, false));
    assert!(!opens_again(false, true, true));
}

#[test]
fn spec_panelapp_013_only_a_bundled_nessa_is_opened_by_macos() {
    let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
    let panel = &other_executables(nessa, Role::Panel)[0];
    assert_eq!(
        bundle_macos_opens(nessa, Role::Nessa),
        Some(PathBuf::from("/Applications/Nessa.app"))
    );
    assert_eq!(bundle_macos_opens(panel, Role::Panel), None);
    let bare = Path::new("/work/target/debug/nessa-app");
    assert_eq!(bundle_macos_opens(bare, Role::Nessa), None);
}

#[test]
fn spec_permgrant_013_the_panel_counts_as_nessa_only_under_the_nessa_that_started_it() {
    let counts = |role, launch, parent, responsible| {
        Lineage {
            own: 50,
            parent,
            responsible: Some(responsible),
        }
        .counts_as_nessa(role, launch)
    };
    assert!(counts(Role::Panel, Launch::ByNessa, 40, 40));
    assert!(counts(Role::Panel, Launch::AfterACrash, 40, 40));
    assert!(!counts(Role::Panel, Launch::ByNessa, 40, 30));
    assert!(!counts(Role::Panel, Launch::ByNessa, 1, 50));
    assert!(!counts(Role::Panel, Launch::Plain, 40, 40));
    assert!(counts(Role::Nessa, Launch::Plain, 1, 50));
    assert!(!counts(Role::Nessa, Launch::Plain, 1, 30));
    let unknown = Lineage {
        own: 50,
        parent: 40,
        responsible: None,
    };
    assert!(unknown.counts_as_nessa(Role::Panel, Launch::ByNessa));
    assert!(!unknown.counts_as_nessa(Role::Panel, Launch::Plain));
}

#[test]
fn spec_permgrant_013_both_apps_hand_over_nessa() {
    let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
    let panel = &other_executables(nessa, Role::Panel)[0];
    let bundle = Some(PathBuf::from("/Applications/Nessa.app"));
    assert_eq!(nessa_bundle(nessa, Role::Nessa), bundle);
    assert_eq!(nessa_bundle(panel, Role::Panel), bundle);
    let bare = Path::new("/work/target/debug/nessa-panel");
    assert_eq!(nessa_bundle(bare, Role::Panel), None);
}

#[test]
fn spec_gwhome_005_a_panel_of_another_gateway_home_leaves() {
    let hello = Hello {
        nonce: "n".into(),
        panel: build(7),
        came_with: Some(build(7)),
        nessa: Peer {
            version: "1.0".into(),
            gateway_home: Some("main".into()),
            session: 1,
            process: 5,
        },
    };
    assert_eq!(greet(build(7), Some("main"), &hello), Greeting::Accept);
    assert_eq!(
        greet(build(7), Some("other"), &hello),
        Greeting::Leave(LeaveWhy::AnotherGateway)
    );
    let unnamed: Peer = serde_json::from_str(r#"{"version":"0.9","session":1}"#).unwrap();
    let older = Hello {
        came_with: None,
        nessa: unnamed,
        ..hello
    };
    assert_eq!(greet(build(7), None, &older), Greeting::OtherVersion);
}

#[test]
fn a_proof_holds_only_for_its_token_role_and_nonce() {
    let made = proof("secret", Role::Panel, "n1");
    assert!(proven("secret", Role::Panel, "n1", &made));
    assert!(!proven("secreT", Role::Panel, "n1", &made));
    assert!(!proven("secret", Role::Nessa, "n1", &made));
    assert!(!proven("secret", Role::Panel, "n2", &made));
    assert!(!proven("secret", Role::Panel, "n1", &made[1..]));
    assert_eq!(made.len(), 64);
}

#[test]
fn a_state_too_long_for_one_line_keeps_its_offer_without_the_notes() {
    let release = |notes: &str| -> crate::updater::Release {
        serde_json::from_value(serde_json::json!({
            "from": "1.0.0", "version": "1.1.0", "notes": notes
        }))
        .unwrap()
    };
    let long = NessaState {
        update: Some(release(&"\"".repeat(MAX_LINE as usize / 2))),
        ..NessaState::unconnected()
    }
    .fitted();
    let kept = long.update.expect("the offer stays");
    assert_eq!(kept.version, "1.1.0");
    assert_eq!(kept.notes, None);
    let short = NessaState {
        update: Some(release("Fixes")),
        ..NessaState::unconnected()
    }
    .fitted();
    assert_eq!(short.update.unwrap().notes.as_deref(), Some("Fixes"));
}

#[test]
fn only_a_panel_launched_by_nessa_takes_an_argument() {
    assert_eq!(read_arguments(Role::Nessa, &[]), Ok(Launch::Plain));
    assert_eq!(read_arguments(Role::Panel, &[]), Ok(Launch::Plain));
    assert_eq!(
        read_arguments(Role::Panel, &[LAUNCHED_BY_NESSA.into()]),
        Ok(Launch::ByNessa)
    );
    for launch in [Launch::ByNessa, Launch::AfterACrash] {
        let told = launch.argument().expect("the panel is told");
        assert_eq!(read_arguments(Role::Panel, &[told.into()]), Ok(launch));
        assert!(read_arguments(Role::Nessa, &[told.into()]).is_err());
    }
    assert!(read_arguments(Role::Nessa, &["login_shell".into()]).is_err());
    assert!(read_arguments(
        Role::Panel,
        &[LAUNCHED_BY_NESSA.into(), LAUNCHED_BY_NESSA.into()]
    )
    .is_err());
}

#[test]
fn both_apps_keep_their_files_under_nessas_identifier() {
    let nessa: serde_json::Value =
        serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
    let panel: serde_json::Value =
        serde_json::from_str(include_str!("../../panel/tauri.conf.json")).unwrap();
    let nessa = nessa["identifier"].as_str().unwrap();
    let panel = panel["identifier"].as_str().unwrap();
    assert_eq!(panel, format!("{nessa}{PANEL_IDENTIFIER_SUFFIX}"));
    assert_eq!(shared_identifier(panel), nessa);
    assert_eq!(shared_identifier(nessa), nessa);
}

#[test]
fn a_bundled_nessa_starts_only_its_own_helper_and_a_bare_build_its_sibling() {
    let mac = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
    assert_eq!(
        other_executables(mac, Role::Panel),
        vec![PathBuf::from(
            "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel"
        )]
    );
    let dev = Path::new("/repo/target/debug/nessa-app");
    assert_eq!(
        other_executables(dev, Role::Panel),
        vec![PathBuf::from(format!(
            "/repo/target/debug/nessa-panel{}",
            std::env::consts::EXE_SUFFIX
        ))]
    );
}

#[test]
fn process_wide_duties_belong_to_nessa_and_never_to_the_panel() {
    for duty in Duty::ALL {
        assert!(Role::Nessa.owns(duty), "{duty:?}");
        assert!(!Role::Panel.owns(duty), "{duty:?}");
    }
}

#[test]
fn both_roles_find_the_folder_that_holds_nessa() {
    let helper = Path::new(
        "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
    );
    assert_eq!(
        nessa_folder(helper, Role::Panel),
        Some(PathBuf::from("/Applications/Nessa.app/Contents/MacOS"))
    );
    assert_eq!(
        nessa_folder(Path::new("/usr/bin/nessa-panel"), Role::Panel),
        Some(PathBuf::from("/usr/bin"))
    );
    assert_eq!(
        nessa_folder(
            Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa"),
            Role::Nessa
        ),
        Some(PathBuf::from("/Applications/Nessa.app/Contents/MacOS"))
    );
    assert_eq!(
        nessa_folder(
            Path::new("/tmp/Nessa Panel.app/Contents/MacOS/Nessa Panel"),
            Role::Panel
        ),
        None
    );
}

#[test]
fn the_helper_reads_shared_resources_from_the_enclosing_app() {
    let helper = Path::new(
        "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
    );
    let own = PathBuf::from(
        "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/Resources",
    );
    assert_eq!(
        shared_resources(Some(helper), own),
        PathBuf::from("/Applications/Nessa.app/Contents/Resources")
    );

    let nessa = Path::new("/Applications/Nessa.app/Contents/MacOS/Nessa");
    let resources = PathBuf::from("/Applications/Nessa.app/Contents/Resources");
    assert_eq!(shared_resources(Some(nessa), resources.clone()), resources);

    let stray = Path::new("/tmp/Nessa Panel.app/Contents/MacOS/Nessa Panel");
    let beside = PathBuf::from("/tmp/Nessa Panel.app/Contents/Resources");
    assert_eq!(shared_resources(Some(stray), beside.clone()), beside);
    assert_eq!(shared_resources(None, beside.clone()), beside);
}

#[test]
fn the_helper_reaches_only_the_nessa_that_holds_it() {
    let panel = Path::new(
        "/Applications/Nessa.app/Contents/Library/LoginItems/Nessa Panel.app/Contents/MacOS/Nessa Panel",
    );
    assert_eq!(
        other_executables(panel, Role::Nessa),
        vec![PathBuf::from(
            "/Applications/Nessa.app/Contents/MacOS/Nessa"
        )]
    );
    let stray = Path::new("/tmp/Other.app/Contents/MacOS/nessa-panel");
    assert!(other_executables(stray, Role::Nessa).is_empty());
    let dev = Path::new("/repo/target/debug/nessa-panel");
    let found = other_executables(dev, Role::Nessa);
    assert!(found.contains(&PathBuf::from(format!(
        "/repo/target/debug/nessa-app{}",
        std::env::consts::EXE_SUFFIX
    ))));
}
