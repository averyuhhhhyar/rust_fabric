// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! MCEditSchematicReader.convertBlockEntityId and the six block handlers in
//! extent.clipboard.io.legacycompat. The current registry resolves the
//! resulting states before the new clipboard is installed.
use super::{Change, Compound, HashMap, Result, Value, invalid, split_state};

const COLORS: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

fn tile_id(old: &str) -> &str {
    match old {
        "Cauldron" => "brewing_stand",
        "Control" => "command_block",
        "DLDetector" => "daylight_detector",
        "Trap" => "dispenser",
        "EnchantTable" => "enchanting_table",
        "EndGateway" => "end_gateway",
        "AirPortal" => "end_portal",
        "EnderChest" => "ender_chest",
        "FlowerPot" => "flower_pot",
        "RecordPlayer" => "jukebox",
        "MobSpawner" => "mob_spawner",
        "Music" | "noteblock" => "note_block",
        "Structure" => "structure_block",
        "Chest" => "chest",
        "Sign" => "sign",
        "Banner" => "banner",
        "Beacon" => "beacon",
        "Comparator" => "comparator",
        "Dropper" => "dropper",
        "Furnace" => "furnace",
        "Hopper" => "hopper",
        "Skull" => "skull",
        other => other,
    }
}

fn sign(tag: &mut Compound) -> Result<Change> {
    for key in ["Text1", "Text2", "Text3", "Text4"] {
        if let Some(Value::String(text)) = tag.get_mut(key) {
            if text.starts_with('{')
                && matches!(serde_json::from_str(text), Ok(serde_json::Value::Object(_)))
            {
                continue;
            }
            let wrapped = serde_json::json!({"text":&*text}).to_string();
            if wrapped.len() > u16::MAX as usize {
                return Err(invalid());
            }
            *text = wrapped;
        }
    }
    Ok(Change::Keep)
}

fn plant_id(name: &str) -> i32 {
    match name {
        "minecraft:red_flower" => 38,
        "minecraft:yellow_flower" => 37,
        "minecraft:sapling" => 6,
        "minecraft:deadbush" | "minecraft:tallgrass" => 31,
        _ => 0,
    }
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyBlocks", name = "plant")]
fn pot_id(name: String) -> i32 {
    plant_id(&name)
}

pub(super) fn plant(tag: &Compound) -> Result<Option<[i32; 2]>> {
    let id = tag.get("Item").and_then(Value::as_str).map_or(0, plant_id);
    if id == 0 {
        return Ok(None);
    }
    let data = match tag.get("Data") {
        Some(Value::Int(n @ 0..=15)) => *n,
        Some(Value::Int(_)) => return Err(invalid()),
        _ => 0,
    };
    Ok(Some([id, data]))
}

fn pot(tag: &Compound, plants: &HashMap<[i32; 2], String>) -> Result<Change> {
    let Some(Value::String(item)) = tag.get("Item") else {
        return Ok(Change::Keep);
    };
    if item.is_empty() {
        return Ok(Change::Flatten("minecraft:flower_pot".into()));
    }
    let name = if let Some(key) = plant(tag)? {
        plants.get(&key).ok_or_else(invalid)?.as_str()
    } else {
        item.strip_prefix("minecraft:").ok_or_else(invalid)?
    };
    if name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    {
        return Err(invalid());
    }
    Ok(Change::Flatten(format!("minecraft:potted_{name}")))
}

fn property<'a>(props: &'a str, key: &str) -> Result<&'a str> {
    props
        .split(',')
        .find_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            (k == key).then_some(v)
        })
        .ok_or_else(invalid)
}

fn note(tag: &Compound, props: &str) -> Result<Change> {
    let Some(Value::Byte(note)) = tag.get("note") else {
        return Ok(Change::Keep);
    };
    if !(0..=24).contains(note) {
        return Err(invalid());
    }
    let mut fields = format!("minecraft:note_block[note={note}");
    for field in props
        .split(',')
        .filter(|s| !s.is_empty() && !s.starts_with("note="))
    {
        fields.push(',');
        fields.push_str(field);
    }
    fields.push(']');
    Ok(Change::Replace(fields))
}

fn head(kind: i32, wall: bool) -> Option<String> {
    let (name, suffix) = match kind {
        0 => ("skeleton", "skull"),
        1 => ("wither_skeleton", "skull"),
        2 => ("zombie", "head"),
        3 => ("player", "head"),
        4 => ("creeper", "head"),
        5 => ("dragon", "head"),
        _ => return None,
    };
    let mount = if wall { "_wall" } else { "" };
    Some(format!("minecraft:{name}{mount}_{suffix}"))
}

fn banner_name(value: i32, wall: bool) -> Option<String> {
    let color = COLORS.get(invert(value) as usize)?;
    let mount = if wall { "_wall" } else { "" };
    Some(format!("minecraft:{color}{mount}_banner"))
}

fn bed_name(value: i32) -> Option<String> {
    COLORS
        .get(value as usize)
        .map(|color| format!("minecraft:{color}_bed"))
}

