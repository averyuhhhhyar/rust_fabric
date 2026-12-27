// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Both extent implementations use the same placement order. The JVM adapter
//! resolves the live plugin registry and memoizes one answer per type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Priority {
    First,
    Late,
    Last,
    Final,
}

impl Priority {
    pub(super) fn clear(self) -> Option<usize> {
        (self != Self::First).then_some(3 - self as usize)
    }

    pub(super) fn place(self) -> usize {
        3 + self as usize
    }

    pub(super) fn resolve(name: &str, category: i32) -> Option<Self> {
        let direct = match name {
            "minecraft:cactus"
            | "minecraft:sugar_cane"
            | "minecraft:piston_head"
            | "minecraft:moving_piston" => Priority::Final,
            "minecraft:black_bed"
            | "minecraft:blue_bed"
            | "minecraft:brown_bed"
            | "minecraft:cyan_bed"
            | "minecraft:gray_bed"
            | "minecraft:green_bed"
            | "minecraft:light_blue_bed"
            | "minecraft:light_gray_bed"
            | "minecraft:lime_bed"
            | "minecraft:magenta_bed"
            | "minecraft:orange_bed"
            | "minecraft:pink_bed"
            | "minecraft:purple_bed"
            | "minecraft:red_bed"
            | "minecraft:white_bed"
            | "minecraft:yellow_bed"
            | "minecraft:short_grass"
            | "minecraft:tall_grass"
            | "minecraft:rose_bush"
            | "minecraft:dandelion"
            | "minecraft:brown_mushroom"
            | "minecraft:red_mushroom"
            | "minecraft:fern"
            | "minecraft:large_fern"
            | "minecraft:oxeye_daisy"
            | "minecraft:azure_bluet"
            | "minecraft:torch"
            | "minecraft:wall_torch"
            | "minecraft:fire"
            | "minecraft:redstone_wire"
            | "minecraft:carrots"
            | "minecraft:potatoes"
            | "minecraft:wheat"
            | "minecraft:beetroots"
            | "minecraft:cocoa"
            | "minecraft:ladder"
            | "minecraft:lever"
            | "minecraft:redstone_torch"
            | "minecraft:redstone_wall_torch"
            | "minecraft:snow"
            | "minecraft:nether_portal"
            | "minecraft:end_portal"
            | "minecraft:repeater"
            | "minecraft:vine"
            | "minecraft:lily_pad"
            | "minecraft:nether_wart"
            | "minecraft:piston"
            | "minecraft:sticky_piston"
            | "minecraft:tripwire_hook"
            | "minecraft:tripwire"
            | "minecraft:stone_pressure_plate"
            | "minecraft:heavy_weighted_pressure_plate"
            | "minecraft:light_weighted_pressure_plate"
            | "minecraft:comparator"
            | "minecraft:iron_trapdoor"
            | "minecraft:acacia_trapdoor"
            | "minecraft:birch_trapdoor"
            | "minecraft:dark_oak_trapdoor"
            | "minecraft:jungle_trapdoor"
            | "minecraft:oak_trapdoor"
            | "minecraft:spruce_trapdoor"
            | "minecraft:daylight_detector"
            | "minecraft:cake" => Priority::Last,
            "minecraft:water" | "minecraft:lava" | "minecraft:sand" | "minecraft:gravel" => {
                Priority::Late
            }
            _ => Priority::First,
        };
        match category {
            -1 | 0 => Some(direct),
            2 if direct != Self::Final => Some(Self::Last),
            2 | 3 => Some(Self::Final),
            _ => None,
        }
    }
}

// Low byte is the placement stage, high byte the optional 1-based clear stage.
// Only the compatibility API exposes the retired block names.
#[fabric::java_export(class = "dev.rustfabric.worldedit.PlacementOrder", abi = "panama")]
fn slots(id: &[u8], category: i32) -> i32 {
    let Ok(id) = std::str::from_utf8(id) else {
        return 0;
    };
    let p = match id {
        "minecraft:grass" if category != 3 => Priority::Last,
        "minecraft:sign" | "minecraft:wall_sign" => Priority::Final,
        _ => match Priority::resolve(id, category) {
            Some(value) => value,
            None => return 0,
        },
    };
    let clear = p.clear().map_or(0, |index| index + 1);
    ((clear << 8) | p.place()) as i32
}

#[cfg(test)]
mod tests {
    use super::slots;

    #[test]
    fn separate_clear_and_placement_orders() {
        assert_eq!(slots(b"custom:sand", 0), 3);
        assert_eq!(slots(b"minecraft:sand", 0), 0x304);
        assert_eq!(slots(b"minecraft:sand", 2), 0x205);
        assert_eq!(slots(b"minecraft:torch", 3), 0x106);
        assert_eq!(slots(b"minecraft:cactus", 2), 0x106);
        assert_eq!(slots(b"minecraft:grass", 0), 0x205);
        assert_eq!(slots(b"minecraft:sign", 0), 0x106);
        assert_eq!(slots(b"custom:item", 1), 0);
    }
}
