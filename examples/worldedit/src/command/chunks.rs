// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ChunkCommands and their historical save-file names.
#[cfg(target_os = "linux")]
mod intent;
use super::{
    Arguments, Call,
    arguments::integer,
    feedback::{PRIMARY, rich, span},
    pagination::Page,
    region::order,
    tool,
};
use crate::{
    Result,
    math::BlockVector3 as Point,
    regions::{CuboidRegion, Selection},
};
#[cfg(target_os = "linux")]
pub(crate) use intent::consume;
use std::collections::HashSet;

pub(super) fn deletion(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    call.require_world()?;
    let before = args
        .option('o')
        .map(|raw| super::snapshot::before_epoch(call, raw))
        .transpose()?;
    #[cfg(target_os = "linux")]
    {
        intent::schedule(call, before)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = before;
        call.selection()?;
        Err(crate::Error::message(
            "This build does not support scheduled chunk deletion.",
        ))
    }
}

fn base36(value: i32) -> String {
    let mut digits = Vec::new();
    let mut n = value.unsigned_abs();
    loop {
        digits.push(char::from_digit(n % 36, 36).unwrap());
        n /= 36;
        if n == 0 {
            break;
        }
    }
    if value < 0 {
        digits.push('-');
    }
    digits.into_iter().rev().collect()
}
fn legacy(x: i32, z: i32) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    format!(
        "{}{sep}{}{sep}c.{}.{}.dat",
        base36(x.rem_euclid(64)),
        base36(z.rem_euclid(64)),
        base36(x),
        base36(z)
    )
}

pub(super) fn info(call: &mut Call, args: &mut Arguments) -> Result<()> {
    args.finish()?;
    tool::player(call)?;
    let p = Point::floor(call.pos);
    let (x, z) = (p.x >> 4, p.z >> 4);
    call.source.reply_styled(&[
        span("Chunk: ", PRIMARY),
        span(&x.to_string(), PRIMARY),
        span(", ", PRIMARY),
        span(&z.to_string(), PRIMARY),
    ])?;
    call.source
        .reply_styled(&[span("Old format: ", PRIMARY), span(&legacy(x, z), PRIMARY)])?;
    call.source.reply_styled(&[
        span("McRegion: region/", PRIMARY),
        span(&format!("r.{}.{}.mca", x >> 5, z >> 5), PRIMARY),
    ])?;
    Ok(())
}

// Putting a zero before (x,z) gives the same Java record hash as BlockVector2.
// Preserve insertion order before passing distinct chunks to the set ordering code.
pub(super) fn chunks(selection: &Selection) -> Result<Vec<Point>> {
    let min = selection.bounds.min();
    let max = selection.bounds.max();
    let mut chunks = Vec::new();
    let cuboid = selection.is_cuboid();
    let scale = if cuboid { 4 } else { 0 };
    let start = Point::new(min.x >> scale, 0, min.z >> scale);
    let end = Point::new(max.x >> scale, 0, max.z >> scale);
    CuboidRegion::new(start, end).checked_len()?;
    let mut seen = HashSet::new();
    // AbstractRegion checks its bottom plane. Ellipsoids instead test
    // the central plane so the full projected footprint is included.
    let y = selection.round.map_or(min.y, |shape| shape.primary().y);
    for x in start.x..=end.x {
        for z in start.z..=end.z {
            if cuboid {
                chunks.push(Point::new(0, x, z));
            } else if selection.contains(Point::new(x, y, z)) && seen.insert((x >> 4, z >> 4)) {
                chunks.push(Point::new(0, x >> 4, z >> 4));
            }
        }
    }
    Ok(chunks)
}

pub(super) fn list(call: &mut Call, args: &mut Arguments) -> Result<()> {
    call.require_world()?;
    let number = match args.option('p') {
        Some(raw) => integer(raw, "[-p <page>]")?,
        None => 1,
    };
    args.finish()?;
    let mut chunks = chunks(&call.selection()?)?;
    let Some(page) = Page::select(call, number, chunks.len())? else {
        return Ok(());
    };
    order::visit(call.source, &mut chunks)?;
    let rows: Vec<_> = chunks[page.range()]
        .iter()
        .map(|p| format!("({}, {})", p.y, p.z))
        .collect();
    page.reply(
        call,
        "Selected Chunks",
        "/listchunks -p %page%",
        rows.iter().map(|row| [rich(row, PRIMARY)]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_paths_use_unsigned_folders_and_signed_file_names() {
        assert_eq!(legacy(-2, -1).replace('\\', "/"), "1q/1r/c.-2.-1.dat");
        assert_eq!(legacy(72, -72).replace('\\', "/"), "8/1k/c.20.-20.dat");
    }
    #[test]
    fn chunk_coverage_ignores_height_and_includes_both_endpoints() {
        let area = CuboidRegion::new(Point::new(-33, -64, -17), Point::new(32, 319, 32));
        let points = chunks(&area.into()).unwrap();
        assert_eq!(points.len(), 30);
        assert_eq!(points[0], Point::new(0, -3, -2));
        assert_eq!(points[29], Point::new(0, 2, 2));
    }
}
