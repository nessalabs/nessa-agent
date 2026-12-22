use super::{name, place, wire_place};
use nessa_protocol::product::generated::ArtifactPlace;

const FOLDER: &str = "0123456789abcdef0123456789abcdef";
const PROJECT: &str = "ch_abcdefghij";

fn asked(folder: Option<&str>, channel: Option<&str>) -> ArtifactPlace {
    ArtifactPlace {
        folder_id: folder.map(str::to_owned),
        channel_id: channel.map(str::to_owned),
    }
}

#[test]
fn a_place_is_a_folder_or_a_project_or_neither_and_reads_back_the_same() {
    for (folder, channel) in [(None, None), (Some(FOLDER), None), (None, Some(PROJECT))] {
        let read = wire_place(&place(asked(folder, channel)).unwrap());
        assert_eq!(
            (read.folder_id.as_deref(), read.channel_id.as_deref()),
            (folder, channel)
        );
    }
    for (folder, channel) in [
        (Some(FOLDER), Some(PROJECT)),
        (Some("not a folder"), None),
        (None, Some("default")),
        (None, Some("not a project")),
    ] {
        assert!(
            place(asked(folder, channel)).is_err(),
            "{folder:?} {channel:?}"
        );
    }
}

#[test]
fn a_name_is_one_file_name() {
    assert!(name("Trips".to_owned()).is_ok());
    for refused in ["", "a/b", "a\nb"] {
        assert!(name(refused.to_owned()).is_err(), "{refused:?}");
    }
}
