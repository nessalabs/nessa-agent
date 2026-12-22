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
pub struct Wanted {
    pub account_key_version: u32,
    pub server_access: bool,
    pub new_key_for_new_account_key: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockAgain<'a, Artifact> {
    pub newest: KeyVersionLock,
    pub older: &'a [KeyVersionLock],
    pub copies: &'a [CopyLock<Artifact>],
    pub wanted: Wanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockAgainStep<Artifact> {
    MakeKeyVersion,
    SignKeyAgain,
    SealCopyAgain(Artifact),
    SignCopyAgain(Artifact),
    RemoveKeyVersion(u32),
    AddServers,
}

#[must_use]
pub fn next_lock_again_step<Artifact: Clone>(
    LockAgain {
        newest,
        older,
        copies,
        wanted,
    }: LockAgain<'_, Artifact>,
) -> Option<LockAgainStep<Artifact>> {
    let old_lock = newest.account_key_version != wanted.account_key_version;
    if (newest.has_servers && !wanted.server_access)
        || (old_lock && wanted.new_key_for_new_account_key)
    {
        return Some(LockAgainStep::MakeKeyVersion);
    }
    if old_lock {
        return Some(LockAgainStep::SignKeyAgain);
    }
    if let Some(copy) = copies.iter().find(|one| one.key_version != newest.version) {
        return Some(LockAgainStep::SealCopyAgain(copy.artifact.clone()));
    }
    if let Some(copy) = copies
        .iter()
        .find(|one| one.account_key_version != wanted.account_key_version)
    {
        return Some(LockAgainStep::SignCopyAgain(copy.artifact.clone()));
    }
    if let Some(one) = older.first() {
        return Some(LockAgainStep::RemoveKeyVersion(one.version));
    }
    (wanted.server_access && !newest.has_servers).then_some(LockAgainStep::AddServers)
}
