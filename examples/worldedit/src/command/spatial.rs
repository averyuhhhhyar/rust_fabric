// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Masks whose answer depends on the position, another block, or the
//! current request. Only state-only leaves may cache answers by state ID.
mod binding;

use super::{Call, biomes, calculate, formula::MaskExpression};
use crate::{
    Error, Result,
    extent::clipboard::{BlockArrayClipboard, ClipboardView},
    function::{BlockCatalog, Mask, Noise, split_state},
    math::BlockVector3 as Point,
    regions::Selection,
    util::numbers::integer,
};
use fabric::{
    java::{JObject, Java},
    server::{
        biomes::Biome,
        blocks::{StateId, Volume},
        commands::Context,
    },
};
use std::{collections::HashSet, fmt, sync::Arc};

#[fabric::java_method(
    class = "dev.rustfabric.worldedit.RegistryEntries",
    name = "blockTag",
    descriptor = "(Lnet/minecraft/server/level/ServerLevel;Ljava/lang/String;)Ljava/lang/String;"
)]
fn block_tag(java: &mut Java, level: &JObject<'_>, name: &str) -> fabric::Result<String> {}

fn tag(source: &mut Context, name: &str) -> Result<Option<HashSet<String>>> {
    let entries = source.with_level_java(|java, level| block_tag(java, level, name))?;
    Ok(entries
        .strip_prefix('\n')
        .map(|names| names.lines().map(str::to_owned).collect()))
}

#[derive(Clone, Copy)]
pub(crate) enum Offset {
    Up,
    Down,
    Adjacent,
}

impl Offset {
    fn directions(self) -> &'static [Point] {
        const ALL: [Point; 6] = [
            Point::new(0, 0, -1),
            Point::EAST,
            Point::SOUTH,
            Point::new(-1, 0, 0),
            Point::UP,
            Point::new(0, -1, 0),
        ];
        match self {
            Self::Up => &ALL[4..5],
            Self::Down => &ALL[5..],
            Self::Adjacent => &ALL,
        }
    }
}

pub(crate) enum Filter {
    Constant(bool),
    Plugin(i64),
    And(Vec<Mask>),
    Not(Mask),
    Neighbors(Offset, Mask),
    Surface,
    Region(Option<Selection>, bool),
    Clipboard(Arc<BlockArrayClipboard>, StateId),
    Tag(String, HashSet<String>),
    Biomes(Vec<Biome>),
    Chance(Noise, f64),
    Formula(Box<MaskExpression>),
}

impl fmt::Debug for Filter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PositionMask").finish_non_exhaustive()
    }
}

fn density(text: &str) -> Result<f64> {
    let n = integer(text).ok_or_else(|| Error::NumberExpected(text.to_owned()))?;
    match n {
        0..=100 => Ok(f64::from(n) / 100.),
        ..0 => Err(Error::diagnostic(
            "IllegalArgumentException",
            "density must be >= 0".to_owned(),
        )),
        _ => Err(Error::diagnostic(
            "IllegalArgumentException",
            "density must be <= 1".to_owned(),
        )),
    }
}

fn special(token: &str) -> bool {
    let token = token.trim_start_matches('!');
    token.starts_with(['<', '>', '~', '%', '=', '$'])
        || token.starts_with("##")
        || matches!(
            token,
            "#region"
                | "#sel"
                | "#selection"
                | "#dregion"
                | "#dsel"
                | "#dselection"
                | "#copy"
                | "#clipboard"
                | "#surface"
                | "#exposed"
        )
}

fn terms(input: &str) -> impl Iterator<Item = &str> {
    input.split(' ').filter(|term| !term.is_empty())
}

