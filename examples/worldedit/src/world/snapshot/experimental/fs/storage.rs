// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Legacy chunk paths are shared by the file reader and the JVM API.

/// Two directory components of at most two digits each, two signed
/// 32-bit base-36 coordinates, two separators, and the fixed filename.
#[fabric::java_export(class = "dev.rustfabric.worldedit.SnapshotStorage", abi = "panama")]
fn legacy(x: i32, z: i32, output: &mut [u8]) -> i32 {
    let path = legacy_path(x, z);
    let Some(bytes) = output.get_mut(..path.len()) else {
        return -1;
    };
    bytes.copy_from_slice(path.as_bytes());
    path.len() as i32
}

fn base36(value: i32) -> String {
    let mut magnitude = value.unsigned_abs();
    let mut data = Vec::with_capacity(8);
    loop {
        data.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(magnitude % 36) as usize]);
        magnitude /= 36;
        if magnitude == 0 {
            break;
        }
    }
    if value < 0 {
        data.push(b'-');
    }
    data.into_iter().rev().map(char::from).collect()
}

pub(super) fn legacy_path(x: i32, z: i32) -> String {
    format!(
        "{}/{}/c.{}.{}.dat",
        base36(x.rem_euclid(64)),
        base36(z.rem_euclid(64)),
        base36(x),
        base36(z)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_legacy_names_use_the_divisor_mod_for_each_directory() {
        assert_eq!(legacy_path(0, 10), "0/a/c.0.a.dat");
        assert_eq!(legacy_path(-1, -65), "1r/1r/c.-1.-1t.dat");
        assert_eq!(legacy_path(-64, 36), "0/10/c.-1s.10.dat");
        assert_eq!(base36(i32::MIN), "-zik0zk");
    }

    #[test]
    fn export_handles_extreme_values_and_rejects_partial_writes() {
        let mut data = [0xff; 32];
        assert_eq!(legacy(i32::MIN, i32::MAX, &mut data[..8]), -1);
        assert_eq!(data, [0xff; 32]);
        let n = legacy(i32::MIN, i32::MAX, &mut data);
        assert_eq!(&data[..n as usize], b"0/1r/c.-zik0zk.zik0zj.dat");
    }
}
