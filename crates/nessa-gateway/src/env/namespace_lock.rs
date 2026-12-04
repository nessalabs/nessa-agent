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
    _file: File,
    path: PathBuf,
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
            Ok(()) => Ok(Self { _file: file, path }),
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

/// The deployment lease of a gateway on one machine (ADR 1705): the namespace
/// lock is the lease, so it is always this process's once taken. Each take
/// is a new epoch, kept in `deployment.epoch` beside the lock, so the record
/// store's fence goes up on every start, exactly as a shared deployment's does.
pub struct LocalLease {
    lock: NamespaceLock,
    epoch_file: PathBuf,
    granted: std::sync::Mutex<Option<nessa_deployment::Epoch>>,
}

/// How long a local grant is trusted between keep-alives. Nothing else can
/// take a held namespace lock, so a keep-alive only re-reads memory.
const LOCAL_LEASE_TTL: std::time::Duration = std::time::Duration::from_secs(3600);

impl LocalLease {
    pub fn acquire(
        namespace: &Path,
        missing: MissingNamespace,
    ) -> Result<Self, NamespaceLockError> {
        let lock = NamespaceLock::acquire(namespace, missing)?;
        Ok(Self {
            lock,
            epoch_file: namespace.join("deployment.epoch"),
            granted: std::sync::Mutex::new(None),
        })
    }

    pub fn path(&self) -> &Path {
        self.lock.path()
    }

    /// Make the next grant come after `fence`, the epoch a store on this
    /// machine already holds (a restored record image keeps the epoch of the
    /// gateway it came from). The counter is the one place the local epoch is
    /// kept, so it is moved, durably, before any grant is made from it.
    pub fn raise_floor(&self, fence: u64) -> std::io::Result<()> {
        if self.stored_epoch()? < fence {
            self.store_epoch(fence)?;
        }
        Ok(())
    }

    fn stored_epoch(&self) -> std::io::Result<u64> {
        match std::fs::read_to_string(&self.epoch_file) {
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

    /// Write the epoch durably before it is used: a crash after this leaves
    /// a skipped epoch, never a reused one.
    fn store_epoch(&self, epoch: u64) -> std::io::Result<()> {
        let staged = self.epoch_file.with_extension("epoch.next");
        {
            use std::io::Write;
            let mut file = File::create(&staged)?;
            file.write_all(epoch.to_string().as_bytes())?;
            file.sync_all()?;
        }
        std::fs::rename(&staged, &self.epoch_file)?;
        if let Some(parent) = self.epoch_file.parent() {
            #[cfg(unix)]
            File::open(parent)?.sync_all()?;
            #[cfg(not(unix))]
            let _ = parent;
        }
        Ok(())
    }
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
        // One process per namespace, so its start is the next epoch's.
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
        self.store_epoch(next).map_err(lease_io)?;
        *granted = Some(epoch);
        Ok(Some(nessa_deployment::application::LeaseGrant {
            replica: replica.clone(),
            epoch,
            ttl: LOCAL_LEASE_TTL,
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
            nessa_deployment::application::Held::Lost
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
            let lease = LocalLease::acquire(&namespace, MissingNamespace::Create).unwrap();
            assert!(matches!(
                LocalLease::acquire(&namespace, MissingNamespace::Create),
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
