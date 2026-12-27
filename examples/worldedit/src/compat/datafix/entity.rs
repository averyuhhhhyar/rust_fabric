// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Equipment, mounted entities and entity type splits predating namespaced IDs.
use super::{Compound, Fault, Migration, Result, compound, keys, number, put, take, text};
use fastnbt::{IntArray, Value};

impl Migration<'_> {
    pub(super) fn entity(&mut self, tag: &mut Compound) -> Result<()> {
        if self.applies(100) {
            equipment(tag)?;
        }
        if self.applies(106) && text(tag, "id") == Some("Minecart") {
            let carts = [
                "MinecartRideable",
                "MinecartChest",
                "MinecartFurnace",
                "MinecartTNT",
                "MinecartSpawner",
                "MinecartHopper",
                "MinecartCommandBlock",
            ];
            let variant = number(tag, "Type").unwrap_or_default() as usize;
            put(tag, "id", *carts.get(variant).unwrap_or(&carts[0]));
            tag.remove("Type");
        }
        if self.applies(108)
            && let Some(s) = text(tag, "UUID")
        {
            let value = uuid(s).ok_or_else(|| Fault::Uuid(s.into()))?;
            tag.insert("UUID".into(), Value::IntArray(value));
        }
        if self.applies(109)
            && let Some(name) = text(tag, "id")
            && living(name)
        {
            if let Some(value) = float(tag.get("HealF")) {
                tag.remove("HealF");
                tag.insert("Health".into(), Value::Float(value));
            } else if let Some(value) = float(tag.get("Health")) {
                tag.insert("Health".into(), Value::Float(value));
            }
        }
        if self.applies(110)
            && text(tag, "id") == Some("EntityHorse")
            && compound(tag, "SaddleItem").is_none()
            && flag(tag, "Saddle")
        {
            let saddle = Compound::from([
                ("id".into(), Value::String("minecraft:saddle".into())),
                ("Count".into(), Value::Byte(1)),
                ("Damage".into(), Value::Short(0)),
            ]);
            tag.insert("SaddleItem".into(), Value::Compound(saddle));
            tag.remove("Saddle");
        }
        if self.applies(111) {
            hanging(tag)?;
        }
        if self.applies(113) {
            for (key, n) in [("HandDropChances", 2), ("ArmorDropChances", 4)] {
                if let Some(Value::List(entries)) = tag.get(key)
                    && entries.len() == n
                    && entries
                        .iter()
                        .all(|v| float(Some(v)).unwrap_or_default() == 0.0)
                {
                    tag.remove(key);
                }
            }
        }
        if self.applies(135) {
            // Each mount becomes the new root. Do not clone entire riding chains.
            while compound(tag, "Riding").is_some() {
                let mut mount = take(tag, "Riding");
                mount.insert(
                    "Passengers".into(),
                    Value::List(vec![Value::Compound(std::mem::take(tag))]),
                );
                *tag = mount;
            }
        }
        if self.applies(147)
            && text(tag, "id") == Some("ArmorStand")
            && flag(tag, "Silent")
            && !flag(tag, "Marker")
        {
            tag.remove("Silent");
        }
        if self.applies(502) && text(tag, "id") == Some("Zombie") && flag(tag, "IsVillager") {
            if !tag.contains_key("ZombieType") {
                let job = match number(tag, "VillagerProfession") {
                    Some(n @ 0..=5) => n,
                    _ => self.services.profession()?,
                };
                tag.insert("ZombieType".into(), Value::Int(job));
            }
            tag.remove("IsVillager");
        }
        self.split(tag);
        if self.applies(704)
            && let Some(id) = text(tag, "id").and_then(keys::entity)
        {
            put(tag, "id", id);
        }
        if self.applies(808)
            && text(tag, "id") == Some("minecraft:shulker")
            && number(tag, "Color").is_none()
        {
            tag.insert("Color".into(), Value::Byte(10));
        }
        Ok(())
    }

    fn split(&self, tag: &mut Compound) {
        match text(tag, "id") {
            Some("Guardian") if self.applies(700) => {
                if flag(tag, "Elder") {
                    put(tag, "id", "ElderGuardian");
                }
                tag.remove("Elder");
            }
            Some("Skeleton") if self.applies(701) => {
                match number(tag, "SkeletonType") {
                    Some(1) => put(tag, "id", "WitherSkeleton"),
                    Some(2) => put(tag, "id", "Stray"),
                    _ => {}
                }
                tag.remove("SkeletonType");
            }
            Some("Zombie") if self.applies(702) => {
                match number(tag, "ZombieType") {
                    Some(n @ 1..=5) => {
                        put(tag, "id", "ZombieVillager");
                        tag.insert("Profession".into(), Value::Int(n - 1));
                    }
                    Some(6) => put(tag, "id", "Husk"),
                    _ => {}
                }
                tag.remove("ZombieType");
            }
            Some("EntityHorse") if self.applies(703) => {
                let name = match number(tag, "Type") {
                    Some(1) => "Donkey",
                    Some(2) => "Mule",
                    Some(3) => "ZombieHorse",
                    Some(4) => "SkeletonHorse",
                    _ => "Horse",
                };
                put(tag, "id", name);
                tag.remove("Type");
            }
            _ => {}
        }
    }
}

