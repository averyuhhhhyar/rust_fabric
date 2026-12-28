// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! LongRangeBuildTool uses getBlockTrace rather than getBlockTraceFace.
//! The returned Location has yaw 0 and pitch 90, irrespective of the
//! packet's hit face.
use super::{Call, Point, Result};
use crate::{
    Error,
    command::feedback::{PRIMARY, rich},
    function::{Pattern, split_state},
};
use fabric::server::chat::RichSpan;

#[derive(Debug)]
pub(super) struct Build {
    pub primary: Pattern,
    pub secondary: Pattern,
}

fn name(call: &mut Call, pattern: &Pattern) -> Result<Option<String>> {
    let Pattern::Block(id) = pattern else {
        return Ok(None);
    };
    let state = &call.state.blocks.info(call.source, *id)?.name;
    Ok(Some(format!(
        "block.{}",
        split_state(state).0.replace([':', '/'], ".")
    )))
}

fn label(key: Option<&str>) -> RichSpan<'_> {
    key.map_or_else(
        || rich("pattern", PRIMARY),
        |s| RichSpan::translatable(s).color(PRIMARY),
    )
}

fn destination(p: Point, air: bool) -> Point {
    if air {
        return p;
    }
    // Preserve getDirection's tiny positive Z residual at z=0 before
    // converting the resulting vector to a block coordinate.
    let z = (f64::from(p.z) - std::f64::consts::FRAC_PI_2.cos()).floor() as i32;
    Point::new(p.x, p.y + 1, z)
}

impl Build {
    pub(super) fn describe(&self, call: &mut Call) -> Result<()> {
        let primary = name(call, &self.primary)?;
        let secondary = name(call, &self.secondary)?;
        call.source.reply_rich(&[
            rich("Left-click set to ", PRIMARY),
            label(primary.as_deref()),
            rich("; right-click set to ", PRIMARY),
            label(secondary.as_deref()),
            rich(".", PRIMARY),
        ])?;
        Ok(())
    }

    pub(super) fn act(&mut self, call: &mut Call, at: Point, right: bool) -> Result<bool> {
        // The translated binding hint names the opposite buttons. As
        // elsewhere in Fabric, a right click invokes actPrimary.
        let pattern = if right {
            &mut self.primary
        } else {
            &mut self.secondary
        };
        let sample = pattern
            .sample_at(at, call.source, &mut call.state.blocks, None)?
            .state;
        let is_air = call.state.blocks.info(call.source, sample)?.traits.air;
        // Java asks the pattern for a preview and then samples it again
        // at the destination, which can change the result.
        match call.edit(|edit| edit.set_pattern(destination(at, is_air), pattern, None)) {
            Ok(_) | Err(Error::ChangeLimit(_)) => Ok(true),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_range_non_air_targets_the_top_of_a_traced_block() {
        let p = Point::new(32, 161, 41);
        assert_eq!(destination(p, false), Point::new(32, 162, 41));
        assert_eq!(destination(p, true), p);
        assert_eq!(destination(Point::ZERO, false), Point::new(0, 1, -1));
    }
}