// Share numeric IDs with the detached public handlers. Property objects and
// the identity of an unchanged BaseBlock remain entirely on the JVM.
#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyBlocks")]
fn material(kind: i32, value: i32, wall: bool) -> String {
    match kind {
        0 => bed_name(value),
        1 => banner_name(value, wall),
        2 => head(value, wall),
        _ => None,
    }
    .unwrap_or_default()
}

fn invert(value: i32) -> i32 {
    15i32.wrapping_sub(value)
}

#[fabric::java_export(class = "dev.rustfabric.worldedit.LegacyBlocks", abi = "panama")]
fn colors(values: &mut [i32]) {
    for color in values {
        *color = invert(*color);
    }
}

fn skull(tag: &mut Compound, props: &str, wall: bool) -> Result<Change> {
    let Some(Value::Byte(kind)) = tag.get("SkullType") else {
        return Ok(Change::Keep);
    };
    let Some(name) = head(i32::from(*kind), wall) else {
        return Ok(Change::Keep);
    };
    let block = if wall {
        let facing = property(props, "facing")?;
        format!("{name}[facing={facing}]")
    } else {
        let rot = match tag.get("Rot") {
            Some(Value::Byte(n @ 0..=15)) => *n,
            Some(Value::Byte(_)) => return Err(invalid()),
            _ => 0,
        };
        format!("{name}[rotation={rot}]")
    };
    tag.remove("SkullType");
    tag.remove("Rot");
    Ok(Change::Replace(block))
}

fn banner(tag: &mut Compound, props: &str, wall: bool) -> Result<Change> {
    let Some(Value::Int(old @ 0..=15)) = tag.get("Base") else {
        return Ok(Change::Keep);
    };
    let name = banner_name(*old, wall).ok_or_else(invalid)?;
    let block = if wall {
        let facing = property(props, "facing")?;
        format!("{name}[facing={facing}]")
    } else {
        let rotation = property(props, "rotation")?;
        format!("{name}[rotation={rotation}]")
    };
    tag.remove("Base");
    if let Some(Value::List(patterns)) = tag.get_mut("Patterns") {
        for pattern in patterns {
            if let Value::Compound(data) = pattern
                && let Some(Value::Int(dye)) = data.get_mut("Color")
            {
                *dye = invert(*dye);
            }
        }
    }
    Ok(Change::Replace(block))
}

fn bed(tag: &mut Compound, props: &str) -> Result<Change> {
    let Some(Value::Int(c @ 0..=15)) = tag.get("color") else {
        return Ok(Change::Keep);
    };
    let name = bed_name(*c).ok_or_else(invalid)?;
    let facing = property(props, "facing")?;
    let part = property(props, "part")?;
    tag.remove("color");
    Ok(Change::Replace(format!(
        "{name}[facing={facing},occupied=false,part={part}]"
    )))
}

pub(super) fn convert(
    state: &str,
    tag: &mut Compound,
    plants: &HashMap<[i32; 2], String>,
) -> Result<Change> {
    let Some(Value::String(id)) = tag.get_mut("id") else {
        return Err(invalid());
    };
    let new = tile_id(id);
    if new != id.as_str() {
        *id = new.to_owned();
    }
    let (block, props) = split_state(state);
    let Some(block) = block.strip_prefix("minecraft:") else {
        return Ok(Change::Keep);
    };
    match block {
        "flower_pot" => pot(tag, plants),
        "note_block" => note(tag, props),
        "skeleton_skull" | "skeleton_wall_skull" => {
            skull(tag, props, block == "skeleton_wall_skull")
        }
        "white_banner" | "white_wall_banner" => banner(tag, props, block == "white_wall_banner"),
        "red_bed" => bed(tag, props),
        name if name.ends_with("_sign") => sign(tag),
        _ => Ok(Change::Keep),
    }
}

#[cfg(test)]
mod handler_tests {
    use super::*;

    #[test]
    fn plugin_colors_share_command_order_and_java_overflow() {
        for (i, color) in COLORS.iter().enumerate() {
            let id = i as i32;
            assert_eq!(material(0, id, false), format!("minecraft:{color}_bed"));
            assert_eq!(
                material(1, 15 - id, true),
                format!("minecraft:{color}_wall_banner")
            );
        }
        for invalid in [i32::MIN, -1, 16, i32::MAX] {
            for kind in 0..3 {
                assert!(material(kind, invalid, true).is_empty());
            }
        }
        let mut old = [0, 15, -2, i32::MIN, i32::MAX];
        colors(&mut old);
        assert_eq!(old, [15, 0, 17, i32::MIN + 15, i32::MIN + 16]);
        assert_eq!(material(2, 3, false), "minecraft:player_head");
        assert_eq!(material(2, 1, true), "minecraft:wither_skeleton_wall_skull");
        assert_eq!(pot_id("minecraft:red_flower".to_owned()), 38);
        assert_eq!(pot_id("minecraft:unknown".to_owned()), 0);
    }
}
