use nessa_artifacts::domain::Place;
use nessa_protocol::product::generated::ArtifactPlace;

use crate::application::library_place;

pub fn place_asked(place: &ArtifactPlace) -> Option<Place> {
    library_place(place.folder_id.as_deref(), place.channel_id.as_deref())
}

pub fn place_told(place: &Place) -> ArtifactPlace {
    ArtifactPlace {
        folder_id: place.folder().map(|id| id.to_string()),
        channel_id: place.project().map(|project| project.as_str().to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            let read = place_told(&place_asked(&asked(folder, channel)).unwrap());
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
            assert_eq!(place_asked(&asked(folder, channel)), None);
        }
    }
}
