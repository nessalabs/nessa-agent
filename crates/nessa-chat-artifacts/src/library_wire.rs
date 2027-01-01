use nessa_artifacts::domain::Place;
use nessa_product_values::shapes::{ArtifactKind, ArtifactPlace};

use crate::{library_place, ArtifactKind as Kind};

pub fn place_asked(place: &ArtifactPlace) -> Option<Place> {
    library_place(place.folder_id.as_deref(), place.project_id.as_deref())
}

pub fn place_told(place: &Place) -> ArtifactPlace {
    ArtifactPlace {
        folder_id: place.folder().map(|id| id.to_string()),
        project_id: place.project().map(|project| project.as_str().to_owned()),
    }
}

pub fn kind_told(kind: Kind) -> ArtifactKind {
    match kind {
        Kind::Document => ArtifactKind::Document,
        Kind::Page => ArtifactKind::Page,
        Kind::Dashboard => ArtifactKind::Dashboard,
        Kind::Investigation => ArtifactKind::Investigation,
        Kind::Text => ArtifactKind::Text,
        Kind::Word => ArtifactKind::Word,
        Kind::Spreadsheet => ArtifactKind::Spreadsheet,
        Kind::Slides => ArtifactKind::Slides,
        Kind::Pdf => ArtifactKind::Pdf,
        Kind::Image => ArtifactKind::Image,
        Kind::Video => ArtifactKind::Video,
        Kind::Audio => ArtifactKind::Audio,
        Kind::Code => ArtifactKind::Code,
        Kind::Data => ArtifactKind::Data,
        Kind::Archive => ArtifactKind::Archive,
        Kind::Other => ArtifactKind::Other,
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
            project_id: channel.map(str::to_owned),
        }
    }

    #[test]
    fn a_place_is_a_folder_or_a_project_or_neither_and_reads_back_the_same() {
        for (folder, channel) in [(None, None), (Some(FOLDER), None), (None, Some(PROJECT))] {
            let read = place_told(&place_asked(&asked(folder, channel)).unwrap());
            assert_eq!(
                (read.folder_id.as_deref(), read.project_id.as_deref()),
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
