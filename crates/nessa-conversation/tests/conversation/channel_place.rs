use super::*;

const FIRST: &str = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40";
const SECOND: &str = "7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60";

fn twin(box_id: &str, seed: u8) -> ChannelTwin {
    ChannelTwin::new(
        PlaceBox::new(box_id).unwrap(),
        ChannelId::from_random([seed; 10]),
    )
    .unwrap()
}

#[test]
fn a_box_id_is_a_canonical_uuid() {
    assert!(PlaceBox::new(FIRST).is_ok());
    for refused in [
        "",
        "not-a-uuid",
        &FIRST.to_uppercase(),
        &FIRST.replace('-', ""),
        &format!(" {FIRST}"),
    ] {
        assert_eq!(
            PlaceBox::new(refused),
            Err(ChannelRefusal::Place),
            "{refused}"
        );
    }
}

#[test]
fn a_twin_is_a_made_channel() {
    assert_eq!(
        ChannelTwin::new(PlaceBox::new(FIRST).unwrap(), ChannelId::default_channel()),
        Err(ChannelRefusal::Place)
    );
}

#[test]
fn a_place_with_no_row_is_here_at_version_zero() {
    let place = ChannelPlace::here();
    assert_eq!(place.version(), 0);
    assert_eq!(place.home(), None);
    assert!(place.twins().is_empty());
    assert_eq!(ChannelPlace::default(), place);
}

#[test]
fn homing_moves_the_version_and_keeps_one_twin_a_box_in_box_order() {
    let here = ChannelPlace::here();
    let second = here.homed(Some(&twin(SECOND, 2))).unwrap();
    assert_eq!(second.version(), 1);
    assert_eq!(second.home().unwrap().as_str(), SECOND);
    let first = second.homed(Some(&twin(FIRST, 1))).unwrap();
    assert_eq!(
        first
            .twins()
            .iter()
            .map(|twin| twin.box_id().as_str())
            .collect::<Vec<_>>(),
        [FIRST, SECOND]
    );
    let replaced = first.homed(Some(&twin(SECOND, 9))).unwrap();
    assert_eq!(replaced.twins().len(), 2);
    assert_eq!(replaced.home_twin(), Some(&twin(SECOND, 9)));
    let back = replaced.homed(None).unwrap();
    assert_eq!(back.version(), 4);
    assert_eq!(back.home(), None);
    assert_eq!(back.twins(), replaced.twins());
}

#[test]
fn a_place_holds_only_what_homing_can_make() {
    assert_eq!(
        ChannelPlace::new(1, Some(PlaceBox::new(FIRST).unwrap()), vec![]),
        Err(ChannelRefusal::Place)
    );
    assert_eq!(
        ChannelPlace::new(1, None, vec![twin(SECOND, 2), twin(FIRST, 1)]),
        Err(ChannelRefusal::Place)
    );
    assert_eq!(
        ChannelPlace::new(1, None, vec![twin(FIRST, 1), twin(FIRST, 2)]),
        Err(ChannelRefusal::Place)
    );
    assert_eq!(
        ChannelPlace::new(MAX_PLACE_VERSION + 1, None, vec![]),
        Err(ChannelRefusal::Place)
    );
    let last = ChannelPlace::new(MAX_PLACE_VERSION, None, vec![]).unwrap();
    assert_eq!(last.homed(None), Err(ChannelRefusal::Place));
    let many = (0..=MAX_CHANNEL_TWINS)
        .map(|index| twin(&format!("00000000-0000-4000-8000-{index:012}"), 1))
        .collect::<Vec<_>>();
    assert_eq!(
        ChannelPlace::new(0, None, many[..MAX_CHANNEL_TWINS].to_vec())
            .map(|place| place.twins().len()),
        Ok(MAX_CHANNEL_TWINS)
    );
    assert_eq!(ChannelPlace::new(0, None, many), Err(ChannelRefusal::Place));
}

#[test]
fn a_twin_names_its_root_gateway_within_bounds() {
    let root = ChannelId::default_channel();
    assert!(TwinOf::new(&"g".repeat(MAX_TWIN_GATEWAY_BYTES), root.clone()).is_ok());
    for refused in [
        String::new(),
        "g".repeat(MAX_TWIN_GATEWAY_BYTES + 1),
        "gate\nway".to_owned(),
    ] {
        assert_eq!(
            TwinOf::new(&refused, root.clone()),
            Err(ChannelRefusal::Place)
        );
    }
}
