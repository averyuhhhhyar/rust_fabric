// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Local ImageHeightmapBrush. Keep encoded bytes for /size, never a live
//! Java reference, and refresh only the samples when the diameter changes.
use super::{Arguments, Call, Error, Mask, Point, Result, Shape, double, span};
use crate::{
    command::feedback::ERROR, edit_session, function::Noise, regions::CuboidRegion,
    util::io::file::more_paths::valid_relative_name,
};
use cap_std::{ambient_authority, fs::Dir};
use fabric::{
    java::{JObject, Java},
    server::commands::Context,
};
use std::{
    collections::{HashMap, hash_map::Entry},
    io::Read,
    path::Path,
    sync::atomic::{AtomicUsize, Ordering},
};

const FILE_BYTES: u64 = 1 << 20;
const SUFFIXES: [&str; 8] = ["png", "jpg", "jpeg", "gif", "bmp", "wbmp", "tif", "tiff"];
const MAX_RADIUS: i32 = 32;
const ACTOR_LIMIT: usize = 4;
const TOTAL_LIMIT: usize = 32;
static IN_USE: AtomicUsize = AtomicUsize::new(0);

// Even with the configured maximum disabled, cap each retained brush at
// 1 MiB of encoded data and 65×65 RGB sums. Dropping a binding releases it.
#[derive(Debug)]
struct Slot;

impl Slot {
    fn reserve() -> Result<Self> {
        IN_USE
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                (used < TOTAL_LIMIT).then_some(used + 1)
            })
            .map(|_| Self)
            .map_err(|_| Error::message("Too many loaded heightmaps."))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        IN_USE.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Debug)]
pub(super) struct Heightmap {
    _slot: Slot,
    bytes: Box<[u8]>,
    samples: Vec<i32>,
    erase: bool,
    flatten: bool,
    randomize: bool,
    intensity: f64,
}

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.HeightSampler",
    name = "pixels",
    descriptor = "([BI[I)Z"
)]
fn pixels(
    java: &mut Java,
    data: &JObject<'_>,
    side: i32,
    output: &JObject<'_>,
) -> fabric::Result<bool> {
}

fn find(assets: &Dir, name: &str) -> Option<cap_std::fs::File> {
    if !valid_relative_name(name) {
        return None;
    }
    let exact = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|suffix| SUFFIXES.iter().any(|ext| suffix.eq_ignore_ascii_case(ext)));
    // Avoid directory scans. Look up at most the original and eight suffixes.
    let names = exact
        .then(|| name.to_owned())
        .into_iter()
        .chain(SUFFIXES.map(|ext| format!("{name}.{ext}")));
    for path in names {
        if assets.symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
            let file = assets.open(path).ok()?;
            return file.metadata().ok()?.is_file().then_some(file);
        }
    }
    None
}

fn open(root: &Dir, name: &str) -> Option<cap_std::fs::File> {
    if !root.symlink_metadata("worldedit").ok()?.is_dir() {
        return None;
    }
    let config = root.open_dir("worldedit").ok()?;
    if !config.symlink_metadata("assets").ok()?.is_dir() {
        return None;
    }
    find(&config.open_dir("assets").ok()?, name)
}

fn diameter(radius: f64) -> Result<i32> {
    let r = radius.ceil().max(0.) as i32;
    if r > MAX_RADIUS {
        return Err(Error::BrushRadius(MAX_RADIUS));
    }
    Ok(2 * r + 1)
}

impl Heightmap {
    pub(super) fn parse(
        call: &mut Call,
        args: &mut Arguments,
        key: &str,
    ) -> Result<Option<(Self, f64)>> {
        let name = args.required("<imageName>")?;
        let radius = if args
            .peek()
            .is_some_and(|s| double(s, "[radius]", "any double").is_ok())
        {
            double(args.required("[radius]")?, "[radius]", "any double")?
        } else {
            5.
        };
        let intensity = double(args.next().unwrap_or("5"), "[intensity]", "any double")?;
        args.finish()?;
        let file = Dir::open_ambient_dir(call.source.config_dir()?, ambient_authority())
            .ok()
            .and_then(|dir| open(&dir, name));
        let Some(file) = file else {
            call.source.reply_styled(&[
                span("Unknown heightmap brush: ", ERROR),
                span(name, ERROR),
                span(".", ERROR),
            ])?;
            return Ok(None);
        };
        super::limit(call, radius)?;
        let side = diameter(radius)?;
        let mut active = 0;
        for (item, brush) in &call.wands.brushes {
            let bound = brush
                .try_borrow()
                .map_err(|_| Error::message("An operation is already in progress."))?;
            if item != key && matches!(bound.shape, Shape::Heightmap(_)) {
                active += 1;
            }
        }
        if active >= ACTOR_LIMIT {
            return Err(Error::message("Too many loaded heightmaps."));
        }
        let slot = Slot::reserve()?;
        let mut data = Vec::new();
        file.take(FILE_BYTES + 1)
            .read_to_end(&mut data)
            .map_err(|_| Error::message("Failed to load asset"))?;
        if data.is_empty() || data.len() as u64 > FILE_BYTES {
            return Err(Error::message("Failed to load asset"));
        }
        let mut brush = Self {
            _slot: slot,
            bytes: data.into_boxed_slice(),
            samples: Vec::new(),
            erase: args.flag('e'),
            flatten: args.flag('f'),
            randomize: args.flag('r'),
            intensity,
        };
        brush.scale(call.source, side)?;
        Ok(Some((brush, radius)))
    }

