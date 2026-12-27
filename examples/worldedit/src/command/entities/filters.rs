// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! One filter plan per invocation of /remove or /butcher. Plugin functions can be
//! reused with mutable flags, so expose the same finite set of plans in bulk.

// The first ten ordinals are part of the Java EntityRemover.Type ABI.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[repr(u8)]
pub(super) enum Target {
    All,
    Projectiles,
    Items,
    FallingBlocks,
    Paintings,
    Frames,
    Boats,
    Carts,
    Tnt,
    Experience,
    Mobs,
}

impl Target {
    pub(super) fn from_alias(raw: &str) -> Option<Self> {
        Some(match raw {
            "projectile" | "projectiles" | "arrow" | "arrows" => Self::Projectiles,
            "item" | "items" | "drop" | "drops" => Self::Items,
            "fallingblock" | "fallingblocks" | "fallingsand" | "fallinggravel" => {
                Self::FallingBlocks
            }
            "painting" | "paintings" | "art" => Self::Paintings,
            "itemframe" | "itemframes" => Self::Frames,
            "boat" | "boats" => Self::Boats,
            "cart" | "carts" | "minecart" | "minecarts" => Self::Carts,
            "tnt" => Self::Tnt,
            "xp" => Self::Experience,
            "all" => Self::All,
            _ => return None,
        })
    }

    // Nonnegative masks accept on the first matching removal facet. Negative
    // masks encode the complement of the exclusion tests, in callback order.
    pub(super) fn plan(self, flags: u8) -> i32 {
        match self {
            Self::All => 0x1ff,
            Self::Mobs => {
                // Always exclude players and nonliving entities. Query animals,
                // pets, golems, NPCs, ambient, tagged, armor stands, water last.
                let mut reject = 0b11;
                for (position, bit) in [2, 0, 3, 1, 4, 5, 6, 7].into_iter().enumerate() {
                    if flags & (1 << bit) == 0 {
                        reject |= 1 << (position + 2);
                    }
                }
                !reject
            }
            other => 1 << (other as u8 - 1),
        }
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.EntityFilters", abi = "panama")]
fn remover(alias: &[u8]) -> i32 {
    std::str::from_utf8(alias)
        .ok()
        .and_then(Target::from_alias)
        .map_or(-1, |target| i32::from(target as u8))
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.EntityFilters", abi = "panama")]
fn plans(output: &mut [i32]) -> i32 {
    use Target::*;
    let removers = [
        All,
        Projectiles,
        Items,
        FallingBlocks,
        Paintings,
        Frames,
        Boats,
        Carts,
        Tnt,
        Experience,
    ];
    if output.len() != removers.len() + 256 {
        return -1;
    }
    for target in removers {
        output[target as usize] = target.plan(0);
    }
    for flags in 0..=u8::MAX {
        output[removers.len() + usize::from(flags)] = Mobs.plan(flags);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_permission_mask_and_ordered_facet_subset() {
        let mut table = [0; 266];
        assert_eq!(plans(&mut table), 0);
        assert_eq!(&table[..10], &[511, 1, 2, 4, 8, 16, 32, 64, 128, 256]);
        for flags in 0..=255 {
            let reject = !table[10 + flags];
            for facts in 0..1024 {
                let classified = ((facts >> 2) & 1) << 2
                    | ((facts >> 3) & 1)
                    | ((facts >> 4) & 1) << 3
                    | ((facts >> 5) & 1) << 1
                    | (facts >> 2) & 0xf0;
                assert_eq!(
                    facts & reject == 0,
                    facts & 3 == 0 && classified & !(flags as i32) == 0
                );
            }
        }
        assert_eq!(plans(&mut table[..265]), -1);
        assert_eq!(remover(b"fallingsand"), 3);
        assert_eq!(remover(b"all"), 0);
        assert_eq!(remover(b"mobs"), -1);
        assert_eq!(remover(b"\xff"), -1);
    }
}
