//! The package profile: how large an app package may be, and the smaller cut
//! that travels inline in one socket frame. The package verifier still owns
//! the bytes.

use std::collections::{BTreeMap, BTreeSet};

use base64::{engine::general_purpose::STANDARD, Engine};

use crate::{
    scaffold_package, scaffold_page_package, verify_package, AssetIntegrityError, PackageError,
    ServerRuntime, VerifiedPackage, MAX_PATH_BYTES,
};

/// The most decoded bytes one app package holds, manifest and files
/// together: the one owner of how large an app may be. A package past one
/// socket frame travels in parts.
pub const MAX_PACKAGE_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PACKAGE_VERSION_BYTES: usize = 128;
/// The most files one package holds.
pub const MAX_PACKAGE_ASSETS: usize = 8;
/// The most decoded bytes of a package that travels inline, in one 64 KiB
/// socket frame with the rest of its request. Larger ones travel in parts.
pub const MAX_INLINE_BYTES: usize = 44 * 1024;
/// The largest page [`scaffold_inline_page_package`] takes under any app id
/// of up to 64 bytes and a version of up to 16: the profile less what the
/// starter adds around the page. A client offers to install a page only up
/// to this size.
pub const MAX_PAGE_BYTES: usize = MAX_PACKAGE_BYTES - 4 * 1024;
/// The longest base64 field of a package in the profile.
pub const MAX_ENCODED_BYTES: usize = MAX_PACKAGE_BYTES.div_ceil(3) * 4;
const MAX_INLINE_ENCODED_BYTES: usize = MAX_INLINE_BYTES.div_ceil(3) * 4;

/// One held asset in the inline authoring profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InlineAsset {
    pub path: String,
    pub bytes_base64: String,
}

/// Held bytes for an app, base64 as the wire carries them. This is not an
/// installed app or a grant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InlinePackage {
    pub manifest_base64: String,
    pub assets: Vec<InlineAsset>,
}

/// Validation facts about the supplied package, not evidence of provenance.
#[derive(Debug, Eq, PartialEq)]
pub struct ValidationReceipt {
    pub app_id: String,
    pub package_version: String,
    pub entrypoint: String,
    pub asset_count: usize,
}

/// Stable authoring input refusals; none retain caller-provided bytes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InlineRefusal {
    InvalidEncoding,
    InlineLimit,
    ManifestInvalid,
    AssetInventory,
    AssetLength,
    AssetDigest,
}

impl From<PackageError> for InlineRefusal {
    fn from(error: PackageError) -> Self {
        match error {
            PackageError::TooManyFiles
            | PackageError::MissingAsset
            | PackageError::UndeclaredAsset => Self::AssetInventory,
            PackageError::AssetIntegrity(AssetIntegrityError::LengthMismatch) => Self::AssetLength,
            PackageError::AssetIntegrity(AssetIntegrityError::DigestMismatch) => Self::AssetDigest,
            PackageError::ManifestTooLarge
            | PackageError::MalformedManifest
            | PackageError::UnsupportedVersion(_)
            | PackageError::InvalidAppId(_)
            | PackageError::InvalidPackageVersion
            | PackageError::InvalidRequestedCapabilities
            | PackageError::InvalidPath
            | PackageError::ConflictingPaths
            | PackageError::InvalidEntrypoint
            | PackageError::InvalidIcon
            | PackageError::InvalidServer
            | PackageError::InvalidDesktopRequests
            | PackageError::InvalidViews
            | PackageError::InvalidCommands
            | PackageError::InvalidSource
            | PackageError::InvalidDigest => Self::ManifestInvalid,
        }
    }
}

/// Build and encode the same verified starter as the package owner: static,
/// or a dynamic app whose server `server` runs.
///
/// # Errors
/// Rejects invalid declarations or content outside the small inline profile.
pub fn scaffold_inline_package(
    app_id: String,
    package_version: String,
    server: Option<ServerRuntime>,
) -> Result<InlinePackage, InlineRefusal> {
    checked_total(app_id.len(), package_version.len())?;
    encode_inline_package(&scaffold_package(app_id, package_version, server)?)
}

