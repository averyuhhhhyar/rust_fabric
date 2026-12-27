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

pub(super) fn plant(tag: &Compound) -> Result<Option<[i32; 2]>> {
    let id = match tag.get("Item").and_then(Value::as_str) {
        Some("minecraft:red_flower") => 38,
        Some("minecraft:yellow_flower") => 37,
        Some("minecraft:sapling") => 6,
        Some("minecraft:deadbush" | "minecraft:tallgrass") => 31,
        _ => return Ok(None),
    };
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
    Ok(Change::Flatten(fields))
}

fn skull(tag: &mut Compound, props: &str, wall: bool) -> Result<Change> {
    let Some(Value::Byte(kind)) = tag.get("SkullType") else {
        return Ok(Change::Keep);
    };
    let (name, suffix) = match kind {
        0 => ("skeleton", "skull"),
        1 => ("wither_skeleton", "skull"),
        2 => ("zombie", "head"),
        3 => ("player", "head"),
        4 => ("creeper", "head"),
        5 => ("dragon", "head"),
        _ => return Ok(Change::Keep),
    };
    let block = if wall {
        let facing = property(props, "facing")?;
        format!("minecraft:{name}_wall_{suffix}[facing={facing}]")
    } else {
        let rot = match tag.get("Rot") {
            Some(Value::Byte(n @ 0..=15)) => *n,
            Some(Value::Byte(_)) => return Err(invalid()),
            _ => 0,
        };
        format!("minecraft:{name}_{suffix}[rotation={rot}]")
    };
    tag.remove("SkullType");
    tag.remove("Rot");
    Ok(Change::Replace(block))
}

fn banner(tag: &mut Compound, props: &str, wall: bool) -> Result<Change> {
    let Some(Value::Int(old @ 0..=15)) = tag.get("Base") else {
        return Ok(Change::Keep);
    };
    let color = COLORS[15 - *old as usize];
    let block = if wall {
        let facing = property(props, "facing")?;
        format!("minecraft:{color}_wall_banner[facing={facing}]")
    } else {
        let rotation = property(props, "rotation")?;
        format!("minecraft:{color}_banner[rotation={rotation}]")
    };
    tag.remove("Base");
    if let Some(Value::List(patterns)) = tag.get_mut("Patterns") {
        for pattern in patterns {
            if let Value::Compound(data) = pattern
                && let Some(Value::Int(dye)) = data.get_mut("Color")
            {
                *dye = 15i32.wrapping_sub(*dye);
            }
        }
    }
    Ok(Change::Replace(block))
}

fn bed(tag: &mut Compound, props: &str) -> Result<Change> {
    let Some(Value::Int(c @ 0..=15)) = tag.get("color") else {
        return Ok(Change::Keep);
    };
    let color = COLORS[*c as usize];
    let facing = property(props, "facing")?;
    let part = property(props, "part")?;
    tag.remove("color");
    Ok(Change::Replace(format!(
        "minecraft:{color}_bed[facing={facing},occupied=false,part={part}]"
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
