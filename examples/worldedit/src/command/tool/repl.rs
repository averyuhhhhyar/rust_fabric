// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockReplacer keeps the sampled state and block entity, even when the
//! original location subsequently changes. Only secondary clicks sample.
use super::{Call, Point, Result};
use crate::{
    Error,
    command::feedback::{PRIMARY, rich},
    function::{Pattern, split_state},
};
use fabric::server::{blocks::StateId, chat::RichSpan};
use std::sync::Arc;

#[derive(Debug)]
pub(super) enum Replacer {
    Pattern(Pattern),
    Picked(StateId, Option<Arc<[u8]>>),
}

impl Replacer {
    pub(super) fn act(&mut self, call: &mut Call, point: Point, place: bool) -> Result<bool> {
        if !place {
            let batch = call
                .source
                .snapshot_points_with_entities(&[[point.x, point.y, point.z]])?;
            let Some(state) = StateId::from_raw(batch.states[0]) else {
                return Ok(false);
            };
            let info = call.state.blocks.info(call.source, state)?;
            let key = split_state(&info.name).0;
            let translation = format!("block.{}", key.replace([':', '/'], "."));
            *self = Self::Picked(state, batch.entities.get(0).cloned());
            call.source.reply_rich(&[
                rich("Replacer tool switched to: ", PRIMARY),
                RichSpan::translatable(&translation).color(PRIMARY),
            ])?;
            return Ok(true);
        }
        match call.edit(|edit| match self {
            Self::Pattern(pattern) => edit.set_pattern(point, pattern, None),
            Self::Picked(state, tag) => edit.set_full(point, *state, None, tag.as_ref()),
        }) {
            Ok(_) | Err(Error::ChangeLimit(_)) => Ok(true),
            Err(error) => Err(error),
        }
    }
}