impl Call<'_, '_, '_> {
    pub(super) fn mask_at(&mut self, input: &str, arg: &str) -> Result<Mask> {
        if !terms(input).any(special) {
            return self.mask(input, arg);
        }
        // OffsetsMask evaluates each nested offset, even after a match.
        // Bound both recursive depth and fan-out before reading any neighbors.
        let mut budget = 4096;
        let mut all = Vec::new();
        for term in terms(input) {
            all.push(self.mask_term(term, arg, 0, 1, &mut budget)?);
        }
        Ok(if all.len() == 1 {
            all.pop().expect("single term")
        } else {
            Mask::positioned(Filter::And(all))
        })
    }

    fn mask_term(
        &mut self,
        term: &str,
        arg: &str,
        depth: u8,
        width: u32,
        remaining: &mut u32,
    ) -> Result<Mask> {
        let invalid = |message: &str| Error::bad_value(arg, message, "any mask");
        let limit = || invalid("Mask contains too many nested offsets.");
        if depth > 24 {
            return Err(limit());
        }
        *remaining = remaining.checked_sub(width).ok_or_else(limit)?;
        let value = term.trim_start_matches('!');
        let negate = !(term.len() - value.len()).is_multiple_of(2);
        if value.is_empty() {
            return Err(invalid("Cannot negate nothing!"));
        }
        let result = match value {
            "=" => {
                return Err(Error::diagnostic(
                    "IllegalArgumentException",
                    "Expression cannot be empty string.".to_owned(),
                ));
            }
            "#region" | "#sel" | "#selection" => Filter::Region(
                Some(
                    self.selection()
                        .map_err(|_| invalid("Make a region selection first."))?,
                ),
                false,
            ),
            "#dregion" | "#dsel" | "#dselection" => {
                Filter::Region(self.state.selector.selection().ok(), true)
            }
            "#clipboard" | "#copy" => {
                let data = self
                    .state
                    .clipboard
                    .as_ref()
                    .ok_or_else(|| invalid("Your clipboard is empty. Use //copy first."))?
                    .data
                    .clone();
                Filter::Clipboard(data, self.block("minecraft:air")?)
            }
            "#surface" | "#exposed" => {
                *remaining = remaining.checked_sub(width * 6).ok_or_else(limit)?;
                Filter::Surface
            }
            _ if value.starts_with("##") => {
                let key = value[2..].to_lowercase();
                let blocks = tag(self.source, &key)?.ok_or_else(|| {
                    invalid(&format!("Tag name '{}' was not recognized.", &value[2..]))
                })?;
                Filter::Tag(key, blocks)
            }
            _ if value.starts_with('$') => {
                let keys = self.source.biomes()?;
                let mut selected = Vec::new();
                for id in value[1..].split(',') {
                    if id.to_lowercase() != id {
                        let key = if id.contains(':') {
                            id.to_owned()
                        } else {
                            format!("minecraft:{id}")
                        };
                        return Err(Error::diagnostic(
                            "IllegalStateException",
                            format!("key must be lowercase: {key}"),
                        ));
                    }
                    selected.push(
                        biomes::lookup(&keys, id)
                            .ok_or_else(|| {
                                invalid(&format!("Biome name '{id}' was not recognized."))
                            })?
                            .clone(),
                    );
                }
                Filter::Biomes(selected)
            }
            _ if value.starts_with('%') => {
                let probability = density(&value[1..])?;
                Filter::Chance(Noise::new(), probability)
            }
            _ if value.starts_with('=') => {
                Filter::Formula(Box::new(MaskExpression::compile(self, &value[1..], arg)?))
            }
            _ if value.starts_with(['<', '>', '~']) => {
                let offset = match value.as_bytes()[0] {
                    b'<' => Offset::Up,
                    b'>' => Offset::Down,
                    _ => Offset::Adjacent,
                };
                let inner = if value.len() == 1 {
                    "#existing"
                } else {
                    &value[1..]
                };
                let sub = self.mask_term(
                    inner,
                    arg,
                    depth + 1,
                    width * offset.directions().len() as u32,
                    remaining,
                )?;
                Filter::Neighbors(offset, sub)
            }
            _ => return self.mask(term, arg),
        };
        let mask = Mask::positioned(result);
        Ok(if negate {
            Mask::positioned(Filter::Not(mask))
        } else {
            mask
        })
    }

    // A stored mask cannot retain a live level handle or a previous request's
    // selection. Resolve dynamic inputs once at the beginning of each edit.
    pub(super) fn prepare_mask(&mut self) -> Result<()> {
        let Some(filter) = self.state.mask.as_ref().and_then(|m| m.filter.as_deref()) else {
            return Ok(());
        };
        let inputs = filter.request();
        let (selection, timeout) = self.mask_inputs(inputs)?;
        if let Some(mask) = &mut self.state.mask {
            mask.refresh(self.source, &selection, timeout)?;
        }
        Ok(())
    }

    fn mask_inputs(&mut self, (region, timed): (bool, bool)) -> Result<(Option<Selection>, i32)> {
        let selection = if region {
            self.state.selector.selection().ok()
        } else {
            None
        };
        let timeout = if timed { calculate::timeout(self)? } else { 0 };
        Ok((selection, timeout))
    }

    /// Per-item tools can outlive a selection, timeout, or tag reload.
    /// Refresh only the values requested by this particular mask.
    pub(super) fn prepare_tool(&mut self, mask: Option<&mut Mask>) -> Result<()> {
        if let Some(mask) = mask
            && let Some(filter) = mask.filter.as_deref()
        {
            let (selection, timeout) = self.mask_inputs(filter.request())?;
            mask.refresh(self.source, &selection, timeout)?;
        }
        Ok(())
    }
}

