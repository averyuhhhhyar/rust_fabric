//! Convert each encountered state to a terrain word once per level.
//! High byte carries type and shape. Low 24 bits carry sRGB.
use fabric::client::sections::BlockInfo;

// Dropping LIGHT gives the packed lamp used by local_lighting. The shape bit
// and four-bit intensity are separate from the normal stored on a mesh face.
pub(super) const LIGHT: u32 = 1 << 30;
pub(super) const CUBE: u32 = 1 << 28;

pub(super) fn cube_light(value: u32) -> bool {
    value & (LIGHT | CUBE) == (LIGHT | CUBE)
}

pub(super) fn classify(block: BlockInfo<'_>) -> u32 {
    if block.air {
        return 0;
    }
    let key = block.key.strip_prefix("minecraft:").unwrap_or(block.key);
    let glass = block.glass_color.unwrap_or(0xf4fcff);
    if key == "glass_pane" || key.ends_with("_stained_glass_pane") {
        return (0x10 | u32::from(block.connections)) << 24 | glass;
    }
    if key == "tinted_glass" {
        return 0x02382f45;
    }
    if key == "glass" || block.glass_color.is_some() {
        return 0x02000000 | glass;
    }
    if block.water_height != 0 {
        return (0x20 | u32::from(block.water_height)) << 24 | 0x69c7de;
    }
    if block.emission != 0 {
        let light = match key {
            "sea_lantern" => 0xb6f9ef,
            "soul_torch" | "soul_wall_torch" | "soul_lantern" | "soul_fire" => 0x48d9ff,
            "end_rod" => 0xf0d3ff,
            _ => 0xffad57,
        };
        // Point emitters must not cast the shadow of an opaque unit cube.
        let shape = if block.solid_render { CUBE } else { 0 };
        return LIGHT | shape | u32::from(block.emission) << 24 | light;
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
