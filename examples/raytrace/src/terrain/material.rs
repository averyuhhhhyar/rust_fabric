//! Convert each encountered state to a terrain word once per level.
//! The high byte carries type and shape. Waterlogged blocks share one
//! cell between the water surface and a point source or pane.
use fabric::client::sections::BlockInfo;

const LIGHT: u32 = 1 << 30;
const WATER: u32 = 1 << 29;
// Unlike a raw water surface, a leaf carries a one-based mask index.
// Two such indices fit in the low 24 bits of a shared boundary.
const LEAF: u32 = 3 << 28;
pub(super) const LEAF_LIMIT: usize = 4095;
pub(super) const CUBE: u32 = 1 << 28;
// High nibbles 7..=15 identify waterlogged panes at heights 1..=9.
// The other 28 bits still hold four connections and the exact glass tint.
const WET_PANE: u32 = 0x7000_0000;
const COLORS: [u32; 4] = [0xffad57, 0xb6f9ef, 0x48d9ff, 0xf0d3ff];

fn water(height: u32) -> u32 {
    WATER | height << 24 | 0x69c7de
}

pub(super) fn leaf(index: u32, water_height: u8) -> u32 {
    LEAF | (u32::from(water_height) << 24) | index
}

pub(super) fn leaf_index(cell: u32) -> u32 {
    if cell >> 28 == LEAF >> 28 {
        cell & 0xfff
    } else {
        0
    }
}

// Keep the center post even on panes with no connections.
pub(super) fn pane(value: u32) -> u32 {
    if value >= WET_PANE || value >> 28 == 1 {
        0x10 | (value >> 24 & 15)
    } else {
        0
    }
}

// The medium surrounding a pane is independent of its glass parts.
pub(super) fn surface(value: u32) -> u32 {
    if leaf_index(value) != 0 {
        match (value >> 24) & 15 {
            0 => 0,
            height => water(height),
        }
    } else if value >= WET_PANE {
        water(1 + ((value - WET_PANE) >> 28))
    } else if value & (LIGHT | WATER) == (LIGHT | WATER) {
        water(value & 15)
    } else {
        value
    }
}

// local_lighting expects the shape bit, four-bit intensity and full sRGB.
pub(super) fn lamp(value: u32) -> Option<u32> {
    if !(LIGHT..WET_PANE).contains(&value) {
        None
    } else if value & WATER != 0 {
        Some((value & 0x0f00_0000) | COLORS[(value >> 4 & 3) as usize])
    } else {
        Some(value & !LIGHT)
    }
}

pub(super) fn cube_light(value: u32) -> bool {
    value & 0xf000_0000 == (LIGHT | CUBE)
}

pub(super) fn classify(block: BlockInfo<'_>) -> u32 {
    if block.air {
        return 0;
    }
    let key = block.key.strip_prefix("minecraft:").unwrap_or(block.key);
    let glass = block.glass_color.unwrap_or(0xf4fcff);
    let height = u32::from(block.water_height);
    if key == "glass_pane" || key.ends_with("_stained_glass_pane") {
        let tag = if height == 0 {
            0x1000_0000
        } else {
            WET_PANE + ((height - 1) << 28)
        };
        return tag | u32::from(block.connections) << 24 | glass;
    }
    if key == "tinted_glass" {
        return 0x02382f45;
    }
    if key == "glass" || block.glass_color.is_some() {
        return 0x02000000 | glass;
    }
    if block.emission != 0 {
        let color = match key {
            "sea_lantern" => 1,
            "soul_torch" | "soul_wall_torch" | "soul_lantern" | "soul_fire" => 2,
            "end_rod" => 3,
            _ => 0,
        };
        let level = LIGHT | u32::from(block.emission) << 24;
        if height != 0 {
            // Water has a fixed tint. Use the low byte for a palette index
            // and the fluid height in ninths, leaving intensity intact.
            return level | WATER | (color as u32) << 4 | height;
        }
        // Point emitters must not cast the shadow of an opaque unit cube.
        let shape = if block.solid_render { CUBE } else { 0 };
        return level | shape | COLORS[color];
    }
    if height != 0 {
        return water(height);
    }
    if !block.solid_render {
        return 0;
    }
    0x01000000
        | if block.map_color == 0 {
            0x807a71
        } else {
            block.map_color
        }
}
