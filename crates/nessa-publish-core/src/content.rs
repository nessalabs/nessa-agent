#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    App,
    Doc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub media_type: String,
    pub bytes: Vec<u8>,
}

const START_PAGES: [(Kind, &str, &str); 2] = [
    (Kind::App, "text/html", "index.html"),
    (Kind::Doc, "text/markdown", "index.md"),
];

pub fn kind_of(media_type: &str) -> Option<Kind> {
    let essence = media_type.split(';').next().unwrap_or_default().trim();
    START_PAGES
        .iter()
        .find(|(_, media, _)| essence.eq_ignore_ascii_case(media))
        .map(|(kind, _, _)| *kind)
}

pub fn files(kind: Kind, bytes: Vec<u8>) -> Vec<File> {
    START_PAGES
        .iter()
        .filter(|(held, _, _)| *held == kind)
        .map(|(_, media_type, path)| File {
            path: (*path).to_owned(),
            media_type: (*media_type).to_owned(),
            bytes: bytes.clone(),
        })
        .collect()
}
