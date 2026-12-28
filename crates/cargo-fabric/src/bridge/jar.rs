//! A prior JAR must match the destination receipt's checksum. Even after
//! javac reruns, reuse only members matching the newly assembled bytes.
//! Nested mods stay stored. Deterministic ordering puts the manifest first.
use super::manifest;
use crate::tools::{digest, file_hash};
use anyhow::{Context, Result, ensure};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    fs,
    io::{Cursor, Read, Seek, Write},
    path::Path,
};
use tempfile::NamedTempFile;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) type Files<'a> = BTreeMap<String, Cow<'a, [u8]>>;

pub(super) struct Verified {
    pub archive: ZipArchive<Cursor<Vec<u8>>>,
    hash: String,
}

impl Verified {
    pub fn load(path: &Path, expected: &str) -> Result<Self> {
        Self::from_bytes(fs::read(path)?, expected)
    }

    pub fn from_bytes(bytes: Vec<u8>, expected: &str) -> Result<Self> {
        let hash = digest(&bytes);
        ensure!(hash == expected, "JAR checksum changed");
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        archive.validate_header_consistency()?;
        Ok(Self { archive, hash })
    }
}

fn entries<'a>(
    headers: &'a [u8],
    files: &'a Files<'_>,
) -> impl Iterator<Item = (&'a str, &'a [u8], CompressionMethod)> {
    std::iter::once((manifest::PATH, headers, CompressionMethod::Deflated)).chain(files.iter().map(
        |(name, data)| {
            let method = if name.starts_with("META-INF/jars/") {
                CompressionMethod::Stored
            } else {
                CompressionMethod::Deflated
            };
            (name.as_str(), data.as_ref(), method)
        },
    ))
}

/// Bound decompression to the requested inputs. Reading through the final
/// byte also lets the ZIP reader verify the CRC. Never extract to disk.
fn compare_entry<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    index: usize,
    (name, data, method): (&str, &[u8], CompressionMethod),
    buffer: &mut [u8],
) -> Result<()> {
    let mut file = archive.by_index(index)?;
    ensure!(
        file.name_raw() == name.as_bytes()
            && file.compression() == method
            && file.size() == data.len() as u64,
        "JAR entry changed: {name}"
    );
    for chunk in data.chunks(buffer.len()) {
        let dst = &mut buffer[..chunk.len()];
        file.read_exact(dst)?;
        ensure!(chunk == dst, "JAR data changed: {name}");
    }
    ensure!(file.read(&mut buffer[..1])? == 0, "trailing data in {name}");
    Ok(())
}

fn compare<R: Read + Seek>(
    archive: &mut ZipArchive<R>,
    headers: &[u8],
    files: &Files<'_>,
) -> Result<()> {
    ensure!(archive.len() == files.len() + 1, "JAR file count changed");
    let mut buffer = [0; 32 * 1024];
    for (index, entry) in entries(headers, files).enumerate() {
        compare_entry(archive, index, entry, &mut buffer)?;
    }
    Ok(())
}

// ZIP names are independent. Fabric mounts a directory tree, so a file
// cannot also be a parent, even if the directory record is implicit.
fn check_parents(path: &str, is_file: impl Fn(&str) -> bool) -> Result<()> {
    for (slash, _) in path.match_indices('/') {
        let parent = &path[..slash];
        ensure!(
            !is_file(parent),
            "JAR file {parent} is also a directory in {path}"
        );
    }
    Ok(())
}

pub(super) fn check_paths<R: Read + Seek>(archive: &ZipArchive<R>) -> Result<()> {
    for name in archive.file_names() {
        check_parents(&name?, |parent| archive.index_for_name(parent).is_some())?;
    }
    Ok(())
}

