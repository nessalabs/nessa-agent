pub use nessa_chat_ports::{
    artifact_kind, media_type_for, ArtifactKind, FileChunks, FolderFile, FolderFileRefusal,
    FolderFiles, FolderPath, PublishFuture,
};

#[cfg(test)]
mod tests {
    use super::{artifact_kind, media_type_for, ArtifactKind};

    #[test]
    fn spec_library_004_every_published_media_type_has_one_kind() {
        let names = [
            ("plan.md", ArtifactKind::Document),
            ("issues.dashboard.json", ArtifactKind::Dashboard),
            ("Issues.Dashboard.JSON", ArtifactKind::Dashboard),
            ("issues.json", ArtifactKind::Data),
            ("notes.txt", ArtifactKind::Text),
            ("main.rs", ArtifactKind::Text),
            ("letter.docx", ArtifactKind::Word),
            ("site.html", ArtifactKind::Page),
            ("table.csv", ArtifactKind::Spreadsheet),
            ("budget.xlsx", ArtifactKind::Spreadsheet),
            ("deck.pptx", ArtifactKind::Slides),
            ("paper.pdf", ArtifactKind::Pdf),
            ("shot.png", ArtifactKind::Image),
            ("logo.svg", ArtifactKind::Image),
            ("clip.mp4", ArtifactKind::Video),
            ("voice.mp3", ArtifactKind::Audio),
            ("app.js", ArtifactKind::Code),
            ("style.css", ArtifactKind::Code),
            ("data.json", ArtifactKind::Data),
            ("feed.xml", ArtifactKind::Data),
            ("bundle.zip", ArtifactKind::Archive),
            ("blob.bin", ArtifactKind::Other),
        ];
        for (name, kind) in names {
            assert_eq!(artifact_kind(media_type_for(name).as_str()), kind, "{name}");
        }
        assert_eq!(
            artifact_kind("TEXT/HTML; charset=utf-8"),
            ArtifactKind::Page
        );
        assert_eq!(artifact_kind("image/avif"), ArtifactKind::Image);
        let mut listed: Vec<&str> = ArtifactKind::ALL
            .into_iter()
            .flat_map(ArtifactKind::media_types)
            .copied()
            .collect();
        let before = listed.len();
        listed.sort_unstable();
        listed.dedup();
        assert_eq!(listed.len(), before, "a media type is in one kind only");
    }

    #[test]
    fn spec_library_004_chat_kinds_mean_what_the_chat_chip_means() {
        let shared: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/artifact-kinds.json")).unwrap();
        let cases = shared["cases"].as_array().unwrap();
        for case in cases {
            let media_type = case["mediaType"].as_str().unwrap();
            let library = case["library"].as_str().unwrap();
            let chip = case["chip"].as_str().unwrap();
            assert_eq!(artifact_kind(media_type).as_str(), library, "{media_type}");
            assert!(chip == "file" || chip == library, "{media_type}");
            assert_eq!(
                chip != "file",
                artifact_kind(media_type).shows_in_chat(),
                "{media_type}"
            );
        }
        for kind in ArtifactKind::ALL
            .into_iter()
            .filter(|kind| kind.shows_in_chat())
        {
            for media_type in kind.media_types() {
                assert!(
                    cases
                        .iter()
                        .any(|case| case["mediaType"] == *media_type
                            && case["chip"] == kind.as_str()),
                    "{media_type}"
                );
            }
        }
    }

    #[test]
    fn a_name_is_published_as_its_kind_and_anything_else_as_bytes() {
        assert_eq!(media_type_for("plan.md").as_str(), "text/markdown");
        assert_eq!(media_type_for("Report.HTML").as_str(), "text/html");
        assert_eq!(media_type_for("shot.png").as_str(), "image/png");
        assert_eq!(media_type_for("main.rs").as_str(), "text/plain");
        assert_eq!(
            media_type_for("data.bin").as_str(),
            "application/octet-stream"
        );
        assert_eq!(
            media_type_for("Makefile").as_str(),
            "application/octet-stream"
        );
    }

    #[test]
    fn spec_chatvideo_001_every_video_extension_is_a_video() {
        let cases = [
            ("clip.mp4", "video/mp4"),
            ("clip.m4v", "video/mp4"),
            ("clip.webm", "video/webm"),
            ("Screen Recording.MOV", "video/quicktime"),
        ];
        for (file, expected) in cases {
            let media_type = media_type_for(file);
            assert_eq!(media_type.as_str(), expected, "{file}");
            assert_eq!(artifact_kind(media_type.as_str()), ArtifactKind::Video);
        }
    }

    #[test]
    fn spec_publish_003_only_the_published_file_names_its_type() {
        let cases = [
            ("lupin.md", "text/markdown"),
            ("sherlock_holmes_research.md", "text/markdown"),
            ("Brief.MARKDOWN", "text/markdown"),
            ("site.htm", "text/html"),
            ("report", "application/octet-stream"),
            ("Makefile", "application/octet-stream"),
            ("shot.png", "image/png"),
        ];
        for (file, expected) in cases {
            assert_eq!(media_type_for(file).as_str(), expected, "{file}");
        }
    }
}
