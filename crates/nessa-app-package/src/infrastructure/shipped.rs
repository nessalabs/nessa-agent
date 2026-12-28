use std::collections::BTreeMap;

use nessa_apps_core::shipped::{ShippedVersion, SHIPPED};

use crate::{verify_package, PackageError, VerifiedPackage};

struct Bundle {
    app: &'static str,
    manifest: &'static [u8],
    assets: &'static [(&'static str, &'static [u8])],
}

const BUNDLES: &[Bundle] = &[
    Bundle {
        app: "student-workspace",
        manifest: include_bytes!(
            "../../../../packages/nessa-client/examples/student-workspace/manifest.json"
        ),
        assets: &[(
            "index.html",
            include_bytes!(
                "../../../../packages/nessa-client/examples/student-workspace/index.html"
            ),
        )],
    },
    Bundle {
        app: "experiments",
        manifest: include_bytes!("../../shipped/experiments/manifest.json"),
        assets: &[(
            "index.html",
            include_bytes!("../../shipped/experiments/index.html"),
        )],
    },
    Bundle {
        app: "side-chat",
        manifest: include_bytes!(
            "../../../../packages/nessa-client/examples/side-chat/manifest.json"
        ),
        assets: &[(
            "index.html",
            include_bytes!("../../../../packages/nessa-client/examples/side-chat/index.html"),
        )],
    },
    Bundle {
        app: "workflows",
        manifest: include_bytes!(
            "../../../../packages/nessa-client/examples/workflows/manifest.json"
        ),
        assets: &[(
            "index.html",
            include_bytes!("../../../../packages/nessa-client/examples/workflows/index.html"),
        )],
    },
];

#[derive(Debug, Eq, PartialEq)]
pub enum ShippedRefusal {
    NotBundled,
    Invalid(PackageError),
    OtherDigest,
}

pub fn shipped_package(version: &ShippedVersion<&str>) -> Result<VerifiedPackage, ShippedRefusal> {
    let bundle = BUNDLES
        .iter()
        .find(|bundle| bundle.app == version.app)
        .ok_or(ShippedRefusal::NotBundled)?;
    let assets = bundle
        .assets
        .iter()
        .map(|(path, bytes)| ((*path).to_owned(), bytes.to_vec()))
        .collect::<BTreeMap<_, _>>();
    let package =
        verify_package(bundle.manifest.to_vec(), assets).map_err(ShippedRefusal::Invalid)?;
    if package.manifest().app_id().as_str() != version.app || package.digest() != version.digest {
        return Err(ShippedRefusal::OtherDigest);
    }
    Ok(package)
}

pub fn shipped_version(app: &str, digest: &str) -> Option<&'static ShippedVersion<&'static str>> {
    SHIPPED
        .iter()
        .find(|version| version.app == app && version.digest == digest)
}
