use crate::is_skipped;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyVersionLock {
    pub version: u32,
    pub has_servers: bool,
    pub account_key_version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CopyLock<Artifact> {
    pub artifact: Artifact,
    pub key_version: u32,
    pub account_key_version: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted<'a> {
    pub account_key_version: u32,
    pub earlier_account_keys: &'a [u32],
    pub unread_account_keys: &'a [u32],
    pub server_access: bool,
    pub new_key_for_new_account_key: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockAgain<'a, Artifact> {
    pub newest: KeyVersionLock,
    pub older: &'a [KeyVersionLock],
    pub copies: &'a [CopyLock<Artifact>],
    pub wanted: Wanted<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockAgainStep<Artifact> {
    MakeKeyVersion,
    SignKeyAgain,
    SealCopyAgain(Artifact),
    SignCopyAgain(Artifact),
    RemoveKeyVersion(u32),
    AddServers,
    UploadCopyAgain(Artifact),
}

impl Wanted<'_> {
    fn skips(&self, account_key_version: u32) -> bool {
        is_skipped(
            account_key_version,
            self.account_key_version,
            self.earlier_account_keys,
        )
    }

    fn opens(&self, account_key_version: u32) -> bool {
        !self.skips(account_key_version) && !self.unread_account_keys.contains(&account_key_version)
    }
}

impl<Artifact> LockAgain<'_, Artifact> {
    fn reaches(&self, copy: &CopyLock<Artifact>) -> bool {
        let is_lost = |one: &KeyVersionLock| {
            one.version == copy.key_version && !self.wanted.opens(one.account_key_version)
        };
        !self.wanted.skips(copy.account_key_version) && !self.older.iter().any(is_lost)
    }
}

pub fn copies_out_of_reach<'a, Artifact>(
    locked: &'a LockAgain<'_, Artifact>,
) -> impl Iterator<Item = &'a CopyLock<Artifact>> {
    let copies = locked.copies.iter();
    copies.filter(|copy| !locked.reaches(copy))
}

#[must_use]
pub fn next_lock_again_step<Artifact: Clone>(
    locked: &LockAgain<'_, Artifact>,
) -> Option<LockAgainStep<Artifact>> {
    let LockAgain {
        newest,
        older,
        copies,
        wanted,
    } = *locked;
    let old_lock = newest.account_key_version != wanted.account_key_version;
    if wanted.skips(newest.account_key_version)
        || (newest.has_servers && !wanted.server_access)
        || (old_lock && wanted.new_key_for_new_account_key)
    {
        return Some(LockAgainStep::MakeKeyVersion);
    }
    if old_lock {
        return Some(LockAgainStep::SignKeyAgain);
    }
    let opens = |copy: &&CopyLock<Artifact>| locked.reaches(copy);
    let mut readable = copies.iter().filter(opens);
    if let Some(copy) = readable.find(|one| one.key_version != newest.version) {
        return Some(LockAgainStep::SealCopyAgain(copy.artifact.clone()));
    }
    let mut readable = copies.iter().filter(opens);
    if let Some(copy) = readable.find(|one| one.account_key_version != wanted.account_key_version) {
        return Some(LockAgainStep::SignCopyAgain(copy.artifact.clone()));
    }
    let is_needed = |one: &&KeyVersionLock| {
        copies_out_of_reach(locked).any(|copy| copy.key_version == one.version)
    };
    if let Some(one) = older.iter().find(|one| !is_needed(one)) {
        return Some(LockAgainStep::RemoveKeyVersion(one.version));
    }
    if wanted.server_access && !newest.has_servers {
        return Some(LockAgainStep::AddServers);
    }
    copies_out_of_reach(locked)
        .next()
        .map(|copy| LockAgainStep::UploadCopyAgain(copy.artifact.clone()))
}
