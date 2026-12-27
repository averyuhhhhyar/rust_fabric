// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Item metadata was interpreted before IDs were flattened. The names in
//! this file intentionally use the earlier registry (including silver).
use super::{
    Compound, Fault, Migration, Result, compound, keys, list, number, put, take, text, vanilla,
};
use fastnbt::Value;

impl Migration<'_> {
    pub(super) fn item(&mut self, tag: &mut Compound) -> Result<()> {
        if self.applies(102) {
            if let Some(id) = number(tag, "id").and_then(|n| keys::material(i32::from(n as i16))) {
                put(tag, "id", id);
            }
            if text(tag, "id") == Some("minecraft:potion") {
                potion(tag);
            }
        }
        if self.applies(105) && text(tag, "id") == Some("minecraft:spawn_egg") {
            egg(tag);
        }
        if self.applies(165)
            && text(tag, "id") == Some("minecraft:written_book")
            && let Some(data) = compound(tag, "tag")
        {
            for page in list(data, "pages") {
                let value = match page {
                    Value::String(s) => s.as_str(),
                    _ => "",
                };
                *page = Value::String(self.component(value)?);
            }
        }
        if self.applies(502)
            && let Some(id) = text(tag, "id")
            && vanilla(id)? == "cooked_fished"
        {
            put(tag, "id", "minecraft:cooked_fish");
        }
        match text(tag, "id") {
            Some("minecraft:banner") if self.applies(804) => banner(tag),
            Some(
                "minecraft:potion"
                | "minecraft:splash_potion"
                | "minecraft:lingering_potion"
                | "minecraft:tipped_arrow",
            ) if self.applies(806) => {
                let mut data = take(tag, "tag");
                if text(&data, "Potion").is_none() {
                    put(&mut data, "Potion", "minecraft:water");
                }
                tag.insert("tag".into(), Value::Compound(data));
            }
            Some("minecraft:shulker_box") if self.applies(813) => shulker(tag)?,
            Some("minecraft:totem") if self.applies(820) => {
                put(tag, "id", "minecraft:totem_of_undying")
            }
            Some("minecraft:bed") if self.applies(1125) && damage(tag) == 0 => {
                tag.insert("Damage".into(), Value::Short(14));
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn tile(&mut self, tag: &mut Compound) -> Result<()> {
        if self.applies(101) && text(tag, "id") == Some("Sign") {
            for key in ["Text1", "Text2", "Text3", "Text4"] {
                let converted = self.component(text(tag, key).unwrap_or_default())?;
                put(tag, key, converted);
            }
        }
        if self.applies(107) && text(tag, "id") == Some("MobSpawner") {
            if let Some(Value::String(id)) = tag.get("EntityId") {
                let name = if id.is_empty() {
                    "Pig".into()
                } else {
                    id.clone()
                };
                let mut data = take(tag, "SpawnData");
                put(&mut data, "id", name);
                tag.insert("SpawnData".into(), Value::Compound(data));
                tag.remove("EntityId");
            }
            for value in list(tag, "SpawnPotentials") {
                if let Value::Compound(entry) = value
                    && text(entry, "Type").is_some()
                    && let Some(id) = entry.remove("Type")
                {
                    let mut data = take(entry, "Properties");
                    data.insert("id".into(), id);
                    entry.insert("Entity".into(), Value::Compound(data));
                }
            }
        }
        if self.applies(704)
            && let Some(id) = text(tag, "id").and_then(keys::block)
        {
            put(tag, "id", id);
        }
        if self.applies(813) && text(tag, "id") == Some("minecraft:shulker") {
            tag.remove("Color");
        }
        Ok(())
    }
}

fn damage(tag: &Compound) -> i16 {
    number(tag, "Damage").unwrap_or_default() as i16
}

fn potion(tag: &mut Compound) {
    let value = damage(tag);
    if compound(tag, "tag")
        .and_then(|data| text(data, "Potion"))
        .is_none()
    {
        let mut data = take(tag, "tag");
        let potion = keys::potion(i32::from(value & 127)).unwrap_or("minecraft:water");
        put(&mut data, "Potion", potion);
        tag.insert("tag".into(), Value::Compound(data));
        if value & 16384 != 0 {
            put(tag, "id", "minecraft:splash_potion");
        }
    }
    if value != 0 {
        tag.insert("Damage".into(), Value::Short(0));
    }
}

fn egg(tag: &mut Compound) {
    let value = damage(tag);
    if let Some(kind) = keys::egg(i32::from(value & 255))
        && compound(tag, "tag")
            .and_then(|t| compound(t, "EntityTag"))
            .and_then(|t| text(t, "id"))
            .is_none()
    {
        let mut data = take(tag, "tag");
        let mut entity = take(&mut data, "EntityTag");
        put(&mut entity, "id", kind);
        data.insert("EntityTag".into(), Value::Compound(entity));
        tag.insert("tag".into(), Value::Compound(data));
    }
    if value != 0 {
        tag.insert("Damage".into(), Value::Short(0));
    }
}

fn banner(tag: &mut Compound) {
    let Some(data) = compound(tag, "tag") else {
        return;
    };
    let lore = compound(data, "display").map(|v| list(v, "Lore"));
    let retain = matches!(lore, Some([Value::String(s)]) if s == "(+NBT)");
    let Some(block) = compound(data, "BlockEntityTag") else {
        return;
    };
    let Some(color) = number(block, "Base") else {
        return;
    };
    if !retain {
        block.remove("Base");
        if block.is_empty() {
            data.remove("BlockEntityTag");
        }
        if data.is_empty() {
            tag.remove("tag");
        }
    }
    tag.insert("Damage".into(), Value::Short((color & 15) as i16));
}

fn shulker(tag: &mut Compound) -> Result<()> {
    const COLORS: [&str; 16] = [
        "white",
        "orange",
        "magenta",
        "light_blue",
        "yellow",
        "lime",
        "pink",
        "gray",
        "silver",
        "cyan",
        "purple",
        "blue",
        "brown",
        "green",
        "red",
        "black",
    ];
    if let Some(data) = compound(tag, "tag")
        && let Some(block) = compound(data, "BlockEntityTag")
    {
        if list(block, "Items").is_empty() {
            block.remove("Items");
        }
        let index = number(block, "Color").unwrap_or(0) % 16;
        let color = COLORS.get(index as usize).ok_or(Fault::BadIndex)?;
        block.remove("Color");
        if block.is_empty() {
            data.remove("BlockEntityTag");
        }
        if data.is_empty() {
            tag.remove("tag");
        }
        put(tag, "id", format!("minecraft:{color}_shulker_box"));
    }
    Ok(())
}