/// The inline starter whose page is `page` ([`scaffold_page_package`]).
///
/// # Errors
/// Rejects a page that leaves the package outside the inline profile, and
/// whatever the starter itself refuses.
pub fn scaffold_inline_page_package(
    app_id: String,
    package_version: String,
    page: &[u8],
) -> Result<InlinePackage, InlineRefusal> {
    checked_total(
        checked_total(app_id.len(), package_version.len())?,
        page.len(),
    )?;
    encode_inline_package(&scaffold_page_package(app_id, package_version, page)?)
}

/// Encode verified bytes in the inline profile, as `plugins.getPackage` hands an
/// installed package back. A package larger than the profile is refused
/// rather than cut.
///
/// # Errors
/// Rejects a package outside the small inline profile.
pub fn encode_inline_package(package: &VerifiedPackage) -> Result<InlinePackage, InlineRefusal> {
    let mut total = package.manifest().json().len();
    let mut count = 0;
    for (_, bytes) in package.assets() {
        total = checked_total(total, bytes.len())?;
        count += 1;
    }
    if count > MAX_PACKAGE_ASSETS {
        return Err(InlineRefusal::InlineLimit);
    }
    Ok(InlinePackage {
        manifest_base64: STANDARD.encode(package.manifest().json()),
        assets: package
            .assets()
            .map(|(path, bytes)| InlineAsset {
                path: path.to_owned(),
                bytes_base64: STANDARD.encode(bytes),
            })
            .collect(),
    })
}

/// Decode and verify the exact held bytes, keeping them for a caller that
/// installs or renders what it checked.
///
/// # Errors
/// Rejects invalid encoding, oversize input, and nonverifying packages.
pub fn verify_inline_package(input: &InlinePackage) -> Result<VerifiedPackage, InlineRefusal> {
    verify_inline(input)
}

pub fn admit_inline_package(input: &InlinePackage) -> Result<VerifiedPackage, InlineRefusal> {
    let package = verify_inline(input)?;
    if package.manifest().package_version().len() > MAX_PACKAGE_VERSION_BYTES {
        return Err(InlineRefusal::ManifestInvalid);
    }
    Ok(package)
}

/// Validate the exact held bytes and return only the verification facts.
///
/// # Errors
/// Rejects invalid encoding, oversize input, and nonverifying packages.
pub fn validate_inline_package(input: &InlinePackage) -> Result<ValidationReceipt, InlineRefusal> {
    let package = verify_inline(input)?;
    let manifest = package.manifest();
    Ok(ValidationReceipt {
        app_id: manifest.app_id().as_str().to_owned(),
        package_version: manifest.package_version().to_owned(),
        entrypoint: manifest.entrypoint().to_owned(),
        asset_count: package.assets().count(),
    })
}

fn verify_inline(input: &InlinePackage) -> Result<VerifiedPackage, InlineRefusal> {
    if input.assets.len() > MAX_PACKAGE_ASSETS {
        return Err(InlineRefusal::InlineLimit);
    }
    let mut total = decoded_size(&input.manifest_base64)?;
    let mut labels = BTreeSet::new();
    for asset in &input.assets {
        if asset.path.len() > MAX_PATH_BYTES || !labels.insert(asset.path.as_str()) {
            return Err(InlineRefusal::AssetInventory);
        }
        total = checked_total(total, decoded_size(&asset.bytes_base64)?)?;
    }
    let manifest = decode(&input.manifest_base64)?;
    let held = input
        .assets
        .iter()
        .map(|asset| Ok((asset.path.clone(), decode(&asset.bytes_base64)?)))
        .collect::<Result<BTreeMap<_, _>, InlineRefusal>>()?;
    Ok(verify_package(manifest, held)?)
}

/// Whether `package`, already in the profile, travels inline: its decoded
/// bytes fit one socket frame with the rest of a request.
pub fn fits_inline(package: &InlinePackage) -> bool {
    package
        .assets
        .iter()
        .map(|asset| asset.bytes_base64.len())
        .try_fold(package.manifest_base64.len(), usize::checked_add)
        .is_some_and(|encoded| encoded <= MAX_INLINE_ENCODED_BYTES)
}

fn checked_total(left: usize, right: usize) -> Result<usize, InlineRefusal> {
    left.checked_add(right)
        .filter(|sum| *sum <= MAX_PACKAGE_BYTES)
        .ok_or(InlineRefusal::InlineLimit)
}

