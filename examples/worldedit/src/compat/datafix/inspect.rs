// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Recurse only into documented legacy NBT slots. An arbitrary compound
//! named "Items" or "Entity" in a mod's opaque data is not an inventory.
use super::{
    Compound, Fault, Kind, Migration, Result, compound, keys, list, number, put, text, vanilla,
};
use Kind::{Chunk, Entity, Item, Level, Options, Player, Structure, Tile};
use fastnbt::Value;

impl Migration<'_> {
    pub(super) fn inspect(&mut self, kind: Kind, tag: &mut Compound, depth: usize) -> Result<()> {
        match kind {
            Level => self.child(tag, "Player", Player, depth)?,
            Player => {
                for key in ["Inventory", "EnderItems"] {
                    self.sequence(tag, key, Item, depth)?;
                }
                for key in ["ShoulderEntityLeft", "ShoulderEntityRight"] {
                    self.child(tag, key, Entity, depth)?;
                }
                if let Some(root) = compound(tag, "RootVehicle") {
                    self.child(root, "Entity", Entity, depth)?;
                }
            }
            Chunk => {
                if let Some(level) = compound(tag, "Level") {
                    for (key, kind) in [("Entities", Entity), ("TileEntities", Tile)] {
                        for entry in list(level, key) {
                            let Value::Compound(t) = entry else {
                                return Err(Fault::ClassCast);
                            };
                            self.convert(kind, t, depth)?;
                        }
                    }
                }
            }
            Structure => {
                for (key, kind) in [("entities", Entity), ("blocks", Tile)] {
                    for entry in list(tag, key) {
                        let Value::Compound(t) = entry else {
                            return Err(Fault::ClassCast);
                        };
                        self.child(t, "nbt", kind, depth)?;
                    }
                }
            }
            Tile => self.block_items(tag, depth)?,
            Entity => self.carried(tag, depth)?,
            Item => self.nested_tags(tag, depth)?,
            Options => {}
        }
        Ok(())
    }

    fn child(&mut self, tag: &mut Compound, key: &str, kind: Kind, depth: usize) -> Result<()> {
        if let Some(value) = compound(tag, key) {
            self.convert(kind, value, depth)?;
        }
        Ok(())
    }

    fn sequence(&mut self, tag: &mut Compound, key: &str, kind: Kind, depth: usize) -> Result<()> {
        for entry in list(tag, key) {
            // The older list getters supply an empty compound for a non-compound entry.
            if !matches!(entry, Value::Compound(_)) {
                *entry = Value::Compound(Compound::new());
            }
            if let Value::Compound(t) = entry {
                self.convert(kind, t, depth)?;
            }
        }
        Ok(())
    }

    fn block_items(&mut self, tag: &mut Compound, depth: usize) -> Result<()> {
        let Some(id) = text(tag, "id") else {
            return Ok(());
        };
        match vanilla(id)? {
            "jukebox" => self.child(tag, "RecordItem", Item, depth)?,
            "brewing_stand" | "chest" | "dispenser" | "dropper" | "furnace" | "hopper"
            | "shulker_box" => self.sequence(tag, "Items", Item, depth)?,
            "mob_spawner" => {
                for item in list(tag, "SpawnPotentials") {
                    if let Value::Compound(v) = item {
                        if compound(v, "Entity").is_none() {
                            return Err(Fault::Missing);
                        }
                        self.child(v, "Entity", Entity, depth)?;
                    }
                }
                if compound(tag, "SpawnData").is_none() {
                    return Err(Fault::Missing);
                }
                self.child(tag, "SpawnData", Entity, depth)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn carried(&mut self, tag: &mut Compound, depth: usize) -> Result<()> {
        let id = text(tag, "id").ok_or(Fault::Missing)?.to_owned();
        let kind = vanilla(&id)?;
        match kind {
            "donkey" => {
                self.sequence(tag, "SaddleItem", Item, depth)?;
                self.sequence(tag, "Items", Item, depth)?;
            }
            "mule" | "chest_minecart" | "hopper_minecart" => {
                self.sequence(tag, "Items", Item, depth)?
            }
            "villager" => self.sequence(tag, "Inventory", Item, depth)?,
            _ => {}
        }
        if has_equipment(kind) {
            for key in ["ArmorItems", "HandItems"] {
                self.sequence(tag, key, Item, depth)?;
            }
        }
        match kind {
            "fireworks_rocket" => self.child(tag, "FireworksItem", Item, depth)?,
            "horse" => {
                self.child(tag, "ArmorItem", Item, depth)?;
                self.child(tag, "SaddleItem", Item, depth)?;
            }
            "mule" | "skeleton_horse" | "zombie_horse" => {
                self.child(tag, "SaddleItem", Item, depth)?
            }
            "item" | "item_frame" => self.child(tag, "Item", Item, depth)?,
            "potion" => self.child(tag, "Potion", Item, depth)?,
            "command_block" => {
                put(tag, "id", "Control");
                self.convert(Tile, tag, depth)?;
                put(tag, "id", "MinecartCommandBlock");
            }
            _ => {}
        }
        self.sequence(tag, "Passengers", Entity, depth)?;
        let id = text(tag, "id").ok_or(Fault::Missing)?.to_owned();
        match vanilla(&id)? {
            "spawner_minecart" => {
                put(tag, "id", "minecraft:mob_spawner");
                self.convert(Tile, tag, depth)?;
                put(tag, "id", id);
            }
            "villager" => {
                if let Some(offers) = compound(tag, "Offers") {
                    for recipe in list(offers, "Recipes") {
                        if let Value::Compound(data) = recipe {
                            for key in ["buy", "buyB", "sell"] {
                                self.child(data, key, Item, depth)?;
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn nested_tags(&mut self, tag: &mut Compound, depth: usize) -> Result<()> {
        let id = text(tag, "id").map(str::to_owned);
        let Some(data) = compound(tag, "tag") else {
            return Ok(());
        };
        if let Some(block) = compound(data, "BlockEntityTag") {
            let key = vanilla(id.as_deref().ok_or(Fault::Missing)?)?;
            let key = format!("minecraft:{key}");
            let name = (self.source < 515)
                .then(|| keys::old_item_block(&key))
                .flatten()
                .or_else(|| keys::item_block(&key));
            let remove = name.is_some() && !block.contains_key("id");
            if let Some(s) = name {
                put(block, "id", s);
            }
            self.convert(Tile, block, depth)?;
            if remove {
                block.remove("id");
            }
        }
        if let Some(entity) = compound(data, "EntityTag") {
            let remove = match id.as_deref() {
                Some("minecraft:armor_stand") => {
                    let missing = text(entity, "id").is_none();
                    put(
                        entity,
                        "id",
                        if self.source < 515 {
                            "ArmorStand"
                        } else {
                            "minecraft:armor_stand"
                        },
                    );
                    missing
                }
                Some("minecraft:spawn_egg") => false,
                _ => return Ok(()),
            };
            self.convert(Entity, entity, depth)?;
            if remove {
                entity.remove("id");
            }
        }
        Ok(())
    }

    pub(super) fn beds(&mut self, tag: &mut Compound) -> Result<()> {
        let Some(level) = compound(tag, "Level") else {
            return Ok(());
        };
        // WorldEdit appends to the existing list. It does not synthesize a
        // missing TileEntities list, and the old ID here is exactly "bed".
        if !matches!(level.get("TileEntities"), Some(Value::List(_))) {
            return Ok(());
        }
        let x = number(level, "xPos").unwrap_or_default() << 4;
        let z = number(level, "zPos").unwrap_or_default() << 4;
        let mut beds = Vec::new();
        for section in list(level, "Sections") {
            let Value::Compound(section) = section else {
                continue;
            };
            let y = i32::from(number(section, "Y").unwrap_or_default() as i8) << 4;
            let Some(Value::ByteArray(blocks)) = section.get("Blocks") else {
                continue;
            };
            for (i, &v) in blocks.iter().enumerate() {
                if v != 26 {
                    continue;
                }
                if beds.len() >= self.remaining {
                    return Err(Fault::Invalid);
                }
                let i = i as i32;
                beds.push(Value::Compound(Compound::from([
                    ("id".into(), Value::String("bed".into())),
                    ("x".into(), Value::Int(x | (i & 15))),
                    ("y".into(), Value::Int(y | (i >> 8 & 15))),
                    ("z".into(), Value::Int(z | (i >> 4 & 15))),
                ])));
            }
        }
        if let Some(Value::List(entries)) = level.get_mut("TileEntities") {
            entries.extend(beds);
        }
        Ok(())
    }
}

fn has_equipment(id: &str) -> bool {
    matches!(
        id,
        "armor_stand"
            | "bat"
            | "blaze"
            | "cave_spider"
            | "chicken"
            | "cow"
            | "creeper"
            | "ender_dragon"
            | "enderman"
            | "endermite"
            | "evocation_illager"
            | "ghast"
            | "giant"
            | "guardian"
            | "elder_guardian"
            | "horse"
            | "donkey"
            | "mule"
            | "skeleton_horse"
            | "zombie_horse"
            | "villager_golem"
            | "magma_cube"
            | "mooshroom"
            | "ocelot"
            | "pig"
            | "zombie_pigman"
            | "rabbit"
            | "sheep"
            | "shulker"
            | "silverfish"
            | "skeleton"
            | "stray"
            | "wither_skeleton"
            | "slime"
            | "snowman"
            | "spider"
            | "squid"
            | "vex"
            | "villager"
            | "vindication_illager"
            | "witch"
            | "wither"
            | "wolf"
            | "zombie"
            | "husk"
            | "zombie_villager"
    )
}