    fn scale(&mut self, source: &mut Context, side: i32) -> Result<()> {
        let len = (side * side) as usize;
        if self.samples.len() == len {
            return Ok(());
        }
        let mut values = vec![0; len];
        let accepted = source.with_java(|java| {
            let data = java.env.byte_array_from_slice(&self.bytes)?;
            let colors = java.env.new_int_array(len)?;
            if !pixels(java, &data, side, &colors)? {
                return Ok(false);
            }
            colors.get_region(java.env, 0, &mut values)?;
            Ok(true)
        })?;
        if !accepted || !crate::util::asset::orient(&mut values, side) {
            return Err(Error::message("Failed to load asset"));
        }
        self.samples = values;
        Ok(())
    }

    pub(super) fn apply(
        &mut self,
        call: &mut Call,
        center: Point,
        radius: f64,
        mut mask: Option<&mut Mask>,
    ) -> Result<()> {
        if radius.ceil() < 0. || self.intensity <= 0. {
            return Ok(());
        }
        let side = diameter(radius)?;
        self.scale(call.source, side)?;
        let r = side / 2;
        let low = Point::new(center.x - r, call.pos.min_y, center.z - r);
        let high = Point::new(center.x + r, call.pos.max_y, center.z + r);
        let bounds = CuboidRegion::new(low, high);
        if bounds.checked_len()? > 2 * 1024 * 1024 {
            return Err(Error::message("Too many blocks in the operation."));
        }
        let states = edit_session::read(call.source, bounds)?;
        let masked = call.state.mask.is_some() || mask.is_some();
        let positional = call
            .state
            .mask
            .as_ref()
            .is_some_and(|mask| mask.filter.is_some())
            || mask.as_ref().is_some_and(|mask| mask.filter.is_some());
        let mut accepted = HashMap::new();
        if !positional {
            for &state in &states {
                if let Entry::Vacant(entry) = accepted.entry(state) {
                    let blocks = &mut call.state.blocks;
                    let yes = if !masked {
                        blocks.info(call.source, state)?.traits.legacy_solid
                    } else if let Some(global) = call.state.mask.as_mut()
                        && !global.test(blocks, call.source, state)?
                    {
                        false
                    } else if let Some(brush) = mask.as_deref_mut() {
                        brush.test(blocks, call.source, state)?
                    } else {
                        true
                    };
                    entry.insert(yes);
                }
            }
        }
        let air = call.block("air")?;
        let random = if self.randomize {
            Noise::new().sample(1.)
        } else {
            0.
        };
        let stride = (side * side) as usize;
        let rows = bounds.size().y;
        call.edit(|edit| {
            for x in 0..side {
                for z in 0..side {
                    let at = |row: i32| states[row as usize * stride + (z * side + x) as usize];
                    let found = if positional {
                        let mut found = None;
                        for row in (0..rows).rev() {
                            if edit.accepts(
                                low + Point::new(x, row, z),
                                at(row),
                                mask.as_deref_mut(),
                            )? {
                                found = Some(row);
                                break;
                            }
                        }
                        found
                    } else {
                        (0..rows).rev().find(|&row| accepted[&at(row)])
                    };
                    if found.is_none() && masked {
                        continue;
                    }
                    let top = found.unwrap_or(0);
                    let base = if self.erase { air } else { at(top) };
                    let sum = self.samples[(x * side + z) as usize];
                    let count = height(sum, self.intensity, random).min(rows);
                    for delta in 0..count {
                        let row = if self.erase { top - delta } else { top + delta };
                        if !(0..rows).contains(&row) {
                            break;
                        }
                        let point = low + Point::new(x, row, z);
                        if self.flatten && (point.y > center.y) != self.erase {
                            break;
                        }
                        edit.queue_masked(point, base, Some(at(row)), None, mask.as_deref_mut())?;
                    }
                }
            }
            Ok(())
        })?;
        Ok(())
    }
}

fn height(sum: i32, intensity: f64, random: f64) -> i32 {
    let value = f64::from(sum) / 3. / 255. * intensity;
    let raised = if random > 1. - value % 1. {
        value + 1.
    } else {
        value
    };
    raised.ceil() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_samples_use_one_random_draw_and_round_up() {
        assert_eq!(diameter(1.5).unwrap(), 5);
        assert!(diameter(32.1).is_err());
        assert_eq!(height(0, 3., 0.95), 0);
        assert_eq!(height(255, 3., 0.95), 1);
        assert_eq!(height(765, 3., 0.95), 3);
        assert_eq!(height(384, 3., 0.), 2);
        assert_eq!(height(384, 3., 0.95), 3);
        assert_eq!(height(765, 1e20, 0.), i32::MAX);
    }
    #[test]
    fn files_stay_under_assets_and_bare_names_find_known_suffixes() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        dir.create_dir_all("worldedit/assets").unwrap();
        dir.write("worldedit/assets/grid.png", b"1").unwrap();
        dir.write("worldedit/assets/file.txt", b"2").unwrap();
        dir.write("worldedit/private.png", b"3").unwrap();
        for name in ["grid", "grid.png"] {
            assert!(open(&dir, name).is_some());
        }
        for name in [
            "/grid.png",
            "../private.png",
            "file.txt",
            "https://example.org/grid.png",
            "grid.png/",
        ] {
            assert!(open(&dir, name).is_none());
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(
                "../private.png",
                tmp.path().join("worldedit/assets/link.png"),
            )
            .unwrap();
            assert!(open(&dir, "link.png").is_none());
        }
    }
    #[test]
    fn binding_slots_are_released_on_drop() {
        let slots = (0..TOTAL_LIMIT)
            .map(|_| Slot::reserve().unwrap())
            .collect::<Vec<_>>();
        assert!(Slot::reserve().is_err());
        drop(slots);
        assert!(Slot::reserve().is_ok());
    }
}