impl Filter {
    fn request(&self) -> (bool, bool) {
        (
            self.any(|f| matches!(f, Self::Region(_, true))),
            self.any(|f| matches!(f, Self::Formula(_))),
        )
    }
    fn any(&self, predicate: fn(&Self) -> bool) -> bool {
        let yes = |mask: &Mask| mask.filter.as_ref().is_some_and(|f| f.any(predicate));
        match self {
            Self::Not(inner) | Self::Neighbors(_, inner) => yes(inner),
            Self::And(all) => all.iter().any(yes),
            _ => predicate(self),
        }
    }
}

impl Mask {
    fn refresh(
        &mut self,
        source: &mut Context,
        selection: &Option<Selection>,
        timeout: i32,
    ) -> Result<()> {
        if let Some(filter) = self.filter.as_deref_mut() {
            match filter {
                Filter::And(all) => {
                    for mask in all {
                        mask.refresh(source, selection, timeout)?;
                    }
                }
                Filter::Not(mask) | Filter::Neighbors(_, mask) => {
                    mask.refresh(source, selection, timeout)?
                }
                Filter::Region(region, true) => region.clone_from(selection),
                Filter::Formula(formula) => formula.refresh(timeout),
                Filter::Tag(name, values) => {
                    *values = tag(source, name)?.ok_or_else(|| {
                        Error::message(format!("Tag name '{name}' was not recognized."))
                    })?
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub(crate) fn at(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        point: Point,
        state: StateId,
    ) -> Result<bool> {
        self.at_source(blocks, source, point, state, None)
    }

    pub(crate) fn at_source(
        &mut self,
        blocks: &mut BlockCatalog,
        source: &mut Context,
        point: Point,
        state: StateId,
        extent: Option<ClipboardView<'_>>,
    ) -> Result<bool> {
        let Some(filter) = self.filter.as_deref_mut() else {
            return self.test(blocks, source, state);
        };
        Ok(match filter {
            Filter::Constant(answer) => *answer,
            Filter::Plugin(owner) => binding::custom(source, *owner, point)?,
            Filter::And(all) => {
                for mask in all {
                    if !mask.at_source(blocks, source, point, state, extent)? {
                        return Ok(false);
                    }
                }
                true
            }
            Filter::Not(mask) => !mask.at_source(blocks, source, point, state, extent)?,
            Filter::Region(region, _) => region.as_ref().is_some_and(|r| r.contains(point)),
            Filter::Clipboard(data, air) => state == data.block_at(point).unwrap_or(*air),
            Filter::Tag(_, entries) => {
                entries.contains(split_state(&blocks.info(source, state)?.name).0)
            }
            Filter::Biomes(selected) => {
                if let Some(data) = extent {
                    let key = data.biome_at(point);
                    return Ok(selected.iter().any(|biome| biome.key() == key));
                }
                let pos = point.into();
                source
                    .snapshot_biomes(Volume { min: pos, max: pos })?
                    .get(0)
                    .is_some_and(|biome| selected.contains(biome))
            }
            Filter::Chance(random, probability) => random.sample(1.) <= *probability,
            Filter::Formula(expression) => expression.test(source, point, extent)?,
            Filter::Neighbors(offset, mask) => {
                neighbors(blocks, source, point, *offset, Some(mask), extent)?
            }
            Filter::Surface => {
                !blocks.info(source, state)?.traits.air
                    && neighbors(blocks, source, point, Offset::Adjacent, None, extent)?
            }
        })
    }
}

fn neighbors(
    blocks: &mut BlockCatalog,
    source: &mut Context,
    origin: Point,
    offset: Offset,
    mut mask: Option<&mut Mask>,
    extent: Option<ClipboardView<'_>>,
) -> Result<bool> {
    let directions = offset.directions();
    let mut points = [[0; 3]; 6];
    let mut raw = [-1; 6];
    for (slot, &delta) in points.iter_mut().zip(directions) {
        let p = origin + delta;
        *slot = [p.x, p.y, p.z];
    }
    let n = directions.len();
    if let Some(data) = extent {
        for (&[x, y, z], id) in points[..n].iter().zip(&mut raw) {
            if let Some(state) = data.block_at(Point::new(x, y, z)) {
                *id = state.raw();
            }
        }
    } else {
        source.snapshot_points_into(&points[..n], &mut raw[..n])?;
    }
    let mut matched = false;
    for (&[x, y, z], id) in points[..n].iter().zip(raw) {
        let state = match StateId::from_raw(id) {
            Some(state) => state,
            None => blocks.state(source, "minecraft:air", "<mask>")?,
        };
        matched |= if let Some(inner) = &mut mask {
            inner.at_source(blocks, source, Point::new(x, y, z), state, extent)?
        } else {
            blocks.info(source, state)?.traits.air
        };
    }
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_masks_keep_the_state_cache() {
        for raw in [
            "stone",
            "oak_stairs[half=top]",
            "!#air #existing",
            "^=[axis=x]",
            "!stone,glass",
        ] {
            assert!(!terms(raw).any(special), "{raw}");
        }
        for raw in [
            "!#selection",
            "#air !~stone",
            "!!!#dsel",
            "x >",
            "##logs",
            "$plains",
            "=x>30",
            "!!%100",
            "!#copy",
            "#exposed",
        ] {
            assert!(terms(raw).any(special), "{raw}");
        }
    }

    #[test]
    fn density_accepts_java_integer_digits_and_distinguishes_malformed_values() {
        assert_eq!(density("１０0").unwrap(), 1.);
        assert_eq!(density("-0").unwrap(), 0.);
        for invalid in ["", "bad", "2147483648", "𝟛"] {
            assert!(matches!(density(invalid),Err(Error::NumberExpected(s)) if s==invalid));
        }
        for out_of_range in ["-1", "101"] {
            assert!(matches!(
                density(out_of_range),
                Err(Error::Diagnostic("IllegalArgumentException", _, site)) if site.file() == file!()
            ));
        }
    }

    #[test]
    fn neighbor_order_matches_cardinal_then_upright() {
        let up = Point::UP;
        assert_eq!(Offset::Up.directions(), &[up]);
        assert_eq!(Offset::Down.directions(), &[-up]);
        assert_eq!(
            Offset::Adjacent.directions(),
            &[
                -Point::SOUTH,
                Point::EAST,
                Point::SOUTH,
                -Point::EAST,
                up,
                -up
            ]
        );
    }
}
