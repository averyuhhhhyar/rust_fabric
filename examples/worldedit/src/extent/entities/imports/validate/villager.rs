// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! InventoryCarrier stores a dense list, not a slotted container. A
//! MerchantOffer has two mandatory stacks and one optional second cost.
//! Even a stack with no count/components must pass the registry lookup.
use super::{Compound, Limits, Result, Value, refused};

fn compound<'a>(value: &'a Value, what: &str) -> Result<&'a Compound> {
    match value {
        Value::Compound(fields) => Ok(fields),
        _ => Err(refused(what)),
    }
}

impl Limits {
    pub(super) fn villager(&mut self, tag: &Compound) -> Result<()> {
        // A villager can release points of interest and wake a bed at its
        // old position. Never let an import claim those foreign locations.
        if let Some(brain) = tag.get("Brain") {
            let brain = compound(brain, "malformed villager brain")?;
            if let Some(data) = brain.get("memories") {
                for key in compound(data, "malformed villager memories")?.keys() {
                    match key.strip_prefix("minecraft:").unwrap_or(key) {
                        "last_slept" | "last_woken" | "last_worked_at_poi" => {}
                        _ => {
                            return Err(refused(
                                "stored villager memories refer to the source world",
                            ));
                        }
                    }
                }
            }
        }
        if let Some(gossip) = tag.get("Gossips")
            && !matches!(gossip,Value::List(rows) if rows.is_empty())
        {
            return Err(refused("stored villager reputation references"));
        }
        if let Some(data) = tag.get("VillagerData") {
            let data = compound(data, "malformed villager data")?;
            for (key, kind) in [("profession", 'p'), ("type", 'v')] {
                if let Some(value) = data.get(key) {
                    self.register(
                        kind,
                        value
                            .as_str()
                            .ok_or_else(|| refused("invalid villager registry name"))?,
                    )?;
                }
            }
            if data
                .get("level")
                .is_some_and(|n| !matches!(n, Value::Int(1..=5)))
            {
                return Err(refused("invalid villager level"));
            }
        }
        if let Some(inventory) = tag.get("Inventory") {
            let Value::List(stacks) = inventory else {
                return Err(refused("invalid villager inventory"));
            };
            if stacks.len() > 8 {
                return Err(refused("oversized villager inventory"));
            }
            for stack in stacks {
                self.item(stack)?;
            }
        }
        let Some(offers) = tag.get("Offers") else {
            return Ok(());
        };
        let Some(recipes) = compound(offers, "invalid merchant offers")?.get("Recipes") else {
            return Ok(());
        };
        let Value::List(offers) = recipes else {
            return Err(refused("invalid merchant recipes"));
        };
        if offers.len() > 128 {
            return Err(refused("too many merchant offers"));
        }
        for offer in offers {
            let fields = compound(offer, "invalid merchant offer")?;
            for key in ["buy", "sell"] {
                self.item(
                    fields
                        .get(key)
                        .ok_or_else(|| refused("incomplete merchant offer"))?,
                )?;
            }
            if let Some(cost) = fields.get("buyB") {
                self.item(cost)?;
            }
            if fields
                .get("xp")
                .is_some_and(|n| !matches!(n, Value::Int(0..)))
            {
                return Err(refused("invalid merchant experience"));
            }
        }
        // The normal field walk also checks all nested components.
        Ok(())
    }
}
