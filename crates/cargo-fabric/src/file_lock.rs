//! Locks for cache transactions and artifact publication. The lock file is
//! stable across atomic replacements of the data it protects.
use std::{
    fs::{File, TryLockError},
    io,
    path::Path,
};

#[must_use = "keep the guard alive until the transaction completes"]
pub(crate) struct FileLock(File);

impl FileLock {
    pub(crate) fn acquire(path: &Path) -> io::Result<Self> {
        let file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        file.lock()?;
        Ok(Self(file))
    }

    /// Synchronize with an existing writer without mutating a read-only
    /// artifact directory or creating a lock for an imported snapshot.
    pub(crate) fn shared_existing(path: &Path) -> io::Result<Option<Self>> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        file.lock_shared()?;
        Ok(Some(Self(file)))
    }

    /// Cleanup must skip active work, without creating missing lock files.
    pub(crate) fn try_existing(path: &Path) -> Result<Self, TryLockError> {
        let file = File::options()
            .write(true)
            .open(path)
            .map_err(TryLockError::Error)?;
        file.try_lock()?;
        Ok(Self(file))
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // A concurrent fork may still hold a duplicate until exec. Closing
        // only our descriptor would leave the lock held during that interval.
        // If unlocking fails, closing the last descriptor still releases it.
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inherited_descriptor_cannot_delay_the_next_transaction() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("lock");
        let first = FileLock::acquire(&path)?;
        // Model the descriptor a child retains between fork and exec, without
        // racing an actual child or introducing timing sleeps into the test.
        let inherited = first.0.try_clone()?;
        assert!(matches!(
            FileLock::try_existing(&path),
            Err(TryLockError::WouldBlock)
        ));
        drop(first);
        let second = FileLock::try_existing(&path)?;
        drop(inherited);
        assert!(matches!(
            FileLock::try_existing(&path),
            Err(TryLockError::WouldBlock)
        ));
        drop(second);
        let _third = FileLock::try_existing(&path)?;
        Ok(())
    }

    #[test]
    fn a_probe_never_creates_a_missing_lock() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let path = root.path().join("lock");
        assert!(matches!(FileLock::try_existing(&path),
            Err(TryLockError::Error(error)) if error.kind() == io::ErrorKind::NotFound));
        assert!(!path.exists());
        Ok(())
    }
}
