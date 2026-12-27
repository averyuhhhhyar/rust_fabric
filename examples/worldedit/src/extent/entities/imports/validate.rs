// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Strictly bound file records before handing the sanitized bytes to
//! Minecraft. Never construct an entity, execute a command or query a
//! world from this pass.
mod shulker;
mod villager;

use super::{BUDGET, MAX_COUNT, Result, Snapshot, refused, types};
use crate::extent::schematic::nbt;
use fastnbt::Value;
use std::collections::{BTreeMap, HashMap};

type Compound = HashMap<String, Value>;
const DEPTH: usize = 32;
const NODES: usize = 65_536;
const IDENTITIES: [&str; 7] = [
    "UUIDLeast",
    "UUIDMost",
    "UUID",
    "WorldUUIDLeast",
    "WorldUUIDMost",
    "PersistentIDMSB",
    "PersistentIDLSB",
];

pub(super) fn finite(row: &Snapshot) -> bool {
    row.position
        .iter()
        .all(|&n| n.is_finite() && n >= f64::from(i32::MIN) && n < f64::from(i32::MAX) + 1.)
        && row.yaw.is_finite()
        && row.pitch.is_finite()
}

#[derive(Default)]
pub(super) struct Limits {
    members: usize,
    bytes: usize,
    nodes: usize,
    registry: BTreeMap<String, u8>,
}

