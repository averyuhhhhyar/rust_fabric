// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Select the strongest offer for one capability in JVM encounter order.
//! The Java adapter retains platforms and invokes hooks between capabilities.

#[fabric::java_export(class = "dev.rustfabric.worldedit.PlatformSelection", abi = "panama")]
fn select(offers: &[u8]) -> i32 {
    let mut best = u8::MAX;
    let mut selected = -1;
    for (index, &rank) in offers.iter().enumerate() {
        // Preference.ordinal() + 1, with zero reserved for an absent capability.
        match rank {
            0 => continue,
            1..=3 if rank < best => {
                let Ok(index) = i32::try_from(index) else {
                    return -2;
                };
                best = rank;
                selected = index;
            }
            1..=3 => (),
            _ => return -2,
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::select;

    #[test]
    fn stable_across_absent_and_competing_platforms() {
        assert_eq!(select(&[]), -1);
        assert_eq!(select(&[0, 0]), -1);
        assert_eq!(select(&[0, 3, 0]), 1);
        assert_eq!(select(&[3, 2, 0, 2]), 1);
        assert_eq!(select(&[3, 2, 1, 1]), 2);
        assert_eq!(select(&[1, 4]), -2);
        assert_eq!(select(&[255, 1]), -2);
    }
}
