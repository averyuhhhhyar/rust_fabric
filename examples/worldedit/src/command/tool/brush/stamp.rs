// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ClipboardBrush captures the current clipboard and transform at equip time.
//! Replacing or rotating the player's clipboard later leaves the brush intact.
use super::{Arguments, Call, Mask, Point, Result, limit};
use crate::{
    command::clipboard,
    extent::clipboard::{ClipboardHolder, Palette},
    history::BATCH,
    regions::CuboidRegion,
};
use fabric::server::blocks::StateId;

pub(super) struct Stamp {
    holder: ClipboardHolder,
    palette: Palette,
    located: Option<Mask>,
    offset: Point,
    biomes: bool,
    occupants: crate::extent::entities::imports::Paste,
}
impl std::fmt::Debug for Stamp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stamp")
            .field("bounds", &self.holder.data.selection.bounds)
            .field("offset", &self.offset)
            .field("biomes", &self.biomes)
            .finish_non_exhaustive()
    }
}

fn center(bounds: CuboidRegion) -> Point {
    let a = bounds.min();
    let b = bounds.max();
    let midpoint = |a: i32, b: i32| ((i64::from(a) + i64::from(b)).div_euclid(2)) as i32;
    Point::new(midpoint(a.x, b.x), midpoint(a.y, b.y), midpoint(a.z, b.z))
}

impl Stamp {
    pub(super) fn bind(call: &mut Call, args: &Arguments) -> Result<Self> {
        let mut filter = clipboard::filter(call, args, true)?;
        let located = filter.take_located();
        let holder = clipboard::holder(call)?;
        let bounds = holder.data.selection.bounds;
        let size = bounds.size();
        for edge in [size.x, size.y, size.z] {
            limit(call, f64::from(edge) / 2. - 1.)?;
        }
        // The brush keeps this exact immutable clipboard even after a new //copy.
        let occupants = holder.data.entities_for_paste(args.flag('e'))?;
        occupants.resolve(call.source, &[])?;
        let offset = if args.flag('o') {
            Point::ZERO
        } else {
            center(bounds) - holder.data.origin
        };
        let palette = holder.data.paste_palette(
            call.source,
            &mut call.state.blocks,
            holder.transform,
            filter,
        )?;
        Ok(Self {
            holder,
            palette,
            located,
            offset,
            biomes: args.flag('b'),
            occupants,
        })
    }

    pub(super) fn paste(
        &mut self,
        call: &mut Call,
        position: Point,
        mut mask: Option<&mut Mask>,
    ) -> Result<()> {
        let ClipboardHolder {
            data, transform, ..
        } = &self.holder;
        // A dynamic selector follows the player, but neighboring source
        // blocks come from the immutable clipboard bound to this brush.
        if let Some(mask) = &mut self.located {
            call.prepare_tool(Some(mask))?;
            self.palette.restrict(data.filter_rows(
                call.source,
                &mut call.state.blocks,
                mask,
                Some(&self.palette),
            )?);
        }
        let to = position - self.offset;
        let read = mask.is_some() || call.state.mask.is_some();
        let changes = self
            .occupants
            .prepare(call.source, data.origin, to, *transform)?;
        call.edit(|session| {
            if !read {
                data.paste(session, &self.palette, to, *transform, 0.)?;
            } else {
                // A transformed and filtered clipboard need not be contiguous.
                // Read destination states in placement order, once per batch.
                let mut rows = data
                    .selected(&self.palette)
                    .map(|(i, p, state)| (i, to + transform.point(p - data.origin, 0.), state));
                let mut batch = Vec::new();
                let mut points = Vec::new();
                let mut states = Vec::new();
                loop {
                    batch.extend(rows.by_ref().take(BATCH));
                    if batch.is_empty() {
                        break;
                    }
                    points.extend(batch.iter().map(|(_, p, _)| [p.x, p.y, p.z]));
                    states.resize(points.len(), -1);
                    session
                        .registry()
                        .0
                        .snapshot_points_into(&points, &mut states)?;
                    for ((index, point, state), &raw) in batch.drain(..).zip(&states) {
                        if let Some(before) = StateId::from_raw(raw) {
                            session.queue_masked(
                                point,
                                state,
                                Some(before),
                                data.entities.get(&index),
                                mask.as_deref_mut(),
                            )?;
                        }
                    }
                    points.clear();
                }
            }
            if self.biomes {
                data.paste_biomes_masked(session, to, *transform, mask)?;
            }
            if let Some(changes) = changes {
                session.occupants(changes)?;
            }
            Ok(())
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centers_even_widths_toward_negative_infinity() {
        for x in [-11, -2, 0, 4, 12] {
            let lower = Point::new(x, 17, 6);
            assert_eq!(center(CuboidRegion::new(lower + Point::EAST, lower)), lower);
            assert_eq!(
                center(CuboidRegion::new(lower, lower + Point::EAST * 2)),
                lower + Point::EAST
            );
        }
    }
}