/// The caller holds the per-output lock until the matching binding receipt
/// has been published. No partial archive ever becomes a cache hit.
pub(super) fn stage(
    pending: &mut super::publication::Pending,
    output: &Path,
    headers: &[u8],
    files: &Files<'_>,
    mut previous: Option<Verified>,
) -> Result<String> {
    for (name, _, _) in entries(headers, files) {
        check_parents(name, |parent| {
            parent == manifest::PATH || files.contains_key(parent)
        })?;
    }
    // Only raw-copy members whose name, compression, length, bytes and CRC
    // were verified against this build. Removed files are never carried over.
    let mut reusable = BTreeMap::new();
    if let Some(old) = &mut previous {
        let mut buffer = [0; 32 * 1024];
        let mut unchanged = old.archive.len() == files.len() + 1;
        for (position, entry) in entries(headers, files).enumerate() {
            let name = entry.0;
            if let Some(index) = old.archive.index_for_name_raw(name.as_bytes())
                && compare_entry(&mut old.archive, index, entry, &mut buffer).is_ok()
            {
                reusable.insert(name, index);
                unchanged &= index == position;
            } else {
                unchanged = false;
            }
        }
        if unchanged {
            eprintln!("Reusing verified mod JAR");
            return Ok(old.hash.clone());
        }
    }
    let mut jar = NamedTempFile::new_in(output.parent().context("missing artifact directory")?)?;
    let mut zip = ZipWriter::new(jar.as_file_mut());
    let options = SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    for (name, data, method) in entries(headers, files) {
        if let (Some(old), Some(&index)) = (&mut previous, reusable.get(name)) {
            zip.raw_copy_file(old.archive.by_index_raw(index)?)?;
        } else {
            zip.start_file(name, options.compression_method(method))?;
            zip.write_all(data)?;
        }
    }
    zip.finish()?;
    let mut check = ZipArchive::new(jar.reopen()?)?;
    check.validate_header_consistency()?;
    compare(&mut check, headers, files)?;
    drop(check);
    if !reusable.is_empty() {
        eprintln!(
            "Reused {} verified JAR entries, encoded {}",
            reusable.len(),
            files.len() + 1 - reusable.len()
        );
    }
    let hash = file_hash(jar.path())?;
    // A verified prior JAR would already have returned above if unchanged.
    // Only a full compile needs to hash an existing destination again.
    if previous.is_some()
        || output.is_symlink()
        || !output.is_file()
        || !file_hash(output).is_ok_and(|old| old == hash)
    {
        pending.push_jar(output, jar);
    }
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};

    fn publish(
        path: &Path,
        headers: &[u8],
        files: &Files<'_>,
        previous: Option<Verified>,
    ) -> Result<String> {
        let mut pending = crate::bridge::publication::Pending::default();
        let hash = stage(&mut pending, path, headers, files, previous)?;
        pending.commit()?;
        Ok(hash)
    }

    #[test]
    fn file_directory_collisions_fail_in_either_order() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let output = directory.path().join("mod.jar");
        let headers = b"Manifest-Version: 1.0\r\n\r\n";
        for (file, child) in [
            (
                "resourcepacks/extra/pack.mcmeta",
                "resourcepacks/extra/pack.mcmeta/a",
            ),
            ("assets/mod", "assets/mod/items/key.json"),
            ("pack.mcmeta", "pack.mcmeta/"),
            ("META-INF", manifest::PATH),
        ] {
            let mut files = Files::new();
            files.insert(file.into(), Cow::Borrowed(b"file"));
            if child != manifest::PATH {
                files.insert(child.into(), Cow::Borrowed(b""));
            }
            let error = publish(&output, headers, &files, None).unwrap_err();
            let expected = format!("JAR file {file} is also a directory in {child}");
            assert_eq!(error.to_string(), expected);
            assert!(!output.try_exists()?);

            for order in [[file, child], [child, file]] {
                let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
                let options = SimpleFileOptions::default();
                for name in order {
                    if name.ends_with('/') {
                        writer.add_directory(name, options)?;
                    } else {
                        writer.start_file(name, options)?;
                    }
                }
                let archive = ZipArchive::new(writer.finish()?)?;
                assert_eq!(check_paths(&archive).unwrap_err().to_string(), expected);
            }
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn replacements_respect_private_jar_modes_without_following_links() -> Result<()> {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let directory = tempfile::tempdir()?;
        let output = directory.path().join("mod.jar");
        let mode =
            |path: &Path| -> Result<u32> { Ok(path.metadata()?.permissions().mode() & 0o7777) };
        let headers = b"Manifest-Version: 1.0\r\n\r\n";
        let mut files = Files::new();
        let hash = publish(&output, headers, &files, None)?;
        assert_eq!(mode(&output)?, 0o644);

        // A user can narrow permissions between the initial read and commit.
        let mut pending = crate::bridge::publication::Pending::default();
        files.insert("data".into(), Cow::Borrowed(b"first"));
        stage(
            &mut pending,
            &output,
            headers,
            &files,
            Some(Verified::load(&output, &hash)?),
        )?;
        fs::set_permissions(&output, fs::Permissions::from_mode(0o600))?;
        pending.commit()?;
        assert_eq!(mode(&output)?, 0o600);

        fs::set_permissions(&output, fs::Permissions::from_mode(0o640))?;
        files.insert("data".into(), Cow::Borrowed(b"second"));
        publish(&output, headers, &files, None)?;
        assert_eq!(mode(&output)?, 0o640);

        let target = directory.path().join("other.jar");
        fs::rename(&output, &target)?;
        for exists in [true, false] {
            symlink(&target, &output)?;
            publish(&output, headers, &files, None)?;
            assert!(output.symlink_metadata()?.is_file());
            assert_eq!(mode(&output)?, 0o600);
            fs::remove_file(&output)?;
            assert_eq!(target.try_exists()?, exists);
            if exists {
                assert_eq!(mode(&target)?, 0o640);
                fs::remove_file(&target)?;
            }
        }
        Ok(())
    }

    #[test]
    fn validates_inputs_before_reusing_bytes() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let output = directory.path().join("mod.jar");
        let headers = b"Manifest-Version: 1.0\r\n\r\n";
        let mut files = Files::new();
        let mut library = vec![7; 65537];
        files.insert(
            "natives/linux/example.so".to_owned(),
            Cow::Owned(library.clone()),
        );
        files.insert("META-INF/jars/a.jar".to_owned(), Cow::Borrowed(b"data"));
        files.insert("assets/mod/empty".to_owned(), Cow::Borrowed(b""));
        let sha = publish(&output, headers, &files, None)?;
        let open = || Verified::load(&output, &sha);
        let mut prior = open()?;
        let mut check =
            |headers: &[u8], files: &Files<'_>| compare(&mut prior.archive, headers, files);
        check(headers, &files)?;
        assert!(check(b"Manifest-Version: 1.1\r\n\r\n", &files).is_err());
        let mut fewer = files.clone();
        fewer.remove("assets/mod/empty");
        assert!(check(headers, &fewer).is_err());
        fewer.insert("assets/mod/dummy".to_owned(), Cow::Borrowed(b""));
        assert!(check(headers, &fewer).is_err());
        let stamp = UNIX_EPOCH + Duration::from_secs(100000);
        fs::File::options()
            .write(true)
            .open(&output)?
            .set_modified(stamp)?;
        assert_eq!(publish(&output, headers, &files, Some(open()?))?, sha);
        assert_eq!(fs::metadata(&output)?.modified()?, stamp);
        files.insert("META-INF/jars/a.jar".to_owned(), Cow::Borrowed(b"DATA"));
        assert!(check(headers, &files).is_err());
        files.insert("META-INF/jars/a.jar".to_owned(), Cow::Borrowed(b"data"));
        library[65536] = 1;
        files.insert("natives/linux/example.so".to_owned(), Cow::Owned(library));
        assert!(check(headers, &files).is_err());
        let updated = publish(&output, headers, &files, Some(open()?))?;
        assert_ne!(sha, updated);
        let clean = directory.path().join("clean.jar");
        assert_eq!(updated, publish(&clean, headers, &files, None)?);
        assert!(open().is_err());
        let mut renewed = Verified::load(&output, &updated)?;
        compare(&mut renewed.archive, headers, &files)?;
        assert_eq!(
            renewed
                .archive
                .by_name("META-INF/jars/a.jar")?
                .compression(),
            CompressionMethod::Stored
        );
        Ok(())
    }
}
