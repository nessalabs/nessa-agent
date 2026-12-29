use std::cmp::Ordering;

pub const MAX_BLOCKED_VERSIONS: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Platform {
    Macos,
    Linux,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformPaths {
    pub macos: Vec<String>,
    pub linux: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformText {
    pub macos: String,
    pub linux: String,
}

impl PlatformText {
    pub fn on(&self, platform: Platform) -> &str {
        match platform {
            Platform::Macos => &self.macos,
            Platform::Linux => &self.linux,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Display {
    pub install_command: PlatformText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfUpdate {
    pub arguments: Vec<String>,
    pub takes_version: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct SemverCore {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    pub prerelease: Option<u32>,
}

impl SemverCore {
    pub const fn release(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            prerelease: None,
        }
    }

    pub const fn prerelease(major: u32, minor: u32, patch: u32, pre: u32) -> Self {
        Self {
            major,
            minor,
            patch,
            prerelease: Some(pre),
        }
    }
}

impl Ord for SemverCore {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (self.prerelease, other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(&b),
            })
    }
}

impl PartialOrd for SemverCore {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BandAdapterCore<V> {
    Bundled(V),
    Direct,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BandCore<V> {
    pub adapter: BandAdapterCore<V>,
    pub min_cli_version: V,
    pub max_tested_cli_version: V,
    pub enforce_max_tested: bool,
    pub blocked_cli_versions: Vec<V>,
}

impl<V: Ord> BandCore<V> {
    pub fn evaluate(&self, version: &V) -> BandFit {
        evaluate_band(
            &self.min_cli_version,
            &self.max_tested_cli_version,
            self.enforce_max_tested,
            &self.blocked_cli_versions,
            version,
        )
    }

    pub fn update_target(&self, takes_version: bool, version: &V) -> UpdateTarget<'_, V> {
        update_target(
            &self.max_tested_cli_version,
            self.enforce_max_tested,
            &self.blocked_cli_versions,
            takes_version,
            version,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeTighteningCore<V> {
    pub min_cli_version: Option<V>,
    pub blocked_cli_versions: Vec<V>,
}

impl<V> Default for RuntimeTighteningCore<V> {
    fn default() -> Self {
        Self {
            min_cli_version: None,
            blocked_cli_versions: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandFit {
    InBand,
    AboveTested,
    Below,
    Blocked,
    AboveEnforced,
}

impl BandFit {
    pub const fn allows(self) -> bool {
        matches!(self, Self::InBand | Self::AboveTested)
    }
}

pub fn evaluate_band<V: Ord>(
    min_cli_version: &V,
    max_tested_cli_version: &V,
    enforce_max_tested: bool,
    blocked_cli_versions: &[V],
    version: &V,
) -> BandFit {
    if blocked_cli_versions.contains(version) {
        BandFit::Blocked
    } else if version < min_cli_version {
        BandFit::Below
    } else if version > max_tested_cli_version {
        if enforce_max_tested {
            BandFit::AboveEnforced
        } else {
            BandFit::AboveTested
        }
    } else {
        BandFit::InBand
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateTarget<'a, V> {
    Latest,
    Exactly(&'a V),
    Nothing,
}

pub fn update_target<'a, V: Ord>(
    max_tested_cli_version: &'a V,
    enforce_max_tested: bool,
    blocked_cli_versions: &[V],
    takes_version: bool,
    version: &V,
) -> UpdateTarget<'a, V> {
    if !enforce_max_tested {
        UpdateTarget::Latest
    } else if takes_version
        && version < max_tested_cli_version
        && !blocked_cli_versions.contains(max_tested_cli_version)
    {
        UpdateTarget::Exactly(max_tested_cli_version)
    } else {
        UpdateTarget::Nothing
    }
}

pub fn validate_band_bounds<V: Ord>(
    min_cli_version: &V,
    max_tested_cli_version: &V,
    blocked_len: usize,
) -> bool {
    min_cli_version <= max_tested_cli_version && blocked_len <= MAX_BLOCKED_VERSIONS
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandTightenError {
    MinExceedsMaxTested,
    TooManyBlockedVersions,
}

pub fn tighten_min_version<V: Ord + Clone>(
    current_min: &V,
    max_tested: &V,
    enforce_max_tested: bool,
    tightening_min: Option<&V>,
) -> Result<V, BandTightenError> {
    let next_min = match tightening_min {
        Some(minimum) if minimum > current_min => minimum.clone(),
        _ => current_min.clone(),
    };
    if enforce_max_tested && &next_min > max_tested {
        return Err(BandTightenError::MinExceedsMaxTested);
    }
    Ok(next_min)
}

pub fn tighten_band<V: Ord + Clone>(
    band: &mut BandCore<V>,
    tightening: &RuntimeTighteningCore<V>,
) -> Result<(), BandTightenError> {
    let next_min = tighten_min_version(
        &band.min_cli_version,
        &band.max_tested_cli_version,
        band.enforce_max_tested,
        tightening.min_cli_version.as_ref(),
    )?;
    band.min_cli_version = next_min;
    for blocked in &tightening.blocked_cli_versions {
        if !band.blocked_cli_versions.contains(blocked) {
            band.blocked_cli_versions.push(blocked.clone());
        }
    }
    if band.blocked_cli_versions.len() > MAX_BLOCKED_VERSIONS {
        return Err(BandTightenError::TooManyBlockedVersions);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_release_outranks_prerelease() {
        let pre = SemverCore::prerelease(1, 2, 3, 99);
        let rel = SemverCore::release(1, 2, 3);
        let next = SemverCore::prerelease(1, 2, 4, 0);
        assert!(pre < rel);
        assert!(rel < next);
        assert!(pre < next);
    }

    #[test]
    fn evaluate_band_classifies_all_regions() {
        let min = SemverCore::release(1, 0, 0);
        let mid = SemverCore::release(1, 5, 0);
        let blocked = SemverCore::release(1, 2, 0);
        let max = SemverCore::release(2, 0, 0);
        let above = SemverCore::release(2, 1, 0);
        let below = SemverCore::release(0, 9, 0);

        assert_eq!(
            evaluate_band(&min, &max, false, &[blocked], &blocked),
            BandFit::Blocked
        );
        assert_eq!(
            evaluate_band(&min, &max, false, &[blocked], &below),
            BandFit::Below
        );
        assert_eq!(
            evaluate_band(&min, &max, false, &[blocked], &mid),
            BandFit::InBand
        );
        assert_eq!(
            evaluate_band(&min, &max, false, &[blocked], &above),
            BandFit::AboveTested
        );
        assert_eq!(
            evaluate_band(&min, &max, true, &[blocked], &above),
            BandFit::AboveEnforced
        );
    }

    #[test]
    fn update_target_never_leaves_an_enforced_band() {
        let old = SemverCore::release(1, 0, 0);
        let max = SemverCore::release(2, 0, 0);
        let above = SemverCore::release(2, 1, 0);
        let target = |enforce, blocked: &[SemverCore], takes_version, version: &SemverCore| {
            match update_target(&max, enforce, blocked, takes_version, version) {
                UpdateTarget::Latest => Some(None),
                UpdateTarget::Exactly(version) => Some(Some(*version)),
                UpdateTarget::Nothing => None,
            }
        };
        assert_eq!(target(false, &[], false, &above), Some(None));
        assert_eq!(target(true, &[], true, &old), Some(Some(max)));
        assert_eq!(target(true, &[], true, &max), None);
        assert_eq!(target(true, &[], true, &above), None);
        assert_eq!(target(true, &[], false, &old), None);
        assert_eq!(target(true, &[max], true, &old), None);
    }

    #[test]
    fn tighten_band_raises_min_and_deduplicates_blocked() {
        let mut band = BandCore {
            adapter: BandAdapterCore::Direct,
            min_cli_version: SemverCore::release(1, 0, 0),
            max_tested_cli_version: SemverCore::release(2, 0, 0),
            enforce_max_tested: true,
            blocked_cli_versions: vec![SemverCore::release(1, 1, 0)],
        };
        let tightening = RuntimeTighteningCore {
            min_cli_version: Some(SemverCore::release(1, 5, 0)),
            blocked_cli_versions: vec![SemverCore::release(1, 1, 0), SemverCore::release(1, 6, 0)],
        };
        assert_eq!(tighten_band(&mut band, &tightening), Ok(()));
        assert_eq!(band.min_cli_version, SemverCore::release(1, 5, 0));
        assert_eq!(band.blocked_cli_versions.len(), 2);

        let too_high = RuntimeTighteningCore {
            min_cli_version: Some(SemverCore::release(2, 1, 0)),
            blocked_cli_versions: vec![],
        };
        assert_eq!(
            tighten_band(&mut band, &too_high),
            Err(BandTightenError::MinExceedsMaxTested)
        );
    }
}
