// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Distinguish harmless WorldEdit snapshots from entity kinds which can
//! execute commands, place blocks or trigger immediate explosions. The
//! live phase verifies that each registered type has the expected category.
use super::{Result, refused};
use fastnbt::Value;
use std::collections::HashMap;

// Chest boats, rafts and minecarts all implement ContainerEntity
// with 27 slots. Do not include vehicles that can transfer inventory,
// run commands, spawn entities or explode.
pub(super) fn chest_vehicle(path: &str) -> bool {
    matches!(
        path,
        "chest_minecart"
            | "bamboo_chest_raft"
            | "acacia_chest_boat"
            | "birch_chest_boat"
            | "cherry_chest_boat"
            | "dark_oak_chest_boat"
            | "jungle_chest_boat"
            | "mangrove_chest_boat"
            | "oak_chest_boat"
            | "pale_oak_chest_boat"
            | "poplar_chest_boat"
            | "spruce_chest_boat"
    )
}

pub(super) fn kind(path: &str) -> char {
    match path {
        "armor_stand" | "item" | "painting" | "item_frame" | "glow_item_frame" | "marker"
        | "minecart" | "bamboo_raft" | "block_display" | "item_display" | "text_display"
        | "interaction" | "villager" | "iron_golem" | "mannequin" | "furnace_minecart"
        | "cushion" => 'd',
        vehicle if chest_vehicle(vehicle) => 'd',
        boat if boat.ends_with("_boat") && !boat.ends_with("_chest_boat") => 'd',
        // Keep boss, destructive and unrecognized types out of this
        // group. An unrecognized ID must never opt in by category alone.
        "zombie" | "zombie_villager" | "husk" | "drowned" | "skeleton" | "stray" | "bogged"
        | "spider" | "cave_spider" | "zombified_piglin" | "zoglin" | "hoglin" | "piglin"
        | "piglin_brute" | "giant" | "parched" | "wither_skeleton" | "guardian" | "endermite"
        | "camel_husk" | "zombie_nautilus" | "zombie_horse" => 'm',
        _ => 'e',
    }
}

pub(super) fn display_block(value: &Value) -> Result<&str> {
    let Value::Compound(state) = value else {
        return Err(refused("malformed displayed block"));
    };
    let Some(name) = state.get("Name").and_then(Value::as_str) else {
        return Err(refused("missing displayed block type"));
    };
    for (key, value) in state {
        if key == "Name" {
            continue;
        }
        let Value::Compound(properties) = value else {
            return Err(refused("malformed displayed block properties"));
        };
        // Only block state is rendered. A block entity payload, inventory
        // or any other fields inside this special case are not accepted.
        let simple = |s: &str| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        if key != "Properties"
            || properties.len() > 32
            || properties
                .iter()
                .any(|(key, value)| !simple(key) || !value.as_str().is_some_and(simple))
        {
            return Err(refused("unsupported displayed block properties"));
        }
    }
    Ok(name)
}

pub(super) fn check(id: &str, tag: &HashMap<String, Value>) -> Result<()> {
    match id {
        // A string profile, or a single UUID or name, requests an external
        // profile lookup. The vanilla mannequin defaults to Static.EMPTY.
        "minecraft:mannequin" => {
            if tag
                .get("profile")
                .is_some_and(|v| !matches!(v, Value::Compound(p) if p.is_empty()))
            {
                return Err(refused("only unprofiled mannequins can be pasted"));
            }
            if tag.get("pose").is_some_and(|v| {
                !matches!(
                    v.as_str(),
                    Some("standing" | "crouching" | "swimming" | "fall_flying" | "sleeping")
                )
            }) {
                return Err(refused("unsupported mannequin pose"));
            }
        }
        // The cart adds its stored horizontal push directly to rail
        // velocity. Keep the entity motion bound and vanilla fuel ceiling.
        "minecraft:furnace_minecart" => {
            if tag
                .get("Fuel")
                .is_some_and(|v| !matches!(v, Value::Short(0..=32000)))
            {
                return Err(refused("invalid furnace minecart fuel"));
            }
            for key in ["PushX", "PushZ"] {
                if tag
                    .get(key)
                    .is_some_and(|v| !matches!(v,Value::Double(n) if n.abs()<=10.0))
                {
                    return Err(refused("invalid furnace minecart push"));
                }
            }
        }
        "minecraft:zombie_horse" if tag.contains_key("Owner") => {
            return Err(refused("stored zombie horse owner reference"));
        }
        "minecraft:cushion"
            if tag.get("color").is_some_and(|v| {
                !matches!(
                    v.as_str(),
                    Some(
                        "white"
                            | "orange"
                            | "magenta"
                            | "light_blue"
                            | "yellow"
                            | "lime"
                            | "pink"
                            | "gray"
                            | "light_gray"
                            | "cyan"
                            | "purple"
                            | "blue"
                            | "brown"
                            | "green"
                            | "red"
                            | "black"
                    )
                )
            }) =>
        {
            return Err(refused("invalid cushion dye"));
        }
        _ => {}
    }
    if tag.contains_key("sleeping_pos") {
        return Err(refused(
            "stored sleeping position refers to the source world",
        ));
    }
    if id == "minecraft:iron_golem" && (tag.contains_key("angry_at") || tag.contains_key("AngryAt"))
    {
        return Err(refused("stored golem anger target"));
    }
    if id == "minecraft:interaction"
        && (tag.contains_key("attack") || tag.contains_key("interaction"))
    {
        return Err(refused("stored player references in interaction"));
    }
    if matches!(
        id,
        "minecraft:text_display"
            | "minecraft:block_display"
            | "minecraft:item_display"
            | "minecraft:interaction"
    ) {
        for key in ["width", "height", "view_range", "shadow_radius"] {
            if let Some(value) = tag.get(key)
                && !matches!(value, Value::Float(n) if (0.0..=256.0).contains(n))
            {
                return Err(refused("invalid display or interaction extent"));
            }
        }
    }
    Ok(())
}
