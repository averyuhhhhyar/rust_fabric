// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! QueryTool. Keep the clipboard payload identical to the displayed full block.
use super::{Call, Point, Result};
use crate::{
    command::feedback::{GRAY, YELLOW, rich},
    function::split_state,
    world::registry::legacy_from_block,
};
use fabric::{
    java::{JObject, Java},
    server::{
        blocks::StateId,
        chat::{Click, RichSpan},
    },
};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.QueryLight",
    name = "sample",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;III)I"
)]
fn sample(java: &mut Java, level: &JObject<'_>, x: i32, y: i32, z: i32) -> fabric::Result<i32> {}

#[fabric::java_method(class = "java.lang.Float", name = "toString")]
fn float(java: &mut Java, value: f32) -> fabric::Result<String> {}

#[fabric::java_method(class = "java.lang.Double", name = "toString")]
fn double(java: &mut Java, value: f64) -> fabric::Result<String> {}

#[fabric::java_method(class = "dev.rustfabric.worldedit.QueryLight", name = "description")]
fn description(java: &mut Java, state: i32) -> fabric::Result<String> {}

pub(super) fn query(call: &mut Call, at: Point) -> Result<bool> {
    let batch = call
        .source
        .snapshot_points_with_entities(&[[at.x, at.y, at.z]])?;
    let Some(state) = StateId::from_raw(batch.states[0]) else {
        return Ok(false);
    };
    let mut name = call.source.block_name(state)?;
    let (id, _) = split_state(&name);
    let translation = call
        .source
        .with_java(|java| description(java, state.raw()))?;
    let legacy = legacy_from_block(id, |candidate| {
        call.source
            .block_state(candidate)
            .map(|found| found == Some(state))
    })?
    .map(|(id, data)| format!(" ({id}:{data}) "));
    if let Some(tag) = batch.entities.get(0) {
        use crate::extent::schematic::snbt::{Decimal, append};
        append(&mut name, tag, |number| {
            call.source.with_java(|java| match number {
                Decimal::Float(v) => float(java, v),
                Decimal::Double(v) => double(java, v),
            })
        })?;
    }
    let levels = call
        .source
        .with_level_java(|java, level| sample(java, level, at.x, at.y, at.z))?;
    let position = format!("@{at}: ");
    let full = format!(" ({name}) ");
    let internal = format!(" ({}) ", state.raw());
    let light = format!(" ({}/{})", levels >> 4, levels & 15);
    let mut parts = vec![
        rich(&position, 0x5555ff),
        RichSpan::translatable(&translation).color(YELLOW),
        rich(&full, GRAY)
            .click(Click::Copy(&name))
            .hover("Block state (click to copy)", None),
        rich(&internal, 0x555555).hover("Internal ID", None),
    ];
    if let Some(text) = &legacy {
        parts.push(rich(text, 0x555555).hover("Legacy id:data", None));
    }
    parts.push(rich(&light, 0xffffff).hover("Block Light/Light Above", None));
    call.source.reply_rich(&parts)?;
    Ok(true)
}
