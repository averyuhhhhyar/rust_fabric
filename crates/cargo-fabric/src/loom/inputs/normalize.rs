//! Loom gives otherwise identical JARs different timestamps and entry orders.
//! A sorted, stored ZIP with fixed metadata has one reproducible file hash.
//! It also lets the parser seek directly to the handful of selected classes.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Write},
    path::Path,
};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Deserialize)]
pub(super) struct Archive {
    pub(super) digest: String,
    pub(super) expanded: u64,
    pub(super) files: usize,
}

impl Archive {
    pub(super) fn normalize(&self, from: &Path, to: &Path) -> Result<()> {
        let meta = from.symlink_metadata()?;
        ensure!(
            meta.is_file() && meta.len() <= 2 * self.expanded,
            "unexpected binding archive size or type"
        );
        let mut input = ZipArchive::new(BufReader::new(File::open(from)?))?;
        input.validate_header_consistency()?;
        let mut entries: Vec<_> = input
            .file_names_raw()
            .filter(|name| !name.ends_with(b"/"))
            .map(<[u8]>::to_vec)
            .collect();
        ensure!(entries.len() == self.files, "wrong number of binding files");
        entries.sort_unstable();
        let mut output = ZipWriter::new(BufWriter::new(File::create(to)?));
        let options = SimpleFileOptions::default()
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644)
            .compression_method(CompressionMethod::Stored);
        // Java's ZipOutputStream writes trailing descriptors. In that case the
        // library cannot report a total. Debit each verified entry before
        // expanding it, bounding the copy independently of the header.
        let mut remaining = self.expanded;
        for raw in entries {
            let name = std::str::from_utf8(&raw)?;
            let mut file = input.by_name(name)?;
            ensure!(
                file.is_file() && file.name_raw() == raw && file.enclosed_name().is_some(),
                "invalid binding file {name}"
            );
            output.start_file(name, options)?;
            let size = file.size();
            remaining = remaining
                .checked_sub(size)
                .context("oversized binding input")?;
            let copied = io::copy(&mut file.by_ref().take(size + 1), &mut output)
                .with_context(|| format!("reading {name}"))?;
            ensure!(copied == size, "wrong uncompressed size for {name}");
        }
        ensure!(remaining == 0, "wrong expanded size for {}", from.display());
        output.finish()?.flush()?;
        Ok(())
    }
}
