//! The binary and its revision receipt form a pair. Keep Git, Cargo, binary
//! inspection and provenance checks outside the per-platform filesystem lock.
use crate::publication::{self, Pending};
use anyhow::Result;
use std::{fs, path::Path};

pub(super) fn write(dir: &Path, platform: &str, bytes: &[u8], receipt: &str) -> Result<()> {
    let output = dir.join(format!("{platform}.bin"));
    let _writer = publication::lock(&output)?;
    let mut pending = Pending::default();
    pending.write(&output, bytes)?;
    pending.write(&output.with_extension("txt"), receipt.as_bytes())?;
    pending.commit()
}

pub(super) fn read(dir: &Path, platform: &str) -> Result<(Vec<u8>, String)> {
    let output = dir.join(format!("{platform}.bin"));
    publication::read(&output, || {
        Ok((
            fs::read(&output)?,
            fs::read_to_string(output.with_extension("txt"))?,
        ))
    })
}

#[cfg(test)]
mod tests;
