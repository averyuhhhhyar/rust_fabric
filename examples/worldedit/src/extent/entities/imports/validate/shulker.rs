// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! ItemContainerContents serializes a list of Slot records, distinct
//! from the flattened Slot field in an entity's Items inventory.
use super::{Compound, Limits, Result, Value, refused};

fn is_box(id: &str) -> bool {
    let Some(path) = id.strip_prefix("minecraft:") else {
        return false;
    };
    path == "shulker_box"
        || path.strip_suffix("_shulker_box").is_some_and(|color| {
            matches!(
                color,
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
        })
}

impl Limits {
    // The caller has already validated and registered the outer stack.
    // Recognize only the exact vanilla box schema here. Other components
    // continue through the normal field walk, including the container ban.
    pub(super) fn shulker(&mut self, value: &Value) -> Result<bool> {
        let Value::Compound(stack) = value else {
            return Ok(false);
        };
        if !stack.get("id").and_then(Value::as_str).is_some_and(is_box) {
            return Ok(false);
        }
        let Some(Value::Compound(components)) = stack.get("components") else {
            return Ok(false);
        };
        let Some(slots) = components
            .get("minecraft:container")
            .or_else(|| components.get("container"))
        else {
            return Ok(false);
        };
        if components.len() != 1
            || !plain_keys(stack)
            || !matches!(stack.get("count"), None | Some(Value::Int(1)))
        {
            return Err(refused("unsupported shulker box attributes"));
        }
        let Value::List(rows) = slots else {
            return Err(refused("invalid shulker box inventory"));
        };
        let mut occupied = [false; 27];
        if rows.len() > occupied.len() {
            return Err(refused("oversized shulker box inventory"));
        }
        for row in rows {
            let Value::Compound(entry) = row else {
                return Err(refused("invalid shulker box entry"));
            };
            let (Some(Value::Int(index)), Some(item)) = (entry.get("slot"), entry.get("item"))
            else {
                return Err(refused("missing shulker box slot or item"));
            };
            let Some(slot) = occupied.get_mut(*index as usize) else {
                return Err(refused("shulker box slot outside 0–26"));
            };
            if entry.len() != 2 || std::mem::replace(slot, true) {
                return Err(refused("duplicate or invalid shulker box entry"));
            }
            let (id, count) = plain_item(item)?;
            // Defer the item's actual capacity to the destination registry.
            self.register_count('i', id, count)?;
        }
        // Account for the outer stack and all of its keys. The ordinary
        // walker charges the list and every nested field to the same cap.
        self.nodes += 1 + stack.len();
        self.field("", slots)?;
        Ok(true)
    }
}

fn plain_keys(stack: &Compound) -> bool {
    stack
        .keys()
        .all(|k| matches!(k.as_str(), "id" | "count" | "components"))
}

// ItemStackTemplate.CODEC also accepts a plain ID for count one.
fn plain_item(value: &Value) -> Result<(&str, u8)> {
    let (id, count) = match value {
        Value::String(id) => (id.as_str(), 1),
        Value::Compound(item) if plain_keys(item) => {
            let id = item
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| refused("missing shulker item ID"))?;
            let count = match item.get("count") {
                None => 1,
                Some(Value::Int(n @ 1..=99)) => *n as u8,
                _ => return Err(refused("invalid shulker item count")),
            };
            if item
                .get("components")
                .is_some_and(|v| !matches!(v,Value::Compound(c) if c.is_empty()))
            {
                return Err(refused("unsupported shulker item components"));
            }
            (id, count)
        }
        _ => return Err(refused("invalid shulker item")),
    };
    if is_box(id) {
        return Err(refused("nested shulker box"));
    }
    Ok((id, count))
}
