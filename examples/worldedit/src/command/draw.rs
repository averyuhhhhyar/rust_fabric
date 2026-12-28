// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ServerCUIHandler's cuboid display. Keep real blocks and history untouched.
use super::{
    Arguments, Call, Error, Result,
    feedback::{PRIMARY, span},
    performance,
};
use crate::{
    local_session::LocalSession, math::BlockVector3 as Point, regions::CuboidRegion, settings,
};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};

#[allow(clippy::too_many_arguments)]
#[fabric::java_method(
    class = "dev.rustfabric.worldedit.SelectionOverlay",
    name = "update",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;IIIIII)V"
)]
fn update(
    java: &mut Java,
    level: &JObject<'_>,
    player: &str,
    x: i32,
    y: i32,
    z: i32,
    width: i32,
    height: i32,
    length: i32,
) -> fabric::Result<()> {
}

pub(super) fn toggle(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let requested = args
        .next()
        .map(|s| performance::boolean(s, "[drawSelection]"))
        .transpose()?;
    args.finish()?;
    super::tool::player(call)?;
    if !settings::load(call.source)?.server_cui {
        return Err(Error::message(
            "This functionality is disabled (see RustEdit configuration).",
        ));
    }
    let active = call.state.preference.draw_selection;
    if requested == Some(active) {
        return Err(Error::message(if active {
            "Server CUI already enabled."
        } else {
            "Server CUI already disabled."
        }));
    }
    let bounds = if active || super::cui::active(call)? {
        None
    } else {
        selection(call.state).and_then(Preview::bounds)
    };
    call.state.preference.draw_selection = !active;
    call.saved_change = Some(super::SavedChange::Draw(!active));
    send(call.source, bounds)?;
    if active {
        return call.info("Server CUI disabled.");
    }
    call.source.reply_styled(&[
        span(
            "Server CUI enabled. This only supports cuboid regions, with a maximum size of ",
            PRIMARY,
        ),
        span("48", PRIMARY),
        span("x", PRIMARY),
        span("48", PRIMARY),
        span("x", PRIMARY),
        span("48", PRIMARY),
        span(".", PRIMARY),
    ])?;
    Ok(())
}

/// Keep the raw corner state for change detection. An explicit selection
/// clear and a later secondary point both display the same box at zero,
/// but both should send the client a new selection event.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Preview {
    first: Option<Point>,
    second: Option<Point>,
}

pub(super) fn preview(state: &LocalSession) -> Option<Preview> {
    if !state.preference.draw_selection {
        return None;
    }
    selection(state)
}

fn selection(state: &LocalSession) -> Option<Preview> {
    let selector = &state.selector;
    if !selector.previewable() {
        return None;
    }
    Some(Preview {
        first: selector.primary,
        second: selector.secondary,
    })
}

impl Preview {
    fn bounds(self) -> Option<CuboidRegion> {
        // The incomplete region always has a first point, initialized to
        // BlockVector3.ZERO by CuboidRegionSelector.clear.
        let region = match (self.first, self.second) {
            (Some(a), Some(b)) => CuboidRegion::new(a, b),
            (first, _) => {
                let point = first.unwrap_or(Point::ZERO);
                CuboidRegion::new(point, point)
            }
        };
        let lo = region.min();
        let hi = region.max();
        (hi.x.abs_diff(lo.x) < 48 && hi.y.abs_diff(lo.y) < 48 && hi.z.abs_diff(lo.z) < 48)
            .then_some(region)
    }
}

pub(super) fn changed(
    source: &mut Context,
    state: &LocalSession,
    prior: Option<Preview>,
) -> fabric::Result<()> {
    if state.preference.draw_selection {
        let next = preview(state);
        if next != prior {
            let visible = settings::load(source)?.server_cui;
            send(source, next.filter(|_| visible).and_then(Preview::bounds))?;
        }
    }
    Ok(())
}

fn send(source: &mut Context, next: Option<CuboidRegion>) -> fabric::Result<()> {
    let Some(player) = source.player_id()? else {
        return Ok(());
    };
    source.with_level_java(|java, level| {
        if let Some(region) = next {
            let min = region.min();
            let size = region.size();
            update(
                java, level, &player, min.x, min.y, min.z, size.x, size.y, size.z,
            )
        } else {
            update(java, level, &player, 0, 0, 0, 0, 0, 0)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::SelectionMode;
    #[test]
    fn partial_corners_and_inclusive_limits() {
        let mut state = LocalSession::default();
        let p = Point::new(-25, -60, -31);
        state.selector.set(true, p).unwrap();
        assert!(preview(&state).and_then(Preview::bounds).is_none());
        state.preference.draw_selection = true;
        assert_eq!(
            preview(&state).and_then(Preview::bounds),
            Some(CuboidRegion::new(Point::ZERO, Point::ZERO))
        );
        state
            .selector
            .set(false, p + Point::new(47, 47, 47))
            .unwrap();
        assert_eq!(
            preview(&state).and_then(Preview::bounds).unwrap().size(),
            Point::new(48, 48, 48)
        );
        for delta in [
            Point::new(48, 0, 0),
            Point::new(0, -48, 0),
            Point::new(0, 0, -48),
        ] {
            state.selector.set(false, p + delta).unwrap();
            assert!(preview(&state).and_then(Preview::bounds).is_none());
        }
        state.selector.switch(SelectionMode::Convex);
        assert!(preview(&state).and_then(Preview::bounds).is_none());
    }
}
