// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stored entities stay inert when a schematic is read, transformed or
//! written. An explicit entity paste validates a private copy before the
//! edit starts. Never associate permission or validation with a file path.
#[cfg(test)]
mod tests;
mod types;
mod validate;

use super::{
    BUDGET, Changes, Context, Error, JObject, Java, MAX_COUNT, Point, Result, Snapshot, Transform,
    check_repetitions,
};
use crate::extent::clipboard::BlockArrayClipboard;

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.ClipboardEntities",
    name = "preflight",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;[I)I"
)]
fn preflight<'a>(
    java: &mut Java<'_, 'a>,
    level: &JObject<'a>,
    types: &str,
    points: &JObject<'a>,
) -> fabric::Result<i32> {
}

fn refused(reason: &str) -> Error {
    Error::message(format!(
        "Cannot paste schematic entities: {reason}. Omit -e to paste blocks."
    ))
}

// A brush keeps these exact rows even if the player replaces the session
// clipboard later. Runtime IDs and references are never read from a file.
pub(crate) struct Paste {
    pub(super) rows: Vec<Snapshot>,
    registry: String,
}

impl Paste {
    pub(crate) fn bind(data: &BlockArrayClipboard, include: bool) -> Result<Self> {
        let mut plan = Self {
            rows: Vec::new(),
            registry: String::new(),
        };
        if !include {
            return Ok(plan);
        }
        if data.stored.is_empty() {
            plan.rows = data.occupants.clone();
            return Ok(plan);
        }
        if !data.occupants.is_empty() {
            return Err(refused("mixed live and imported groups"));
        }
        let mut validation = validate::Limits::default();
        for row in &data.stored {
            let clean = validation.group(&row.0)?;
            let [x, y, z] = clean.position.map(|p| p.floor() as i32);
            // BlockArrayClipboard.getEntities(region) tests the root only.
            // Validate all records first, including riders beyond this box.
            if data.selection.contains(Point::new(x, y, z)) {
                plan.rows.push(clean)
            }
        }
        check_repetitions(&plan.rows, 1)?;
        plan.registry = validation.types();
        Ok(plan)
    }

    pub(crate) fn prepare(
        &self,
        source: &mut Context,
        from: Point,
        to: Point,
        transform: Transform,
    ) -> Result<Option<Changes>> {
        if self.rows.is_empty() {
            self.resolve(source, &[])?;
            return Ok(None);
        }
        let changes = Changes::paste(&self.rows, from, to, transform)?;
        if !self.registry.is_empty() {
            check_repetitions(&changes.rows, 1)?;
            let mut positions = Vec::with_capacity(3 * changes.rows.len());
            for row in &changes.rows {
                if !validate::finite(row) {
                    return Err(refused("invalid transformed position"));
                }
                positions.extend(row.position.map(|p| p.floor() as i32));
            }
            self.resolve(source, &positions)?;
        }
        Ok(Some(changes))
    }

    /// Resolve the complete group before installing a brush and again
    /// against the actual destination registry on each use. Every rider
    /// is placed at its vehicle root by the server's load callback.
    pub(crate) fn resolve(&self, source: &mut Context, positions: &[i32]) -> Result<()> {
        if self.registry.is_empty() {
            return Ok(());
        }
        let result = source.with_level_java(|java, level| {
            let points = java.env.new_int_array(positions.len())?;
            if !positions.is_empty() {
                points.set_region(java.env, 0, positions)?;
            }
            preflight(java, level, &self.registry, &points)
        })?;
        match result {
            0 => {}
            -1 => return Err(refused("destination outside the active world")),
            n if n > 0 => {
                let entry = self.registry.lines().nth((n - 1) as usize).unwrap_or("");
                if let Some(id) = entry.strip_prefix('s').and_then(|row| row.get(2..)) {
                    return Err(refused(&format!("invalid shulker item or stack size {id}")));
                }
                let token = entry.get(1..).unwrap_or("unknown");
                if entry.starts_with(['v', 'p']) {
                    return Err(refused(&format!(
                        "unknown villager type or profession {token}"
                    )));
                }
                return Err(refused(&format!(
                    "unsupported entity, item or displayed block {token}"
                )));
            }
            _ => return Err(refused("invalid registry preflight")),
        }
        Ok(())
    }
}
