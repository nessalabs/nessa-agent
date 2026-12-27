use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum NamespaceLockError {
    InUse(PathBuf),
    Missing(PathBuf),
    Io(PathBuf, std::io::Error),
}

impl std::fmt::Display for NamespaceLockError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InUse(path) => write!(
                formatter,
                "namespace_in_use: another gateway or nessa service step holds {}",
                path.display()
            ),
            Self::Missing(path) => write!(formatter, "namespace {} does not exist", path.display()),
            Self::Io(path, error) => write!(formatter, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for NamespaceLockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingNamespace {
    Create,
    Refuse,
}

#[derive(Debug)]
pub struct NamespaceLock {
    file: File,
    path: PathBuf,
}

impl Drop for NamespaceLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

impl NamespaceLock {
    pub fn acquire(
        namespace: &Path,
        missing: MissingNamespace,
    ) -> Result<Self, NamespaceLockError> {
        if !namespace.is_dir() {
            match missing {
                MissingNamespace::Refuse => {
                    return Err(NamespaceLockError::Missing(namespace.to_path_buf()))
                }
                MissingNamespace::Create => private_directory(namespace)
                    .map_err(|error| NamespaceLockError::Io(namespace.to_path_buf(), error))?,
            }
        }
        let path = super::paths::gateway_lock(namespace);
        let file = open_lock(&path).map_err(|error| NamespaceLockError::Io(path.clone(), error))?;
        match file.try_lock_exclusive() {
            Ok(()) => Ok(Self { file, path }),
            Err(error) if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(NamespaceLockError::InUse(path))
            }
            Err(error) => Err(NamespaceLockError::Io(path, error)),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub struct LocalLease {
    lock: NamespaceLock,
    epoch_file: PathBuf,
    incarnation_file: PathBuf,
    granted: std::sync::Mutex<Option<nessa_deployment::Epoch>>,
    ttl: std::time::Duration,
}

pub(super) const DEFAULT_LOCAL_LEASE_TTL: std::time::Duration =
    std::time::Duration::from_secs(3600);

impl LocalLease {
    pub fn acquire(
        namespace: &Path,
        missing: MissingNamespace,
        ttl: std::time::Duration,
    ) -> Result<Self, NamespaceLockError> {
        let lock = NamespaceLock::acquire(namespace, missing)?;
        Ok(Self {
            lock,
            epoch_file: epoch_file(namespace),
            incarnation_file: incarnation_file(namespace),
            granted: std::sync::Mutex::new(None),
            ttl,
        })
    }

    pub fn path(&self) -> &Path {
        self.lock.path()
    }

    pub fn raise_floor(&self, fence: u64) -> std::io::Result<()> {
        if self.stored_epoch()? < fence {
            self.store_epoch(fence)?;
        }
        Ok(())
    }

    fn stored_epoch(&self) -> std::io::Result<u64> {
        read_epoch(&self.epoch_file)
    }

    fn store_epoch(&self, epoch: u64) -> std::io::Result<()> {
        replace_file(&self.epoch_file, epoch.to_string().as_bytes())
    }

    fn store_incarnation(&self) -> std::io::Result<nessa_deployment::StoreIncarnation> {
        match read_incarnation(&self.incarnation_file)? {
            Some(kept) => Ok(kept),
            None => {
                let fresh = nessa_deployment::infrastructure::fresh_incarnation()?;
                replace_file(&self.incarnation_file, fresh.to_string().as_bytes())?;
                Ok(fresh)
            }
        }
    }
}

fn read_epoch(path: &Path) -> std::io::Result<u64> {
    match std::fs::read_to_string(path) {
        Ok(text) => text.trim().parse().map_err(|_| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "deployment.epoch is not a number",
            )
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error),
    }
}

fn read_incarnation(path: &Path) -> std::io::Result<Option<nessa_deployment::StoreIncarnation>> {
    match std::fs::read_to_string(path) {
        Ok(text) => nessa_deployment::StoreIncarnation::parse(text.trim())
            .map(Some)
            .map_err(|error| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, error.to_string())
            }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn epoch_file(namespace: &Path) -> PathBuf {
    namespace.join("deployment.epoch")
}

pub fn read_local_term(namespace: &Path) -> std::io::Result<Option<nessa_deployment::LeaseTerm>> {
    let epoch = read_epoch(&epoch_file(namespace))?;
    let Some(store) = read_incarnation(&incarnation_file(namespace))? else {
        return Ok(None);
    };
    Ok(nessa_deployment::Epoch::new(epoch)
        .ok()
        .map(|epoch| nessa_deployment::LeaseTerm { store, epoch }))
}

pub fn incarnation_file(namespace: &Path) -> PathBuf {
    namespace.join("deployment.incarnation")
}

pub fn write_fresh_incarnation(
    namespace: &Path,
) -> std::io::Result<nessa_deployment::StoreIncarnation> {
    let fresh = nessa_deployment::infrastructure::fresh_incarnation()?;
    replace_file(&incarnation_file(namespace), fresh.to_string().as_bytes())?;
    Ok(fresh)
}

pub fn forget_incarnation(namespace: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(incarnation_file(namespace)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => sync_directory(namespace),
    }
}

fn sync_directory(directory: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    File::open(directory)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = directory;
    Ok(())
}

fn replace_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut staged = path.as_os_str().to_owned();
    staged.push(".next");
    let staged = PathBuf::from(staged);
    {
        use std::io::Write;
        let mut file = File::create(&staged)?;
        file.write_all(contents)?;
        file.sync_all()?;
    }
    std::fs::rename(&staged, path)?;
    path.parent().map_or(Ok(()), sync_directory)
}

fn lease_io(error: std::io::Error) -> nessa_deployment::application::LeaseError {
    nessa_deployment::application::LeaseError::Unavailable(error.to_string())
}

#[async_trait::async_trait]
impl nessa_deployment::application::DeploymentLease for LocalLease {
    async fn join(
        &self,
        slot: &nessa_deployment::SlotId,
    ) -> Result<nessa_deployment::ReplicaId, nessa_deployment::application::LeaseError> {
        let next = self.stored_epoch().map_err(lease_io)? + 1;
        let incarnation = nessa_deployment::Incarnation::new(next).map_err(|error| {
            nessa_deployment::application::LeaseError::Corrupt(error.to_string())
        })?;
        Ok(nessa_deployment::ReplicaId::new(slot.clone(), incarnation))
    }

    async fn acquire(
        &self,
        replica: &nessa_deployment::ReplicaId,
    ) -> Result<
        Option<nessa_deployment::application::LeaseGrant>,
        nessa_deployment::application::LeaseError,
    > {
        let mut granted = self.granted.lock().unwrap_or_else(|p| p.into_inner());
        if granted.is_some() {
            return Ok(None);
        }
        let next = self.stored_epoch().map_err(lease_io)? + 1;
        let epoch = nessa_deployment::Epoch::new(next).map_err(|error| {
            nessa_deployment::application::LeaseError::Corrupt(error.to_string())
        })?;
        let store = self.store_incarnation().map_err(lease_io)?;
        self.store_epoch(next).map_err(lease_io)?;
        *granted = Some(epoch);
        Ok(Some(nessa_deployment::application::LeaseGrant {
            replica: replica.clone(),
            epoch,
            ttl: self.ttl,
            store,
        }))
    }

    async fn keep_alive(
        &self,
        grant: &nessa_deployment::application::LeaseGrant,
    ) -> Result<nessa_deployment::application::Held, nessa_deployment::application::LeaseError>
    {
        let granted = *self.granted.lock().unwrap_or_else(|p| p.into_inner());
        Ok(if granted == Some(grant.epoch) {
            nessa_deployment::application::Held::Yours
        } else {
            nessa_deployment::application::Held::Lost { holder: None }
        })
    }

    async fn release(
        &self,
        grant: &nessa_deployment::application::LeaseGrant,
    ) -> Result<(), nessa_deployment::application::LeaseError> {
        let mut granted = self.granted.lock().unwrap_or_else(|p| p.into_inner());
        if *granted == Some(grant.epoch) {
            *granted = None;
        }
        Ok(())
    }
}

fn open_lock(path: &Path) -> std::io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn private_directory(path: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_holder_is_refused_until_the_first_lets_go() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let first = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Create),
            Err(NamespaceLockError::InUse(_))
        ));
        drop(first);
        NamespaceLock::acquire(&namespace, MissingNamespace::Refuse).unwrap();
    }

    #[tokio::test]
    async fn the_local_lease_is_a_new_epoch_on_every_start() {
        use nessa_deployment::application::{DeploymentLease, Held};
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let slot = nessa_deployment::SlotId::new("local").unwrap();
        let mut epochs = Vec::new();
        for _ in 0..3 {
            let lease = LocalLease::acquire(
                &namespace,
                MissingNamespace::Create,
                DEFAULT_LOCAL_LEASE_TTL,
            )
            .unwrap();
            assert!(matches!(
                LocalLease::acquire(
                    &namespace,
                    MissingNamespace::Create,
                    DEFAULT_LOCAL_LEASE_TTL
                ),
                Err(NamespaceLockError::InUse(_))
            ));
            let replica = lease.join(&slot).await.unwrap();
            let grant = lease.acquire(&replica).await.unwrap().unwrap();
            assert!(lease.acquire(&replica).await.unwrap().is_none());
            assert_eq!(lease.keep_alive(&grant).await.unwrap(), Held::Yours);
            epochs.push(grant.epoch.get());
        }
        assert_eq!(epochs, [1, 2, 3]);
    }

    #[tokio::test]
    async fn the_store_incarnation_is_made_once_and_changed_only_by_a_restore() {
        use nessa_deployment::application::DeploymentLease;
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let slot = nessa_deployment::SlotId::new("local").unwrap();
        let start = || async {
            let lease = LocalLease::acquire(
                &namespace,
                MissingNamespace::Create,
                DEFAULT_LOCAL_LEASE_TTL,
            )
            .unwrap();
            let replica = lease.join(&slot).await.unwrap();
            lease.acquire(&replica).await.unwrap().unwrap()
        };
        assert!(!incarnation_file(&namespace).exists());
        assert_eq!(read_local_term(&namespace).unwrap(), None);
        let first = start().await;
        assert_eq!(read_local_term(&namespace).unwrap(), Some(first.term()));
        let text = std::fs::read_to_string(incarnation_file(&namespace)).unwrap();
        assert_eq!(text, first.store.to_string());
        let second = start().await;
        assert_eq!(second.store, first.store);
        assert!(second.epoch > first.epoch);

        let restored = write_fresh_incarnation(&namespace).unwrap();
        assert_ne!(restored, first.store);
        let third = start().await;
        assert_eq!(third.term().store, restored);
        assert_eq!(read_local_term(&namespace).unwrap(), Some(third.term()));
        assert!(third.epoch > second.epoch);
    }

    #[tokio::test]
    async fn an_unreadable_store_incarnation_refuses_the_lease() {
        use nessa_deployment::application::{DeploymentLease, LeaseError};
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        std::fs::create_dir_all(&namespace).unwrap();
        std::fs::write(incarnation_file(&namespace), "not-a-uuid").unwrap();
        let lease = LocalLease::acquire(
            &namespace,
            MissingNamespace::Refuse,
            DEFAULT_LOCAL_LEASE_TTL,
        )
        .unwrap();
        let replica = lease
            .join(&nessa_deployment::SlotId::new("local").unwrap())
            .await
            .unwrap();
        assert!(matches!(
            lease.acquire(&replica).await,
            Err(LeaseError::Unavailable(_))
        ));
        assert_eq!(
            std::fs::read_to_string(incarnation_file(&namespace)).unwrap(),
            "not-a-uuid"
        );
    }

    #[test]
    fn a_missing_namespace_is_refused_when_the_caller_may_not_make_it() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("absent");
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Refuse),
            Err(NamespaceLockError::Missing(_))
        ));
        assert!(!namespace.exists());
    }

    #[cfg(unix)]
    #[test]
    fn the_lock_follows_the_directory_when_it_is_renamed() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let held = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        std::fs::rename(&namespace, root.path().join("aside")).unwrap();
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Refuse),
            Err(NamespaceLockError::Missing(_))
        ));
        drop(held);
    }

    #[cfg(unix)]
    #[test]
    fn dropping_the_lock_releases_it_even_with_a_cloned_descriptor() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let held = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        let inherited = held.file.try_clone().unwrap();
        assert!(matches!(
            NamespaceLock::acquire(&namespace, MissingNamespace::Refuse),
            Err(NamespaceLockError::InUse(_))
        ));
        drop(held);
        assert!(NamespaceLock::acquire(&namespace, MissingNamespace::Refuse).is_ok());
        drop(inherited);
    }

    #[cfg(windows)]
    #[test]
    fn a_held_namespace_cannot_be_renamed_away() {
        let root = tempfile::tempdir().unwrap();
        let namespace = root.path().join("ns");
        let held = NamespaceLock::acquire(&namespace, MissingNamespace::Create).unwrap();
        assert!(std::fs::rename(&namespace, root.path().join("aside")).is_err());
        assert!(namespace.is_dir());
        drop(held);
    }
}