fn flag(tag: &Compound, key: &str) -> bool {
    number(tag, key).unwrap_or(0) as i8 != 0
}

fn float(value: Option<&Value>) -> Option<f32> {
    match value? {
        Value::Byte(n) => Some(f32::from(*n)),
        Value::Short(n) => Some(f32::from(*n)),
        Value::Int(n) => Some(*n as f32),
        Value::Long(n) => Some(*n as f32),
        Value::Float(n) => Some(*n),
        Value::Double(n) => Some(*n as f32),
        _ => None,
    }
}

fn living(s: &str) -> bool {
    matches!(
        s,
        "ArmorStand"
            | "Bat"
            | "Blaze"
            | "CaveSpider"
            | "Chicken"
            | "Cow"
            | "Creeper"
            | "EnderDragon"
            | "Enderman"
            | "Endermite"
            | "EntityHorse"
            | "Ghast"
            | "Giant"
            | "Guardian"
            | "LavaSlime"
            | "MushroomCow"
            | "Ozelot"
            | "Pig"
            | "PigZombie"
            | "Rabbit"
            | "Sheep"
            | "Shulker"
            | "Silverfish"
            | "Skeleton"
            | "Slime"
            | "SnowMan"
            | "Spider"
            | "Squid"
            | "Villager"
            | "VillagerGolem"
            | "Witch"
            | "WitherBoss"
            | "Wolf"
            | "Zombie"
    )
}

fn uuid(s: &str) -> Option<IntArray> {
    if s.len() > 36 {
        return None;
    }
    let mut fields = s.split('-');
    let mut uuid = 0u128;
    for width in [32, 16, 16, 16, 48] {
        let value = i64::from_str_radix(fields.next()?, 16).ok()? as u128;
        uuid = (uuid << width) | (value & ((1 << width) - 1));
    }
    fields
        .next()
        .is_none()
        .then(|| IntArray::new([96, 64, 32, 0].map(|shift| (uuid >> shift) as i32).to_vec()))
}

fn equipment(tag: &mut Compound) -> Result<()> {
    if let Some(Value::List(items)) = tag.remove("Equipment") {
        let mut items = items.into_iter();
        if let Some(hand) = items.next()
            && compound(tag, "HandItems").is_none()
        {
            tag.insert(
                "HandItems".into(),
                Value::List(vec![hand, Value::Compound(Compound::new())]),
            );
        }
        if items.len() != 0 && compound(tag, "ArmorItem").is_none() {
            if items.len() < 4 {
                return Err(Fault::BadIndex);
            }
            tag.insert("ArmorItems".into(), Value::List(items.take(4).collect()));
        }
    }
    if matches!(tag.get("DropChances"), Some(Value::List(_)))
        && let Some(Value::List(drops)) = tag.remove("DropChances")
    {
        let chance = |i| Value::Float(float(drops.get(i)).unwrap_or_default());
        if compound(tag, "HandDropChances").is_none() {
            tag.insert(
                "HandDropChances".into(),
                Value::List(vec![chance(0), Value::Float(0.0)]),
            );
        }
        if compound(tag, "ArmorDropChances").is_none() {
            tag.insert(
                "ArmorDropChances".into(),
                Value::List((1..5).map(chance).collect()),
            );
        }
    }
    Ok(())
}

fn hanging(tag: &mut Compound) -> Result<()> {
    let frame = text(tag, "id") == Some("ItemFrame");
    if (!frame && text(tag, "id") != Some("Painting")) || number(tag, "Facing").is_some() {
        return Ok(());
    }
    let move_tile = number(tag, "Direction").is_some();
    let field = if move_tile { "Direction" } else { "Dir" };
    let code = (number(tag, field).ok_or(Fault::Missing)? as i8 % 4).unsigned_abs();
    tag.remove(field);
    if move_tile {
        let (dx, dz) = [(0, 1), (-1, 0), (0, -1), (1, 0)][usize::from(code)];
        for (key, offset) in [("TileX", dx), ("TileY", 0), ("TileZ", dz)] {
            let shifted = number(tag, key).unwrap_or_default().wrapping_add(offset);
            tag.insert(key.into(), Value::Int(shifted));
        }
        if frame && let Some(rotation) = number(tag, "ItemRotation") {
            tag.insert(
                "ItemRotation".into(),
                Value::Byte((rotation as i8).wrapping_mul(2)),
            );
        }
    }
    tag.insert("Facing".into(), Value::Byte(code as i8));
    Ok(())
}