fn decoded_size(text: &str) -> Result<usize, InlineRefusal> {
    let len = text.len();
    if len > MAX_ENCODED_BYTES {
        return Err(InlineRefusal::InlineLimit);
    }
    if len % 4 != 0 {
        return Err(InlineRefusal::InvalidEncoding);
    }
    let padding = if text.ends_with("==") {
        2
    } else {
        usize::from(text.ends_with('='))
    };
    checked_total(len / 4 * 3 - padding, 0)
}

fn decode(text: &str) -> Result<Vec<u8>, InlineRefusal> {
    // STANDARD requires canonical padding and rejects nonzero trailing bits.
    STANDARD
        .decode(text)
        .map_err(|_| InlineRefusal::InvalidEncoding)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_plugin_018_a_longer_package_version_is_not_admitted_and_still_opens() {
        let versioned = |length: usize| {
            scaffold_inline_package("notes".into(), "1".repeat(length), None).unwrap()
        };
        assert!(admit_inline_package(&versioned(MAX_PACKAGE_VERSION_BYTES)).is_ok());
        let longer = versioned(MAX_PACKAGE_VERSION_BYTES + 1);
        assert_eq!(
            admit_inline_package(&longer).unwrap_err(),
            InlineRefusal::ManifestInvalid
        );
        assert!(verify_inline_package(&longer).is_ok());
    }

    fn starter() -> InlinePackage {
        scaffold_inline_package("sample-app".to_owned(), "preview + 1".to_owned(), None).unwrap()
    }

    #[test]
    fn the_schema_bounds_are_the_profile_and_an_inline_install_fits_one_frame() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).unwrap();
        let defs = &schema["$defs"];
        for bound in [
            &defs["PluginPackage"]["properties"]["manifest"]["maxLength"],
            &defs["PluginPackageAsset"]["properties"]["bytes"]["maxLength"],
            &defs["PluginsCreateStarterParams"]["properties"]["page"]["maxLength"],
        ] {
            assert_eq!(bound.as_u64(), Some(MAX_ENCODED_BYTES as u64));
        }
        let frame = schema["x-frameBytes"]["maxPayloadBytes"].as_u64().unwrap() as usize;
        let padding = (MAX_PACKAGE_ASSETS + 1) * 4;
        let paths = MAX_PACKAGE_ASSETS * (MAX_PATH_BYTES + 32);
        assert!(MAX_INLINE_ENCODED_BYTES + padding + paths + 1024 <= frame);
    }

    #[test]
    fn a_page_becomes_the_entrypoint_of_a_static_app() {
        let page = b"<!doctype html><title>Report</title><p>hello</p>";
        let package =
            scaffold_inline_page_package("report".to_owned(), "1.0.0".to_owned(), page).unwrap();
        let verified = verify_inline_package(&package).unwrap();
        let entry = verified.manifest().entrypoint().to_owned();
        assert!(verified
            .assets()
            .any(|(path, bytes)| path == entry && bytes == page.as_slice()));
        assert_eq!(
            scaffold_inline_page_package(
                "report".to_owned(),
                "1.0.0".to_owned(),
                &vec![b'a'; MAX_PACKAGE_BYTES]
            ),
            Err(InlineRefusal::InlineLimit)
        );
        let largest = vec![b'a'; MAX_PAGE_BYTES];
        assert!(scaffold_inline_page_package(
            "a".repeat(64),
            "9999.9999.99999".to_owned(),
            &largest
        )
        .is_ok());
    }

    #[test]
    fn only_a_package_within_one_frame_travels_inline() {
        assert!(fits_inline(&starter()));
        let page = vec![b'a'; MAX_INLINE_BYTES];
        let large =
            scaffold_inline_page_package("report".to_owned(), "1.0.0".to_owned(), &page).unwrap();
        assert!(verify_inline_package(&large).is_ok());
        assert!(!fits_inline(&large));
    }

    #[test]
    fn verified_bytes_encode_back_to_the_same_package_and_digest() {
        let input = starter();
        let verified = verify_inline_package(&input).unwrap();
        assert_eq!(encode_inline_package(&verified), Ok(input.clone()));
        let digest = verified.digest();
        assert_eq!(digest.len(), 64);
        assert_eq!(digest, verify_inline_package(&input).unwrap().digest());
        let other = verify_inline_package(
            &scaffold_inline_package("sample-app".to_owned(), "2".to_owned(), None).unwrap(),
        )
        .unwrap();
        assert_ne!(
            other.digest(),
            digest,
            "another manifest is another package"
        );
    }

    #[test]
    fn exact_starter_is_deterministic_and_reuses_package_validation() {
        let input = starter();
        assert_eq!(input, starter());
        let checked = verify_inline(&input).unwrap();
        assert_eq!(
            checked.manifest().json(),
            STANDARD.decode(&input.manifest_base64).unwrap()
        );
        for asset in &input.assets {
            assert_eq!(
                checked.asset(&asset.path).unwrap(),
                STANDARD.decode(&asset.bytes_base64).unwrap()
            );
        }
        assert_eq!(checked.manifest().icon(), Some("icon.png"));
        assert!(checked.asset("icon.png").unwrap().starts_with(b"\x89PNG"));
        assert!(checked.manifest().requested_capabilities().is_empty());
        assert_eq!(
            validate_inline_package(&input),
            Ok(ValidationReceipt {
                app_id: "sample-app".to_owned(),
                package_version: "preview + 1".to_owned(),
                entrypoint: "index.html".to_owned(),
                asset_count: 2,
            })
        );

        assert_eq!(
            scaffold_inline_package("nessa".to_owned(), "preview".to_owned(), None),
            Err(InlineRefusal::ManifestInvalid)
        );
        assert_eq!(
            scaffold_inline_package("sample-app".to_owned(), " ".to_owned(), None),
            Err(InlineRefusal::ManifestInvalid)
        );
    }

    #[test]
    fn preserves_original_manifest_and_classifies_asset_failures() {
        let mut input = starter();
        let asset = STANDARD.decode(&input.assets[0].bytes_base64).unwrap();
        let mut json = STANDARD.decode(&input.manifest_base64).unwrap();
        json.push(b'\n');
        input.manifest_base64 = STANDARD.encode(&json);
        assert_eq!(verify_inline(&input).unwrap().manifest().json(), json);
        input.assets[0].bytes_base64 = STANDARD.encode(vec![0; asset.len()]);
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::AssetDigest)
        );
        input.assets[0].bytes_base64.clear();
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::AssetLength)
        );
        input.assets[0].path = "other.html".to_owned();
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::AssetInventory)
        );
        input.assets.clear();
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::AssetInventory)
        );
    }

    #[test]
    fn refuses_duplicate_labels_before_collecting_assets() {
        let mut input = starter();
        input.assets.push(InlineAsset {
            path: "index.html".to_owned(),
            bytes_base64: String::new(),
        });
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::AssetInventory)
        );
    }

    #[test]
    fn bounds_aggregate_decoded_bytes_and_number_of_assets() {
        let mut input = starter();
        input.manifest_base64 = STANDARD.encode(vec![0; MAX_PACKAGE_BYTES]);
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::InlineLimit)
        );
        input.manifest_base64.clear();
        input.assets = (0..=MAX_PACKAGE_ASSETS)
            .map(|index| InlineAsset {
                path: format!("{index}.html"),
                bytes_base64: String::new(),
            })
            .collect();
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::InlineLimit)
        );
        assert_eq!(
            scaffold_inline_package("sample-app".to_owned(), "v".repeat(MAX_PACKAGE_BYTES), None,),
            Err(InlineRefusal::InlineLimit)
        );
    }

    #[test]
    fn distinguishes_noncanonical_encoding_from_bad_manifest() {
        let mut input = starter();
        for encoded in ["Zh==", "Zg", "Zg=_"] {
            input.manifest_base64 = encoded.to_owned();
            assert_eq!(
                validate_inline_package(&input),
                Err(InlineRefusal::InvalidEncoding)
            );
        }
        input.manifest_base64 = STANDARD.encode(b"not a manifest");
        assert_eq!(
            validate_inline_package(&input),
            Err(InlineRefusal::ManifestInvalid)
        );
    }
}
