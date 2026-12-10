//! The adapter packages Nessa ships for Claude and Codex, read from the
//! harness package each one is installed from, so the version a profile
//! checks at `initialize` has one source.

use serde_json::Value;
use std::sync::LazyLock;

/// One shipped adapter package: its npm name and exact version.
pub(crate) struct BundledHarness {
    pub(crate) name: String,
    pub(crate) version: String,
}

impl BundledHarness {
    fn read(package: &str) -> Self {
        let package: Value = serde_json::from_str(package).expect("a harness package is JSON");
        let dependencies = package["dependencies"]
            .as_object()
            .expect("a harness package names its adapter");
        let [(name, version)] = dependencies.iter().collect::<Vec<_>>()[..] else {
            panic!("a harness package pins exactly one adapter");
        };
        Self {
            name: name.clone(),
            version: version
                .as_str()
                .expect("a harness package pins an exact version")
                .to_owned(),
        }
    }
}

/// The Claude adapter package Nessa ships.
pub(crate) static CLAUDE: LazyLock<BundledHarness> = LazyLock::new(|| {
    BundledHarness::read(include_str!(
        "../../../../harnesses/claude-acp/package.json"
    ))
});

/// The Codex adapter package Nessa ships.
pub(crate) static CODEX: LazyLock<BundledHarness> = LazyLock::new(|| {
    BundledHarness::read(include_str!("../../../../harnesses/codex-acp/package.json"))
});