impl Limits {
    pub(super) fn types(self) -> String {
        self.registry
            .into_iter()
            .map(|(key, count)| {
                // A shulker slot needs the vanilla maximum stack size as well as
                // the ID check. Keep the largest request across the entire paste.
                if count > 0 {
                    format!("s{count:02}{}", &key[1..])
                } else {
                    key
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn register(&mut self, kind: char, id: &str) -> Result<()> {
        self.register_count(kind, id, 0)
    }

    fn register_count(&mut self, kind: char, id: &str, count: u8) -> Result<()> {
        let Some(path) = id.strip_prefix("minecraft:") else {
            return Err(refused("only registered vanilla types are supported"));
        };
        if path.is_empty()
            || path.len() > 128
            || !path
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        {
            return Err(refused("invalid type name"));
        }
        if kind == 'e' && (path == "player" || path == "ender_dragon_part") {
            return Err(refused("player or dragon part in passenger tree"));
        }
        let kind = if kind == 'e' { types::kind(path) } else { kind };
        self.registry
            .entry(format!("{kind}{id}"))
            .and_modify(|v| *v = (*v).max(count))
            .or_insert(count);
        if self.registry.len() > 2 * MAX_COUNT {
            return Err(refused("too many types"));
        }
        Ok(())
    }

    pub(super) fn group(&mut self, row: &Snapshot) -> Result<Snapshot> {
        if !finite(row) {
            return Err(refused("invalid entity position"));
        }
        if row.tag.len() > BUDGET {
            return Err(refused("oversized entity"));
        }
        nbt::validate(&row.tag).map_err(|_| refused("invalid entity NBT"))?;
        let mut root: Compound =
            fastnbt::from_bytes(&row.tag).map_err(|_| refused("malformed entity compound"))?;
        let before = self.members;
        self.member(&mut root, 0)?;
        let riders = self.members - before - 1;
        let tag = fastnbt::to_bytes(&root).map_err(|_| refused("entity encoding failed"))?;
        self.bytes += tag.len() + 56 + usize::from(riders > 0) * 4;
        if self.bytes > BUDGET {
            return Err(refused("entity data exceeds 4 MiB"));
        }
        let mut clean = row.clone();
        clean.key = None;
        clean.riders = Box::default();
        clean.incomplete = false;
        clean.rider_count = riders as u16;
        clean.tag = tag.into();
        Ok(clean)
    }

    fn member(&mut self, tag: &mut Compound, depth: usize) -> Result<()> {
        self.members += 1;
        if depth > DEPTH || self.members > MAX_COUNT {
            return Err(refused("passenger depth or member limit exceeded"));
        }
        let id = tag
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| refused("missing entity type"))?;
        self.register('e', id)?;
        types::check(id, tag)?;
        if id == "minecraft:villager" {
            self.villager(tag)?;
        }
        if id
            .strip_prefix("minecraft:")
            .is_some_and(types::chest_vehicle)
        {
            self.cargo(tag)?;
        }
        let item_or_frame = matches!(
            id,
            "minecraft:item" | "minecraft:item_frame" | "minecraft:glow_item_frame"
        );
        let item_display = id == "minecraft:item_display";
        let block_display = id == "minecraft:block_display";
        if id == "minecraft:item" && !tag.contains_key("Item") {
            return Err(refused("missing item stack"));
        }
        for k in IDENTITIES {
            tag.remove(k);
        }
        if let Some(rows) = tag.get_mut("Passengers") {
            let Value::List(rows) = rows else {
                return Err(refused("malformed passenger list"));
            };
            for row in rows {
                let Value::Compound(rider) = row else {
                    return Err(refused("malformed passenger"));
                };
                self.member(rider, depth + 1)?;
            }
        }
        for (k, v) in tag.iter() {
            match k.as_str() {
                "Passengers" => continue,
                "block_state" if block_display => {
                    self.register('b', types::display_block(v)?)?;
                    continue;
                }
                "item" if item_display && !matches!(v,Value::Compound(item) if item.is_empty()) => {
                    self.item(v)?;
                    if self.shulker(v)? {
                        continue;
                    }
                }
                "Riding" => return Err(refused("unconverted riding record")),
                "Pos" | "Motion" => {
                    // Entity.load reads the old pose before the paste
                    // callback snaps each member to its vehicle root.
                    // Minecraft caps motion at ten blocks per tick.
                    let limit = if k == "Pos" { 30_000_000. } else { 10. };
                    let valid = |n: &Value| matches!(n, Value::Double(x) if x.abs()<=limit);
                    if !matches!(v, Value::List(row) if row.len()==3 && row.iter().all(valid)) {
                        return Err(refused("invalid position or motion vector"));
                    }
                }
                "Rotation" => {
                    let valid = |n: &Value| matches!(n, Value::Float(_));
                    if !matches!(v, Value::List(row) if row.len()==2 && row.iter().all(valid)) {
                        return Err(refused("invalid rotation"));
                    }
                }
                "Item" => {
                    self.item(v)?;
                    if item_or_frame && self.shulker(v)? {
                        continue;
                    }
                }
                _ => {}
            }
            self.field(k, v)?;
        }
        Ok(())
    }

    // ContainerHelper and ItemStackWithSlot use one flattened item
    // compound per occupied slot. All item IDs, even those with default
    // counts, participate in the same live registry check as dropped items.
    fn cargo(&mut self, tag: &Compound) -> Result<()> {
        const SLOTS: usize = 27;
        if tag.contains_key("LootTable") || tag.contains_key("LootTableSeed") {
            return Err(refused("unresolved vehicle loot table"));
        }
        let Some(items) = tag.get("Items") else {
            return Ok(());
        };
        let Value::List(items) = items else {
            return Err(refused("invalid vehicle inventory"));
        };
        if items.len() > SLOTS {
            return Err(refused("oversized vehicle inventory"));
        }
        let mut used = [false; SLOTS];
        for item in items {
            let Value::Compound(stack) = item else {
                return Err(refused("invalid vehicle item"));
            };
            let slot = match stack.get("Slot") {
                None => 0,
                Some(Value::Byte(v)) => i32::from(*v),
                Some(Value::Short(v)) => i32::from(*v),
                Some(Value::Int(v)) => *v,
                _ => return Err(refused("invalid vehicle inventory slot")),
            };
            let Some(taken) = used.get_mut(slot as usize) else {
                return Err(refused("vehicle inventory slot outside 0–26"));
            };
            if std::mem::replace(taken, true) {
                return Err(refused("duplicate vehicle inventory slot"));
            }
            if stack
                .keys()
                .any(|key| !matches!(key.as_str(), "Slot" | "id" | "count" | "components"))
            {
                return Err(refused("unsupported vehicle item data"));
            }
            self.item(item)?;
        }
        // member() subsequently visits every field, including components,
        // with the ordinary active-payload and node-limit checks.
        Ok(())
    }

    fn item(&mut self, row: &Value) -> Result<()> {
        let Value::Compound(stack) = row else {
            return Err(refused("malformed item stack"));
        };
        let id = stack
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| refused("missing item type"))?;
        self.register('i', id)?;
        if stack
            .get("components")
            .is_some_and(|v| !matches!(v, Value::Compound(_)))
        {
            return Err(refused("malformed item components"));
        }
        if stack
            .get("count")
            .is_some_and(|n| !matches!(n, Value::Int(1..=99)))
        {
            return Err(refused("invalid stack count"));
        }
        Ok(())
    }

    fn field(&mut self, name: &str, value: &Value) -> Result<()> {
        self.nodes += 1;
        if self.nodes > NODES {
            return Err(refused("too many NBT fields"));
        }
        // Component IDs can be written in short or fully qualified
        // form. Also inspect equipment and nested inventory entries.
        if name != "Item"
            && let Value::Compound(stack) = value
            && stack.contains_key("id")
            && (stack.contains_key("count") || stack.contains_key("components"))
        {
            self.item(value)?;
        }
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        if matches!(
            name,
            "Command"
                | "command"
                | "clickEvent"
                | "click_event"
                | "Passengers"
                | "Riding"
                | "EntityTag"
                | "BlockEntityTag"
                | "SpawnData"
                | "SpawnPotentials"
                | "LootTable"
                | "DeathLootTable"
                | "loot_table"
                | "death_loot_table"
                | "pickup_loot_table"
                | "entity_data"
                | "block_entity_data"
                | "bucket_entity_data"
                | "container"
                | "container_loot"
                | "use_remainder"
                | "bundle_contents"
                | "spawner_data"
                | "block_state"
                | "consumable"
                | "death_protection"
                | "charged_projectiles"
                | "custom_data"
                | "written_book_content"
        ) {
            return Err(refused("unsupported active or nested payload"));
        }
        match value {
            Value::Float(n) if !n.is_finite() => return Err(refused("non-finite number")),
            Value::Double(n) if !n.is_finite() => return Err(refused("non-finite number")),
            Value::Compound(fields) => {
                for (k, v) in fields {
                    self.field(k, v)?
                }
            }
            Value::List(rows) => {
                for row in rows {
                    self.field("", row)?
                }
            }
            _ => {}
        }
        Ok(())
    }
}
